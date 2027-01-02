//! Ollama over a fixed numeric loopback address. No DNS hostname, auth,
//! proxies, redirects, model installation or remote fallback.
use crate::{
    Approved, Capability, Embeddings, Failure, LocalProvider, ProviderResult, TextGeneration,
    Transfer,
};
use anyhow::{Result, ensure};
use mnemos_core::looks_sensitive;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use std::time::Duration;
use ureq::Agent;

pub struct Ollama {
    model: String,
    base: String,
    timeout: Duration,
}

fn valid_tag(value: &str) -> bool {
    let safe = |part: &str| {
        part.as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    value.len() <= 128
        && !value.contains("..")
        && !value.to_ascii_lowercase().contains("cloud")
        && value.split_once(':').is_some_and(|(name, tag)| {
            let pieces: Vec<_> = name.split('/').collect();
            (1..=2).contains(&pieces.len())
                && (pieces.len() == 1 || !pieces[0].contains('.'))
                && pieces.iter().all(|part| safe(part))
                && safe(tag)
        })
}

fn failure(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::Timeout,
        ureq::Error::Io(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            Failure::Timeout
        }
        ureq::Error::BodyExceedsLimit(_) => Failure::InvalidReply,
        _ => Failure::Unavailable,
    }
}

#[derive(Deserialize)]
struct Cloud {
    disabled: bool,
}
#[derive(Deserialize)]
struct Status {
    error: Option<String>,
    cloud: Cloud,
}
#[derive(Deserialize)]
struct Tags {
    error: Option<String>,
    models: Vec<Model>,
}
#[derive(Deserialize)]
struct Model {
    name: String,
    model: Option<String>,
    size: u64,
    digest: String,
    remote_model: Option<String>,
    remote_host: Option<String>,
    capabilities: Option<Vec<String>>,
}
#[derive(Deserialize)]
struct Generated {
    error: Option<String>,
    model: String,
    response: String,
    done: bool,
}
#[derive(Deserialize)]
struct Embedded {
    error: Option<String>,
    model: String,
    embeddings: Vec<Vec<f32>>,
}

impl Ollama {
    /// Construct a configuration only. All calls are opt-in and require a trusted
    /// local Ollama server with cloud features explicitly disabled.
    pub fn new(model: String, port: u16, timeout: Duration) -> Result<Self> {
        ensure!(
            valid_tag(&model),
            "Use an installed local [namespace/]name:tag without remote hosts or cloud markers"
        );
        ensure!(port >= 1024, "Use a nonprivileged loopback port");
        ensure!(
            (Duration::from_millis(50)..=Duration::from_secs(120)).contains(&timeout),
            "Timeout must be between 50 milliseconds and 120 seconds"
        );
        Ok(Self {
            model,
            base: format!("http://127.0.0.1:{port}"),
            timeout,
        })
    }

    fn request<T: DeserializeOwned>(
        &self,
        path: &'static str,
        transfer: Option<Approved<'_>>,
        limit: u64,
    ) -> ProviderResult<T> {
        let url = format!("{}{path}", self.base);
        let timeout = if transfer.is_some() {
            self.timeout
        } else {
            self.timeout.min(Duration::from_secs(2))
        };
        let agent: Agent = Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(timeout))
            .timeout_connect(Some(timeout.min(Duration::from_secs(1))))
            .max_response_header_size(16 * 1024)
            .user_agent("Mnemos-Local")
            .build()
            .into();
        let mut response = if let Some(approved) = transfer {
            let request = approved.transfer();
            if request.target != url || request.body["model"] != self.model {
                return Err(Failure::InvalidReply);
            }
            let body = serde_json::to_vec(&request.body).map_err(|_| Failure::InvalidReply)?;
            agent
                .post(&url)
                .header("Content-Type", "application/json")
                .send(&body[..])
        } else {
            agent.get(&url).call()
        }
        .map_err(failure)?;
        if response.status() != 200 {
            return Err(Failure::Unavailable);
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(failure)?;
        serde_json::from_slice(&bytes).map_err(|_| Failure::InvalidReply)
    }
}

impl Status {
    fn check(self) -> ProviderResult<()> {
        if self.error.is_some() || !self.cloud.disabled {
            return Err(Failure::CloudPolicyUnverified);
        }
        Ok(())
    }
}

impl Tags {
    fn check(&self, name: &str, capability: Capability) -> ProviderResult<()> {
        if self.error.is_some() {
            return Err(Failure::ModelUnavailable);
        }
        let mut matches = self.models.iter().filter(|model| model.name == name);
        let model = matches.next().ok_or(Failure::ModelUnavailable)?;
        let capability = if capability == Capability::Embed {
            "embedding"
        } else {
            "completion"
        };
        let digest = model
            .digest
            .strip_prefix("sha256:")
            .unwrap_or(&model.digest);
        if matches.next().is_some()
            || model.size == 0
            || model.remote_model.is_some()
            || model.remote_host.is_some()
            || model.model.as_ref().is_some_and(|id| id != name)
            || model
                .capabilities
                .as_ref()
                .is_some_and(|caps| !caps.iter().any(|c| c == capability))
            || digest.len() != 64
            || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Failure::ModelUnavailable);
        }
        Ok(())
    }
}

impl LocalProvider for Ollama {
    fn preflight(&self, capability: Capability) -> ProviderResult<()> {
        self.request::<Status>("/api/status", None, 4096)?.check()?;
        self.request::<Tags>("/api/tags", None, 1024 * 1024)?
            .check(&self.model, capability)
    }
}

