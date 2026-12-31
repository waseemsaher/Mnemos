//! Optional local inference. Only the native host chooses the loopback destination.
//! A matching digest is necessary, and the owner must approve a native dialog.
use crate::session::{Hub, Reply};
use mnemos_core::Vault;
use mnemos_providers::{
    Approved, Capability, Context, Embeddings, Failure, LocalProvider, Ollama, Plan,
    ProviderResult, Ranking, Task, TextGeneration, Transfer,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

const PORT: u16 = 11434;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Lightweight,
    Hybrid,
    Full,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Intent {
    Summarize {
        budget: u16,
        focus: Option<String>,
    },
    Ask {
        budget: u16,
        question: String,
        focus: Option<String>,
    },
    Search {
        query: String,
        semantic: bool,
    },
}

impl Intent {
    fn task(self, mode: Mode) -> Reply<Task> {
        let context = |budget, query| Context {
            budget,
            query,
            conversation: None,
        };
        match (self, mode) {
            (Self::Summarize { budget, focus }, Mode::Full) => {
                Ok(Task::Summarize(context(budget, focus)))
            }
            (
                Self::Ask {
                    budget,
                    question,
                    focus,
                },
                Mode::Full,
            ) => Ok(Task::Ask {
                context: context(budget, focus),
                question,
            }),
            (Self::Search { query, semantic }, Mode::Full | Mode::Hybrid) => Ok(Task::Search {
                query,
                ranking: if semantic {
                    Ranking::Semantic
                } else {
                    Ranking::Hybrid
                },
                limit: 6,
            }),
            _ => Err("disabled"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    project: i64,
    model: String,
    task: Intent,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    approval: String,
    profile: String,
    mode: Mode,
    arabic: bool,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Configure { mode: Mode },
    Detect { gpu: bool, runtimes: bool },
    Preview { input: Input },
    Run { input: Input, review: Review },
}

pub struct Confirmation<'a> {
    pub model: &'a str,
    project: i64,
    target: &'a str,
    count: usize,
    fingerprint: &'a str,
    arabic: bool,
}

impl Confirmation<'_> {
    pub fn labels(&self) -> (String, &'static str, &'static str) {
        let Self {
            model,
            project,
            target,
            count,
            fingerprint,
            arabic,
        } = self;
        let code = &fingerprint[..12]; // Always the host-generated ASCII digest.
        if *arabic {
            (
                format!(
                    "إرسال الطلب المعروض مرة واحدة إلى Ollama؟\n\n{target}\n{model} · #{project} · {count} من المصادر\n{code}\n\nتحقق من مطابقة الرمز للمعاينة. سيُفحص إعداد السحابة والنموذج أولًا. قد يحتفظ البرنامج المحلي بالنص. ألغِ الطلب إذا لم تثق به."
                ),
                "إرسال مرة واحدة",
                "إلغاء",
            )
        } else {
            (
                format!(
                    "Send this reviewed request once to Ollama?\n\n{target}\n{model} · Project #{project} · {count} sources\nReview code {code}\n\nMatch this code with the preview. Mnemos checks cloud settings and installed models first. The local process may keep the text. Cancel if you do not trust it."
                ),
                "Send once",
                "Cancel",
            )
        }
    }
}

// Check the native session before each provider operation, including after
// preflight. The core plan independently rechecks project and record permissions.
struct Guarded<'a> {
    hub: &'a Hub,
    id: u64,
    mode: Mode,
    inner: &'a dyn LocalProvider,
}
impl Guarded<'_> {
    fn active(&self) -> ProviderResult<()> {
        if self.hub.computing(self.id, None) == Ok(self.mode) {
            Ok(())
        } else {
            Err(Failure::Unavailable)
        }
    }
}
impl TextGeneration for Guarded<'_> {
    fn generation_request(&self, instructions: &str, prompt: &str) -> Transfer {
        self.inner.generation_request(instructions, prompt)
    }
    fn generate(&self, approved: Approved<'_>) -> ProviderResult<String> {
        self.active()?;
        self.inner.generate(approved)
    }
}
impl Embeddings for Guarded<'_> {
    fn embedding_request(&self, inputs: &[&str]) -> Transfer {
        self.inner.embedding_request(inputs)
    }
    fn embed(&self, approved: Approved<'_>) -> ProviderResult<Vec<Vec<f32>>> {
        self.active()?;
        self.inner.embed(approved)
    }
}
impl LocalProvider for Guarded<'_> {
    fn preflight(&self, capability: Capability) -> ProviderResult<()> {
        self.active()?;
        self.inner.preflight(capability)
    }
}

