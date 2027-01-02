//! An allowlist at the webview boundary. A new operation or path parameter in
//! the independent core must be explicitly reviewed before the UI can use it.
use crate::session::Reply;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Txt,
    Md,
    Transcript,
    Json,
    Jsonl,
    Chatgpt,
    Claude,
    Legacy,
    File,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Standard,
    PrivateCloud,
    LocalOnly,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Deny,
    Ask,
    Read,
    Write,
}

// Keep previews read-only. Confirmation is a different UI operation that
// references a review code, never editable text, an account or a remote URL.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HandoffOptions {
    project: u64,
    destination: String,
    retained: bool,
    valid_minutes: u16,
    level: u8,
    budget: u16,
    query: Option<String>,
    conversation: Option<u64>,
    exclude: Vec<u64>,
}

impl HandoffOptions {
    fn request(self, review: Option<String>) -> Reply<Value> {
        if self.destination.len() > 64
            || self.exclude.len() > 100
            || self.query.as_ref().is_some_and(|q| q.len() > 1024)
            || review
                .as_ref()
                .is_some_and(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("invalid");
        }
        let mut value = normalize(self)?;
        value["op"] = Value::from("handoff");
        if let Some(review) = review {
            value["confirm_shared"] = Value::from(review);
        }
        Ok(value)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Stats,
    AutomationStatus,
    PauseAutomation {
        id: u64,
    },
    Privacy {
        mode: Option<Profile>,
    },
    Permit {
        project: u64,
        client: String,
        access: Access,
        minutes: Option<u16>,
    },
    Exclude {
        project: u64,
        client: String,
        kind: Option<String>,
        conversation: Option<u64>,
        blocked: bool,
    },
    Memories {
        project: Option<u64>,
        limit: u16,
        offset: u64,
    },
    Memory {
        id: u64,
    },
    MemoryHistory {
        id: u64,
    },
    Remember {
        project: u64,
        source_conversation: Option<u64>,
        kind: String,
        status: String,
        content: String,
        sensitive: bool,
        confidence: u8,
        pinned: bool,
        expires: Option<i64>,
        tags: Vec<String>,
    },
    Revise {
        id: u64,
        version: u64,
        kind: String,
        status: String,
        content: String,
        sensitive: bool,
        confidence: u8,
        pinned: bool,
        expires: Option<i64>,
        tags: Vec<String>,
    },
    Projects,
    Project {
        name: String,
        aliases: Vec<String>,
    },
    Import {
        project: u64,
        title: String,
        data: String,
        format: Format,
        source: Option<String>,
        sensitive: bool,
    },
    Conversation {
        conversation: u64,
    },
    MessagePosition {
        conversation: u64,
        message: u64,
    },
    Conversations {
        source: Option<String>,
        since: Option<i64>,
        project: Option<u64>,
        limit: u16,
        offset: u64,
    },
    Messages {
        conversation: u64,
        limit: u16,
        offset: u64,
    },
    Search {
        source: Option<String>,
        since: Option<i64>,
        project: Option<u64>,
        query: String,
        limit: u16,
        offset: u64,
    },
    Context {
        exclude: Option<Vec<u64>>,
        project: u64,
        budget: u16,
        level: u8,
        query: Option<String>,
        conversation: Option<u64>,
    },
    PreviewHandoff {
        options: HandoffOptions,
    },
    ConfirmHandoff {
        options: HandoffOptions,
        review: String,
    },
    ClearHandoffs {
        project: u64,
        destination: String,
    },
    Files {
        project: Option<u64>,
        limit: u16,
        offset: u64,
    },
    Move {
        conversation: u64,
        project: u64,
    },
    Sensitivity {
        conversation: u64,
        sensitive: bool,
    },
    Forget {
        conversation: u64,
    },
    FileSensitivity {
        file: u64,
        sensitive: bool,
    },
    ForgetFile {
        file: u64,
    },
    Verify,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Transfer {
    ImportFile {
        project: u64,
        format: Format,
        sensitive: bool,
    },
    Backup,
    Portable {
        project: Option<u64>,
        kind: PackageKind,
    },
    ImportPortable,
    VerifyPortable,
    Incremental {
        project: Option<u64>,
    },
    ImportIncremental,
    VerifyIncremental,
    Reconstruct,
    SplitPortable {
        part_mib: u16,
    },
    JoinPortable,
    Export {
        project: Option<u64>,
    },
    Extract {
        file: u64,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageKind {
    Full,
    Lightweight,
    Context,
}

#[derive(Clone, Copy)]
pub enum Prompt {
    Import,
    Backup,
    Json,
    Extract,
    Package,
    Base,
    SavePackage,
    Delta,
    SaveDelta,
    OriginalsFolder,
    VolumesFolder,
    SaveVolumes,
    SaveJoined,
}

fn normalize(request: impl Serialize) -> Reply<Value> {
    let mut data = serde_json::to_value(request).map_err(|_| "invalid")?;
    data.as_object_mut()
        .ok_or("invalid")?
        .retain(|_, v| !v.is_null());
    Ok(data)
}

impl Request {
    pub fn validate(input: Value) -> Reply<Value> {
        let request: Self = serde_json::from_value(input).map_err(|_| "invalid")?;
        match request {
            Self::PreviewHandoff { options } => return options.request(None),
            Self::ConfirmHandoff { options, review } => return options.request(Some(review)),
            Self::ClearHandoffs {
                ref destination, ..
            } if destination.len() > 64 => {
                return Err("invalid");
            }
            _ => {}
        }
        if let Self::Import {
            format: Format::Legacy | Format::File,
            ..
        } = &request
        {
            return Err("invalid");
        }
        if let Self::Permit {
            client,
            access: Access::Write,
            ..
        } = &request
            && client == "local-ai"
        {
            return Err("invalid");
        }
        if let Self::Permit { client, .. } | Self::Exclude { client, .. } = &request
            && client.len() > 64
        {
            return Err("invalid");
        }
        normalize(request)
    }
}

impl Transfer {
    pub fn validate(input: Value) -> Reply<Self> {
        if ["path", "base", "directory", "directories"]
            .iter()
            .any(|key| input.get(*key).is_some())
        {
            return Err("invalid");
        }
        serde_json::from_value(input).map_err(|_| "invalid")
    }

    pub fn permitted(&self, incognito: bool) -> Reply<()> {
        if incognito
            && !matches!(
                self,
                Self::ImportFile {
                    format: Format::Txt
                        | Format::Md
                        | Format::Transcript
                        | Format::Json
                        | Format::Jsonl
                        | Format::Chatgpt
                        | Format::Claude
                        | Format::File,
                    ..
                }
            )
        {
            return Err("incognito");
        }
        Ok(())
    }

    /// Resolve every path using an explicit native choice. No command reaches
    /// the core if a picker is cancelled partway through a multi-file operation.
    pub fn collect(
        self,
        mut choose: impl FnMut(Prompt) -> Reply<Option<PathBuf>>,
    ) -> Reply<Option<Value>> {
        use Prompt::*;
        let mut request = normalize(&self)?;
        let prompts: &[(&str, Prompt)] = match self {
            Self::ImportFile { .. } => &[("path", Import)],
            Self::Backup => &[("path", Backup)],
            Self::Export { .. } => &[("path", Json)],
            Self::Extract { .. } => &[("path", Extract)],
            Self::Portable { .. } => &[("path", SavePackage)],
            Self::ImportPortable | Self::VerifyPortable => &[("path", Package)],
            Self::Incremental { .. } => &[("base", Base), ("path", SaveDelta)],
            Self::ImportIncremental | Self::VerifyIncremental => &[("base", Base), ("path", Delta)],
            Self::Reconstruct => &[("path", Package), ("directories", OriginalsFolder)],
            Self::SplitPortable { .. } => &[("path", Package), ("directory", SaveVolumes)],
            Self::JoinPortable => &[("directory", VolumesFolder), ("path", SaveJoined)],
        };
        for &(field, prompt) in prompts {
            let Some(mut path) = choose(prompt)? else {
                return Ok(None);
            };
            if matches!(prompt, SaveVolumes) {
                path.push("Mnemos-Volumes");
            }
            let selected = Value::String(path.to_str().ok_or("location")?.to_owned());
            request[field] = if field == "directories" {
                Value::Array(vec![selected])
            } else {
                selected
            };
        }
        Ok(Some(request))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn incognito_rejects_legacy_archives_and_external_copies() {
        let archive = Transfer::ImportFile {
            project: 1,
            format: Format::Legacy,
            sensitive: false,
        };
        assert_eq!(archive.permitted(true), Err("incognito"));
        assert_eq!(archive.permitted(false), Ok(()));
        assert_eq!(Transfer::Backup.permitted(true), Err("incognito"));
        assert_eq!(
            Transfer::Extract { file: 1 }.permitted(true),
            Err("incognito")
        );
        assert_eq!(Transfer::VerifyPortable.permitted(true), Err("incognito"));
    }

    #[test]
    fn privacy_requests_have_a_small_typed_vocabulary() {
        let profile = Request::validate(json!({"op":"privacy","mode":"local_only"})).unwrap();
        assert_eq!(profile["mode"], "local_only");
        for invalid in [
            json!({"op":"privacy","mode":"send_all"}),
            json!({"op":"permit","client":"local-ai","access":"write","project":1}),
            json!({"op":"permit","client":"browser","access":"admin","project":1}),
            json!({"op":"exclude","client":"browser","project":1,"kind":"file","blocked":true,"path":"private"}),
            json!({"op":"permit","client":"mcp:".to_owned()+&"x".repeat(61),"access":"deny","project":1}),
        ] {
            assert!(Request::validate(invalid).is_err());
        }
    }

    #[test]
    fn webview_cannot_pass_a_filesystem_path_or_bypass_picker() {
        for request in [
            json!({"op":"import_file","project":1,"format":"txt","sensitive":false,"path":"/test"}),
            json!({"op":"extract","file":1,"path":"/test"}),
            json!({"op":"export","path":"/test"}),
            json!({"op":"backup","path":"/test"}),
            json!({"op":"unknown","project":1}),
            json!({"op":"reconstruct","directories":["/test"]}),
            json!({"op":"incremental","base":"/test"}),
            json!({"op":"join_portable","directory":"/test"}),
        ] {
            assert!(Request::validate(request.clone()).is_err());
            assert!(Transfer::validate(request).is_err());
        }
        assert!(Request::validate(json!({"op":"backup"})).is_err());
        assert!(Transfer::Backup.permitted(true).is_err());
        assert!(Transfer::Export { project: None }.permitted(true).is_err());
        assert!(Transfer::Extract { file: 1 }.permitted(true).is_err());
    }

    #[test]
    fn every_multi_path_transfer_requires_all_choices() {
        for transfer in [
            Transfer::Incremental { project: None },
            Transfer::ImportIncremental,
            Transfer::VerifyIncremental,
            Transfer::Reconstruct,
            Transfer::SplitPortable { part_mib: 8 },
            Transfer::JoinPortable,
        ] {
            assert!(transfer.permitted(true).is_err());
            let mut first = Some(PathBuf::from("selected"));
            let result = transfer.collect(|_| Ok(first.take())).unwrap();
            assert!(result.is_none());
        }
    }

    #[test]
    fn missing_optional_scope_is_omitted_from_the_core_request() {
        let request = json!({"op":"conversations","limit":10,"offset":0});
        assert_eq!(Request::validate(request.clone()).unwrap(), request);
    }

    #[test]
    fn a_desktop_preview_cannot_write_confirmation_metadata() {
        let options = json!({"project":1,"destination":"orbit-8","retained":false,
            "valid_minutes":60,"level":2,"budget":500,"exclude":[]});
        let mut preview = json!({"op":"preview_handoff","options":options});
        let request = Request::validate(preview.clone()).unwrap();
        assert_eq!(request["op"], "handoff");
        assert!(request.get("confirm_shared").is_none());
        assert!(Request::validate(request).is_err());
        preview["options"]["confirm_shared"] = json!("a".repeat(64));
        assert!(Request::validate(preview).is_err());
        let mut confirm = json!({"op":"confirm_handoff","options":options,"review":"wrong"});
        assert!(Request::validate(confirm.clone()).is_err());
        confirm["review"] = json!("e".repeat(64));
        let request = Request::validate(confirm.clone()).unwrap();
        assert_eq!(request["confirm_shared"], confirm["review"]);
        confirm["options"]["recipient"] = json!("external");
        assert!(Request::validate(confirm).is_err());
    }
}