impl TextGeneration for Ollama {
    fn generation_request(&self, instructions: &str, prompt: &str) -> Transfer {
        Transfer {
            target: format!("{}/api/generate", self.base),
            body: json!({
                "model":self.model, "stream":false, "system":instructions, "prompt":prompt,
                "keep_alive":0, "think":false, "options":{"num_predict":256, "num_ctx":2048, "temperature":0}
            }),
        }
    }

    fn generate(&self, approved: Approved<'_>) -> ProviderResult<String> {
        self.request::<Generated>("/api/generate", Some(approved), 256 * 1024)?
            .check(&self.model)
    }
}

impl Generated {
    fn check(self, name: &str) -> ProviderResult<String> {
        if self.error.is_some()
            || self.model != name
            || !self.done
            || self.response.trim().is_empty()
            || self.response.len() > 16 * 1024
        {
            return Err(Failure::InvalidReply);
        }
        if looks_sensitive(&self.response) {
            return Err(Failure::SensitiveReply);
        }
        Ok(self.response)
    }
}

impl Embeddings for Ollama {
    fn embedding_request(&self, inputs: &[&str]) -> Transfer {
        Transfer {
            target: format!("{}/api/embed", self.base),
            body: json!({
                "model":self.model, "input":inputs, "keep_alive":0, "truncate":false
            }),
        }
    }

    fn embed(&self, approved: Approved<'_>) -> ProviderResult<Vec<Vec<f32>>> {
        let result: Embedded = self.request("/api/embed", Some(approved), 2 * 1024 * 1024)?;
        if result.error.is_some() || result.model != self.model {
            return Err(Failure::InvalidReply);
        }
        Ok(result.embeddings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_must_explicitly_disable_cloud_without_an_error() {
        for (reply, expected) in [
            (json!({"cloud":{"disabled":true}}), Ok(())),
            (
                json!({"cloud":{"disabled":false}}),
                Err(Failure::CloudPolicyUnverified),
            ),
            (
                json!({"cloud":{"disabled":true},"error":"status unavailable"}),
                Err(Failure::CloudPolicyUnverified),
            ),
        ] {
            assert_eq!(
                serde_json::from_value::<Status>(reply).unwrap().check(),
                expected
            );
        }
        for invalid in [
            json!({}),
            json!({"cloud":{}}),
            json!({"cloud":{"disabled":"true"}}),
        ] {
            assert!(serde_json::from_value::<Status>(invalid).is_err());
        }
    }

    #[test]
    fn model_metadata_must_be_unambiguous_and_consistent() {
        let model = json!({"name":"trail:local", "size":1, "digest":"a".repeat(64),
            "capabilities":["embedding"]});
        let check = |tags, capability| {
            serde_json::from_value::<Tags>(tags)
                .unwrap()
                .check("trail:local", capability)
        };
        let valid = json!({"models":[model]});
        assert_eq!(check(valid.clone(), Capability::Embed), Ok(()));
        let refused = Err(Failure::ModelUnavailable);
        assert_eq!(check(valid, Capability::Generate), refused);
        for invalid in [
            json!({"models":[model], "error":"incomplete list"}),
            json!({"models":[model, model]}),
            json!({"models":[]}),
        ] {
            assert_eq!(check(invalid, Capability::Embed), refused);
        }
        for (field, value) in [
            ("size", json!(0)),
            ("model", json!("another:local")),
            ("digest", json!("z".repeat(64))),
            ("remote_host", json!("example.invalid")),
            ("remote_model", json!("remote")),
        ] {
            let mut altered = model.clone();
            altered[field] = value;
            assert_eq!(
                check(json!({"models":[altered]}), Capability::Embed),
                refused
            );
        }
    }

    #[test]
    fn generated_text_requires_the_requested_model_and_a_complete_nonprivate_answer() {
        let answer = json!({"model":"trail:local","response":"العمل دون اتصال [1]","done":true});
        let check = |reply| {
            serde_json::from_value::<Generated>(reply)
                .unwrap()
                .check("trail:local")
        };
        assert_eq!(check(answer.clone()).unwrap(), "العمل دون اتصال [1]");
        for (field, value, failure) in [
            ("error", json!("incomplete"), Failure::InvalidReply),
            ("done", json!(false), Failure::InvalidReply),
            ("model", json!("other:local"), Failure::InvalidReply),
            ("response", json!(" ".repeat(4)), Failure::InvalidReply),
            ("response", json!("x".repeat(16385)), Failure::InvalidReply),
            (
                "response",
                json!("reply@demo.invalid"),
                Failure::SensitiveReply,
            ),
            ("response", json!("\u{202e}text"), Failure::SensitiveReply),
        ] {
            let mut altered = answer.clone();
            altered[field] = value;
            assert_eq!(check(altered), Err(failure));
        }
    }

    #[test]
    fn only_simple_local_tags() {
        assert!(valid_tag("gemma4:latest"));
        assert!(valid_tag("sample-embed:1.0_q4"));
        assert!(valid_tag(
            "sachasayan/interimlabs-huihui-qwen3.5-4b-abliterated:q4_k_m"
        ));
        for name in [
            "model",
            "name:",
            "x:cloud",
            "a:1-Cloud",
            "x:a:b",
            "host.example/a:b",
            "host:11434/a:b",
            "a/b/c:d",
            "/a:b",
            "file:///path:b",
            "./x:y",
            "x:...z",
            "x:1\n",
            "x:q?source=remote",
        ] {
            assert!(!valid_tag(name));
        }
    }
}