fn privacy(vault: &mut Vault) -> Reply<Value> {
    let stats = vault
        .execute(json!({"op":"stats"}))
        .map_err(|_| "unavailable")?;
    stats
        .get("privacy")
        .filter(|s| s.is_string())
        .cloned()
        .ok_or("unavailable")
}

pub fn dispatch(
    hub: &Hub,
    id: u64,
    request: Value,
    confirm: impl FnOnce(Confirmation<'_>) -> bool,
) -> Reply<Value> {
    let mode = hub.computing(id, None)?;
    let op: Request = serde_json::from_value(request).map_err(|_| "invalid")?;
    let (input, review) = match op {
        Request::Configure { mode } => return Ok(json!(hub.computing(id, Some(mode))?)),
        Request::Detect { gpu, runtimes } => {
            let info = detect(gpu, runtimes)?;
            hub.computing(id, None)?;
            return Ok(info);
        }
        Request::Preview { input } => (input, None),
        Request::Run { input, review } => (input, Some(review)),
    };
    let Input {
        project,
        model,
        task,
    } = input;
    let task = task.task(mode)?;
    let engine = Ollama::new(model.clone(), PORT, Duration::from_secs(30)).map_err(|_| "model")?;
    // In tests even the preflight calls are synthetic, with no HTTP transport.
    #[cfg(test)]
    let engine = fixture::Double {
        shape: engine,
        offline: model == "demo:offline",
    };
    let provider = Guarded {
        hub,
        id,
        mode,
        inner: &engine,
    };
    let preview = hub.with_session(id, |vault, _| {
        let mut data = Plan::prepare(vault, project, task.clone(), &provider)
            .map_err(|_| "scope")?
            .preview();
        // Match Ollama's compact serde_json body exactly. The renderer can
        // switch between this representation and a decoded text view.
        data["wire"] =
            Value::String(serde_json::to_string(&data["post"]["body"]).map_err(|_| "invalid")?);
        data["profile"] = privacy(vault)?;
        data["mode"] = json!(mode);
        Ok(data)
    })?;
    let Some(review) = review else {
        return Ok(preview);
    };
    let digest = preview["approval"]
        .as_str()
        .filter(|s| s.len() == 64 && s.is_ascii())
        .ok_or("invalid")?;
    if review.approval != digest || review.mode != mode || preview["profile"] != review.profile {
        return Err("stale");
    }
    let summary = Confirmation {
        model: &model,
        project,
        target: preview["post"]["target"].as_str().ok_or("invalid")?,
        count: preview["sources"].as_array().ok_or("invalid")?.len(),
        fingerprint: digest,
        arabic: review.arabic,
    };
    // No vault lock across the OS dialog. Cancel or an expired session never
    // proceeds to preflight. Never pass source text into an OS dialog.
    if !confirm(summary) {
        return Ok(Value::Null);
    }
    hub.with_session(id, |vault, _| {
        if provider.active().is_err() || privacy(vault)? != review.profile {
            return Err("stale");
        }
        let plan = Plan::prepare(vault, project, task, &provider).map_err(|_| "stale")?;
        let result = plan.run_approved(vault, digest).map_err(|_| "stale")?;
        if provider.active().is_err() || privacy(vault)? != review.profile {
            return Err("stale");
        }
        Ok(result)
    })
}

#[cfg(not(test))]
fn detect(gpu: bool, runtimes: bool) -> Reply<Value> {
    let storage = mnemos_core::default_path().map_err(|_| "location")?;
    let info = mnemos_providers::hardware::detect(&storage, gpu, runtimes);
    serde_json::to_value(info).map_err(|_| "unavailable")
}

#[cfg(test)]
fn detect(gpu: bool, runtimes: bool) -> Reply<Value> {
    Ok(json!({
        "os":"synthetic","architecture":"x86_64","cpu_threads":4,"total_ram_bytes":4u64<<30,
        "available_ram_bytes":2u64<<30,"available_disk_bytes":8u64<<30,
        "graphics":gpu.then(Vec::<Value>::new),"runtime_names_on_path":runtimes.then(Vec::<Value>::new),
        "recommendation":"lightweight",
    }))
}

#[cfg(test)]
mod fixture;
