//! The browser speaks this allowlist, never the general-purpose core API.
use crate::{Frame, MAX_FRAME};
use mnemos_core::{Vault, default_path};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use zeroize::Zeroizing;

const MAX_TEXT: usize = 128 * 1024;
const MAX_ID: u64 = (1_u64 << 53) - 1;
type Reply = Result<Value, &'static str>;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Local,
    Review,
    Incognito,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Chatgpt,
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Hello {},
    Unlock {
        passphrase: Zeroizing<String>,
        mode: Mode,
    },
    Search {
        project: u64,
        query: String,
    },
    Import {
        project: u64,
        title: String,
        data: String,
        source: Source,
        sensitive: bool,
    },
    Context {
        project: u64,
        budget: u16,
        level: u8,
        query: Option<String>,
        conversation: Option<u64>,
        #[serde(default)]
        exclude: Vec<u64>,
    },
}

struct Unlocked {
    vault: Vault,
    mode: Mode,
    projects: HashSet<u64>,
    hits: HashSet<(u64, u64)>,
}

#[derive(Default)]
pub(crate) struct Session(Option<Unlocked>);

fn bounded(text: &str, bytes: usize) -> bool {
    !text.trim().is_empty() && text.len() <= bytes && !text.contains('\0')
}

impl Session {
    pub(crate) fn reply(&mut self, frame: &[u8]) -> Frame {
        let response = match serde_json::from_slice(frame)
            .map_err(|_| "invalid")
            .and_then(|request| self.handle(request))
        {
            Ok(data) => json!({"ok":true,"data":data}),
            Err(code) => json!({"ok":false,"error":code}),
        };
        let bytes = Zeroizing::new(serde_json::to_vec(&response).expect("JSON value"));
        if bytes.len() > MAX_FRAME {
            self.0 = None;
            return Zeroizing::new(br#"{"ok":false,"error":"too_large"}"#.to_vec());
        }
        bytes
    }

    fn handle(&mut self, request: Request) -> Reply {
        match request {
            Request::Hello {} => Ok(json!({"protocol":2})),
            Request::Unlock { passphrase, mode } => {
                self.0 = None;
                if passphrase.is_empty() || passphrase.len() > 1024 {
                    return Err("unlock");
                }
                let path = default_path().map_err(|_| "unlock")?;
                let vault = Vault::open(&path, &passphrase).map_err(|_| "unlock")?;
                drop(passphrase);
                self.start(vault, mode)
            }
            _ => self.0.as_mut().ok_or("locked")?.execute(request),
        }
    }

    fn start(&mut self, mut vault: Vault, mode: Mode) -> Reply {
        let rows = vault
            .execute_as("browser", json!({"op":"projects"}))
            .map_err(|_| "failed")?;
        let mut projects = HashSet::new();
        let mut choices = Vec::new();
        for row in rows.as_array().ok_or("failed")? {
            let id = row["id"]
                .as_u64()
                .filter(|n| (1..=MAX_ID).contains(n))
                .ok_or("failed")?;
            projects.insert(id);
            choices.push(json!({"id":id,"name":row["name"]}));
        }
        self.0 = Some(Unlocked {
            vault,
            mode,
            projects,
            hits: HashSet::new(),
        });
        Ok(Value::Array(choices))
    }
}

impl Unlocked {
    fn execute(&mut self, request: Request) -> Reply {
        let project = match request {
            Request::Context { project, .. }
            | Request::Search { project, .. }
            | Request::Import { project, .. } => project,
            _ => return Err("invalid"),
        };
        if !self.projects.contains(&project) {
            return Err("project");
        }
        match request {
            Request::Search { query, .. } => {
                self.hits.clear();
                if !bounded(&query, 512) {
                    return Err("invalid");
                }
                let rows = self
                    .vault
                    .execute_as(
                        "browser",
                        json!({
                            "op":"search", "project":project, "query":query,
                            "limit":10, "shareable_only":true
                        }),
                    )
                    .map_err(|_| "failed")?;
                let mut hits = Vec::new();
                for row in rows.as_array().ok_or("failed")? {
                    if row["sensitive"] != false || row["project"] != project {
                        continue;
                    }
                    let conversation = row["conversation"].as_u64().ok_or("failed")?;
                    self.hits.insert((project, conversation));
                    hits.push(json!({
                        "title":row["title"], "excerpt":row["excerpt"], "source":row["source"],
                        "conversation":conversation, "timestamp":row["timestamp"]
                    }));
                }
                Ok(Value::Array(hits))
            }
            Request::Import {
                title,
                data,
                source,
                sensitive,
                ..
            } => {
                if self.mode == Mode::Incognito {
                    return Err("denied");
                }
                if !bounded(&title, 200) || !bounded(&data, MAX_TEXT) {
                    return Err("invalid");
                }
                let label = match source {
                    Source::Chatgpt => "ChatGPT (manual)",
                    Source::Other => "Manual",
                };
                let result = self
                    .vault
                    .execute_as(
                        "browser",
                        json!({
                            "op":"import", "project":project, "title":title.trim(), "data":data,
                            "format":"txt", "source":label, "sensitive":sensitive
                        }),
                    )
                    .map_err(|_| "failed")?;
                Ok(result)
            }
            Request::Context {
                budget,
                level,
                query,
                conversation,
                exclude,
                ..
            } => {
                if self.mode != Mode::Review {
                    return Err("denied");
                }
                if !(1..=5000).contains(&budget)
                    || level > 4
                    || exclude.len() > 40
                    || exclude.iter().any(|id| !(1..=MAX_ID).contains(id))
                    || query.as_ref().is_some_and(|s| !bounded(s, 512))
                    || conversation.is_some_and(|id| !self.hits.contains(&(project, id)))
                {
                    return Err("invalid");
                }
                let mut req = json!({"op":"context", "project":project, "budget":budget, "level":level, "exclude":exclude});
                if let Some(q) = query {
                    req["query"] = json!(q);
                }
                if let Some(id) = conversation {
                    req["conversation"] = json!(id);
                }
                // Core checks current sensitivity even for a previously found conversation.
                let context = self
                    .vault
                    .execute_as("browser", req)
                    .map_err(|_| "failed")?;
                Ok(json!({
                    "text":context["text"], "estimated_tokens":context["estimated_tokens"],
                    "sources":context["sources"]
                }))
            }
            _ => Err("invalid"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_session_rejects_operations_and_unrecognized_fields() {
        let mut session = Session::default();
        for request in [
            json!({"op":"hello","path":"secret"}),
            json!({"op":"backup","path":"secret"}),
            json!({"op":"import_file","project":1,"path":"secret"}),
            json!({"op":"unlock","passphrase":"secret","mode":"local","path":"/tmp"}),
            json!({"op":"search","project":-1,"query":"secret"}),
            json!({"op":"search","project":1,"query":"secret","limit":80}),
            json!({"op":"forget","conversation":1}),
        ] {
            let result: Value =
                serde_json::from_slice(&session.reply(request.to_string().as_bytes())).unwrap();
            assert_eq!(result, json!({"ok":false,"error":"invalid"}));
        }
        let result: Value = serde_json::from_slice(
            &session.reply(br#"{"op":"search","project":1,"query":"secret"}"#),
        )
        .unwrap();
        assert_eq!(result, json!({"ok":false,"error":"locked"}));
    }
}
