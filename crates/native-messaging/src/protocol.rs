//! The browser speaks this allowlist, never the general-purpose core API.
use crate::{Frame, MAX_FRAME};
use mnemos_core::{Vault, automation::Grant, default_path};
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
    Lock {},
    AutomationConfigure {
        grant: Grant,
    },
    Automation {
        request: Value,
    },
    Unlock {
        passphrase: Zeroizing<String>,
        mode: Mode,
        vault: Option<std::path::PathBuf>,
    },
    RecentProjects {},
    ProjectInfo {
        project: u64,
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
pub struct Session(Option<Unlocked>, Option<std::path::PathBuf>);

fn bounded(text: &str, bytes: usize) -> bool {
    !text.trim().is_empty() && text.len() <= bytes && !text.contains('\0')
}

impl Session {
    pub fn reply(&mut self, frame: &[u8]) -> Frame {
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
            self.1 = None;
            return Zeroizing::new(br#"{"ok":false,"error":"too_large"}"#.to_vec());
        }
        bytes
    }

    fn handle(&mut self, request: Request) -> Reply {
        match request {
            Request::Lock {} => {
                self.0 = None;
                self.1 = None;
                Ok(json!({"locked":true}))
            }
            Request::Hello {} => Ok(
                json!({"protocol":2,"vault":self.vault_label(),"capabilities":["vault_selection"]}),
            ),
            Request::Unlock {
                passphrase,
                mode,
                vault,
            } => {
                self.0 = None;
                self.1 = None;
                if passphrase.is_empty() || passphrase.len() > 1024 {
                    return Err("unlock");
                }
                let path = match vault {
                    Some(path) if path.is_absolute() && path.as_os_str().len() <= 4096 => path,
                    Some(_) => return Err("unlock"),
                    None => default_path().map_err(|_| "unlock")?,
                };
                let vault = Vault::open(&path, &passphrase).map_err(|_| "unlock")?;
                drop(passphrase);
                let result = self.start(vault, mode)?;
                self.1 = Some(path);
                Ok(result)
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
    // Policy is advisory to the UI. Every read and write also passes through
    // the core's live client gate within the operation's own transaction.
    fn project_info(&mut self, project: u64) -> Reply {
        let info = self
            .vault
            .execute_as("browser", json!({"op":"project_info", "project":project}))
            .map_err(|_| "project_access")?;
        let privacy = info["privacy"]
            .as_str()
            .filter(|p| matches!(*p, "standard" | "private_cloud" | "local_only"))
            .ok_or("failed")?;
        let access = info["access"]
            .as_str()
            .filter(|s| matches!(*s, "read" | "write"))
            .ok_or("failed")?;
        Ok(json!({
            "id":project,
            "access":access,
            "privacy":privacy,
            "can_import":self.mode != Mode::Incognito && access == "write" && info["can_import"] == true,
            "can_context":self.mode == Mode::Review && privacy != "local_only"
        }))
    }

    fn action(&mut self, project: u64, operation: Value) -> Reply {
        let import = operation["op"] == "import";
        let context = operation["op"] == "context";
        match self.vault.execute_as("browser", operation) {
            Ok(result) => Ok(result),
            Err(_) => {
                // Return only stable error categories. Never echo request data,
                // database diagnostics or the reason for an absent grant.
                let policy = self.project_info(project)?;
                if import && policy["access"] == "read" {
                    Err("read_only")
                } else if import && policy["can_import"] == false {
                    Err("imports_blocked")
                } else if context && policy["privacy"] == "local_only" {
                    Err("local_only")
                } else {
                    Err("failed")
                }
            }
        }
    }

    fn execute(&mut self, request: Request) -> Reply {
        let project = match request {
            Request::AutomationConfigure { grant } => {
                if self.mode != Mode::Review || !self.projects.contains(&(grant.project as u64)) {
                    return Err("denied");
                }
                return self
                    .vault
                    .configure_automation(grant)
                    .map_err(|_| "automation_denied");
            }
            Request::Automation { request } => {
                if self.mode != Mode::Review {
                    return Err("denied");
                }
                return self
                    .vault
                    .automation_request(request)
                    .map_err(|_| "automation_denied");
            }
            Request::RecentProjects {} => {
                // The core already orders by recent activity and applies grants.
                // Never add a project to this session after it was unlocked.
                let rows = self
                    .vault
                    .execute_as("browser", json!({"op":"projects"}))
                    .map_err(|_| "failed")?;
                return Ok(Value::Array(
                    rows.as_array()
                        .ok_or("failed")?
                        .iter()
                        .filter(|p| {
                            p["id"]
                                .as_u64()
                                .is_some_and(|id| self.projects.contains(&id))
                        })
                        .take(3)
                        .map(|p| json!({"id":p["id"],"name":p["name"]}))
                        .collect(),
                ));
            }
            Request::ProjectInfo { project }
            | Request::Context { project, .. }
            | Request::Search { project, .. }
            | Request::Import { project, .. } => project,
            _ => return Err("invalid"),
        };
        if !self.projects.contains(&project) {
            return Err("project");
        }
        match request {
            Request::ProjectInfo { .. } => self.project_info(project),
            Request::Search { query, .. } => {
                self.hits.clear();
                if !bounded(&query, 512) {
                    return Err("invalid");
                }
                let rows = self.action(
                    project,
                    json!({
                        "op":"search", "project":project, "query":query,
                        "limit":10, "shareable_only":true
                    }),
                )?;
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
                self.action(
                    project,
                    json!({
                        "op":"import", "project":project, "title":title.trim(), "data":data,
                        "format":"txt", "source":label, "sensitive":sensitive
                    }),
                )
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
                let context = self.action(project, req)?;
                Ok(json!({
                    "text":context["text"], "estimated_tokens":context["estimated_tokens"],
                    "sources":context["sources"]
                }))
            }
            _ => Err("invalid"),
        }
    }
}

impl Session {
    pub fn vault_label(&self) -> Option<String> {
        self.0.as_ref()?;
        self.1
            .as_ref()?
            .file_name()
            .map(|v| v.to_string_lossy().into_owned())
    }

    pub fn is_unlocked(&self) -> bool {
        self.0.is_some()
    }

    /// Called only by the service's locally configured backup timer.
    pub fn backup(&mut self, path: &std::path::Path) -> bool {
        self.0.as_mut().is_some_and(|session| {
            session
                .vault
                .execute(json!({"op":"backup","path":path}))
                .is_ok()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_vault_unlock_is_isolated_and_never_creates_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("first.vault");
        let second = dir.path().join("second.vault");
        for (path, name) in [(&first, "First"), (&second, "Second")] {
            Vault::create(path, "fictional-secret")
                .unwrap()
                .execute(json!({"op":"project","name":name}))
                .unwrap();
        }
        let mut session = Session::default();
        let unlock = |path: &std::path::Path, phrase: &str| {
            serde_json::to_vec(&json!({
                "op":"unlock","mode":"review","passphrase":phrase,"vault":path
            }))
            .unwrap()
        };
        let a: Value =
            serde_json::from_slice(&session.reply(&unlock(&first, "fictional-secret"))).unwrap();
        assert_eq!(a["data"][0]["name"], "First");
        assert_eq!(session.vault_label().as_deref(), Some("first.vault"));
        let b: Value =
            serde_json::from_slice(&session.reply(&unlock(&second, "fictional-secret"))).unwrap();
        assert_eq!(b["data"][0]["name"], "Second");
        let denied: Value =
            serde_json::from_slice(&session.reply(&unlock(&first, "wrong"))).unwrap();
        assert_eq!(denied, json!({"ok":false,"error":"unlock"}));
        assert!(!session.is_unlocked());
        assert_eq!(session.vault_label(), None);
        let missing = dir.path().join("absent.vault");
        let _: Value =
            serde_json::from_slice(&session.reply(&unlock(&missing, "fictional-secret"))).unwrap();
        assert!(!missing.exists());
        let relative = std::path::Path::new("first.vault");
        let denied: Value =
            serde_json::from_slice(&session.reply(&unlock(relative, "fictional-secret"))).unwrap();
        assert_eq!(denied["error"], "unlock");
    }

    #[test]
    fn locked_session_rejects_operations_and_unrecognized_fields() {
        let mut session = Session::default();
        for request in [
            json!({"op":"hello","path":"secret"}),
            json!({"op":"project_info","project":1,"client":"owner"}),
            json!({"op":"recent_projects","limit":42}),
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
