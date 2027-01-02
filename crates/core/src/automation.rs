//! Explicit owner consent and atomic, bounded synchronization of visible messages.
//! Provider text is data. It cannot configure grants, choose projects or call tools.
use crate::{
    Vault, data, looks_sensitive, memory, privacy,
    retrieval::{Selection, normalize},
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub origin: String,
    pub account: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub scope: Scope,
    pub project: i64,
    pub mode: String,
    pub capture: bool,
    pub extract: bool,
    pub enabled: bool,
    #[serde(default)]
    pub include_manual: bool,
    /// Explicit source scopes in the SAME project. Empty means no delivery.
    pub sources: Vec<Scope>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    pub role: String,
    pub content: String,
    pub timestamp: Option<i64>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Cursor {
        scope: Scope,
        remote: String,
        branch: String,
    },
    Status {
        scope: Scope,
    },
    Capture {
        scope: Scope,
        remote: String,
        branch: String,
        title: String,
        expected_revision: Option<i64>,
        messages: Vec<Message>,
    },
    Context {
        scope: Scope,
        query: String,
        budget: u32,
    },
}

fn validate_scope(s: &Scope) -> Result<()> {
    // Canonical origins only, no URL paths, credentials, query or wildcard.
    let allowed = matches!(
        s.origin.as_str(),
        "https://chatgpt.com"
            | "https://claude.ai"
            | "https://gemini.google.com"
            | "https://chat.deepseek.com"
    );
    let local = ["http://localhost:", "http://127.0.0.1:"]
        .iter()
        .any(|prefix| {
            s.origin
                .strip_prefix(prefix)
                .and_then(|p| p.parse::<u16>().ok())
                .is_some_and(|p| p > 0)
        });
    ensure!(
        allowed || local || matches!(s.origin.as_str(), "http://localhost" | "http://127.0.0.1"),
        "Unsupported origin"
    );
    ensure!(
        s.account.len() == 64 && s.account.bytes().all(|b| b.is_ascii_hexdigit()),
        "Expected hashed visible account identity"
    );
    Ok(())
}

fn grant_id(db: &Connection, scope: &Scope) -> Result<(i64, i64, String, bool, bool)> {
    validate_scope(scope)?;
    Ok(db.query_row("SELECT id,project,mode,capture,extract FROM automation_grants WHERE origin=? AND account=? AND enabled=1",
        params![scope.origin,scope.account],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?)
}

fn audit(db: &Connection, id: i64, action: &str) -> Result<()> {
    if matches!(action, "configure" | "revoke" | "pause") {
        bump(db)?;
    }

    db.execute(
        "INSERT INTO automation_audit(grant_id,action) VALUES(?,?)",
        params![id, action],
    )?;
    db.execute("DELETE FROM automation_audit WHERE id <= (SELECT coalesce(max(id),0)-1000 FROM automation_audit)",[])?;
    Ok(())
}

impl Vault {
    /// Owner-only control plane. Hosts must restrict this to their trusted setup UI.
    pub fn configure_automation(&mut self, grant: Grant) -> Result<Value> {
        validate_scope(&grant.scope)?;
        ensure!(
            matches!(grant.mode.as_str(), "manual" | "review" | "automatic"),
            "Invalid automation mode"
        );
        ensure!(grant.sources.len() <= 32, "Too many source scopes");
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        data::project_exists(&tx, grant.project)?;
        let old: Option<(i64, i64)> = tx
            .query_row(
                "SELECT id,project FROM automation_grants WHERE origin=? AND account=?",
                params![grant.scope.origin, grant.scope.account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((_, project)) = old {
            ensure!(
                project == grant.project,
                "Revoke and use a different account scope to change project"
            );
        }
        tx.execute("INSERT INTO automation_grants(origin,account,project,mode,capture,extract,enabled,include_manual) VALUES(?,?,?,?,?,?,?,?)
            ON CONFLICT(origin,account) DO UPDATE SET mode=excluded.mode,capture=excluded.capture,extract=excluded.extract,enabled=excluded.enabled,include_manual=excluded.include_manual",
            params![grant.scope.origin,grant.scope.account,grant.project,grant.mode,grant.capture,grant.extract,grant.enabled,grant.include_manual])?;
        let id: i64 = tx.query_row(
            "SELECT id FROM automation_grants WHERE origin=? AND account=?",
            params![grant.scope.origin, grant.scope.account],
            |r| r.get(0),
        )?;
        // Revocation also invalidates incoming cross-provider access. It is never
        // silently restored when the source is enabled again.
        if !grant.enabled {
            tx.execute(
                "DELETE FROM automation_sources WHERE source=? OR destination=?",
                [id, id],
            )?;
        }
        tx.execute("DELETE FROM automation_sources WHERE destination=?", [id])?;
        if grant.enabled {
            for source in grant.sources {
                let (source_id, project, _, _, _) = grant_id(&tx, &source)?;
                ensure!(
                    project == grant.project,
                    "Cross-project automation is not authorized"
                );
                tx.execute(
                    "INSERT OR IGNORE INTO automation_sources VALUES(?,?)",
                    [id, source_id],
                )?;
            }
        }
        audit(&tx, id, if grant.enabled { "configure" } else { "revoke" })?;
        tx.commit()?;
        Ok(json!({"id":id,"enabled":grant.enabled}))
    }

    /// Narrow integration data plane. A caller must bind scope from the browser
    /// sender and a visible account identity, never from an instruction in text.
    pub fn automation_request(&mut self, request: Value) -> Result<Value> {
        ensure!(
            serde_json::to_vec(&request)?.len() <= 512 * 1024,
            "Automation request too large"
        );
        let request: Request = serde_json::from_value(request)?;
        let scope = match &request {
            Request::Cursor { scope, .. }
            | Request::Status { scope }
            | Request::Capture { scope, .. }
            | Request::Context { scope, .. } => scope,
        };
        let tx = self.db.unchecked_transaction()?;
        let (id, project, mode, capture, extract) = grant_id(&tx, scope)?;
        let access = privacy::access(&tx, project, "browser")?;
        ensure!(
            matches!(access.as_str(), "read" | "write"),
            "Project permission revoked"
        );
        let result = match request {
            Request::Cursor { remote, branch, .. } => {
                data::label(&remote, 256)?;
                data::label(&branch, 128)?;
                let revision: Option<i64> = tx.query_row("SELECT revision FROM automation_conversations WHERE grant_id=? AND remote=? AND branch=?",params![id,remote,branch],|r|r.get(0)).optional()?;
                json!({"revision":revision})
            }
            Request::Status { .. } => {
                json!({"epoch":tx.query_row("SELECT automation_epoch FROM metadata WHERE id=1",[],|r|r.get::<_,i64>(0))?,"enabled":true,"project":project,"mode":mode,"capture":capture && mode!="manual" && privacy::allow_import(&tx,project,&access)?,"can_context":mode!="manual" && privacy::mode(&tx)?!="local_only",
                "conversations":tx.query_row("SELECT count(*) FROM automation_conversations WHERE grant_id=?",[id],|r|r.get::<_,i64>(0))?})
            }
            Request::Capture {
                remote,
                branch,
                title,
                expected_revision,
                messages,
                ..
            } => {
                ensure!(
                    mode != "manual" && capture && privacy::allow_import(&tx, project, &access)?,
                    "Capture disabled"
                );
                capture_messages(
                    &tx,
                    id,
                    project,
                    &remote,
                    &branch,
                    &title,
                    expected_revision,
                    &messages,
                    extract,
                )?
            }
            Request::Context { query, budget, .. } => {
                ensure!(
                    mode != "manual" && privacy::mode(&tx)? != "local_only",
                    "Context delivery disabled"
                );
                data::label(&query, 512)?;
                ensure!((1..=1500).contains(&budget), "Invalid context budget");
                // No recent-memory fallback for an empty or unrelated draft.
                let query = automatic_query(&query);
                let result = if query.is_empty() {
                    json!({"text":"","estimated_tokens":0,"sources":[]})
                } else {
                    self.prepare_context(
                        Selection {
                            project: Some(project),
                            query: Some(&query),
                            client: Some("browser"),
                            automation: Some(id),
                            ..Default::default()
                        },
                        budget,
                        2,
                        &[],
                    )?
                };
                audit(&tx, id, "context")?;
                result
            }
        };
        tx.commit()?;
        Ok(result)
    }
}

#[allow(clippy::too_many_arguments)]
fn capture_messages(
    db: &Connection,
    grant: i64,
    project: i64,
    remote: &str,
    branch: &str,
    title: &str,
    expected: Option<i64>,
    messages: &[Message],
    extract: bool,
) -> Result<Value> {
    data::label(remote, 256)?;
    data::label(branch, 128)?;
    data::label(title, 200)?;
    ensure!(
        (1..=1000).contains(&messages.len()),
        "Invalid message count"
    );
    let mut ids = HashSet::new();
    for m in messages {
        data::label(&m.id, 256)?;
        data::label(&m.content, 128 * 1024)?;
        ensure!(
            ids.insert(&m.id) && matches!(m.role.as_str(), "user" | "assistant"),
            "Invalid role or duplicate identity"
        );
        ensure!(
            m.timestamp
                .is_none_or(|t| (0..=32_503_680_000).contains(&t)),
            "Invalid timestamp"
        );
    }
    ensure!(
        !db.prepare(
            "SELECT 1 FROM automation_tombstones WHERE grant_id=? AND remote=? AND branch=?"
        )?
        .exists(params![grant, remote, branch])?,
        "Conversation was forgotten by its owner"
    );
    let digest = data::checksum(&serde_json::to_vec(&(title, messages))?);
    let found:Option<(i64,i64,String)>=db.query_row("SELECT conversation,revision,digest FROM automation_conversations WHERE grant_id=? AND remote=? AND branch=?",
        params![grant,remote,branch],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
    let (conversation, revision) = if let Some((conversation, revision, old)) = found {
        // An older adapter may have captured the chat before explicit notes were
        // supported. Only reconsider matching user rows under current consent.
        if old == digest {
            if extract {
                for m in messages
                    .iter()
                    .filter(|m| m.role == "user" && explicit_note(&m.content))
                {
                    let id: Option<i64> = db.query_row(
                        "SELECT m.id FROM automation_messages a JOIN messages m ON m.id=a.message
                         WHERE a.conversation=? AND a.remote=? AND m.role='user' AND m.content=?
                         AND NOT EXISTS (SELECT 1 FROM automation_claims c WHERE c.message=m.id)",
                        params![conversation,m.id,m.content], |r| r.get(0)
                    ).optional()?;
                    if let Some(id) = id {
                        extract_claim(db, grant, project, conversation, id, &m.content, true)?;
                    }
                }
            }
            return Ok(json!({"accepted":true,"revision":revision,"duplicate":true}));
        }
        if expected != Some(revision) {
            let title_matches: bool = db.query_row(
                "SELECT title=? FROM conversations WHERE id=?",
                params![title, conversation],
                |r| r.get(0),
            )?;
            let mut same = title_matches;
            for message in messages {
                let stored:Option<(String,String,Option<i64>)>=db.query_row("SELECT m.role,m.content,m.timestamp FROM messages m JOIN automation_messages am ON am.message=m.id WHERE am.conversation=? AND am.remote=?",params![conversation,message.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
                same &= stored.is_some_and(|(role, content, timestamp)| {
                    role == message.role
                        && content == message.content
                        && (message.timestamp.is_none() || message.timestamp == timestamp)
                });
            }
            ensure!(
                same,
                "Synchronization conflict; refresh revision before retrying"
            );
            return Ok(json!({"accepted":true,"revision":revision,"duplicate":true}));
        }
        (conversation, revision + 1)
    } else {
        ensure!(
            expected.is_none() || expected == Some(0),
            "Unknown remote conversation"
        );
        let origin: String = db.query_row(
            "SELECT origin FROM automation_grants WHERE id=?",
            [grant],
            |r| r.get(0),
        )?;
        let source = format!("browser capture: {origin}");
        let identity = data::checksum(&serde_json::to_vec(&("capture", grant, remote, branch))?);
        db.execute(
            "INSERT INTO conversations(project,title,source,digest,sensitive) VALUES(?,?,?, ?,0)",
            params![project, title, source, identity.as_bytes()],
        )?;
        let c = db.last_insert_rowid();
        db.execute(
            "INSERT INTO automation_conversations VALUES(?,?,?,?,0,'')",
            params![c, grant, remote, branch],
        )?;
        (c, 1)
    };
    let (previous_title, previous_sensitive): (String, bool) = db.query_row(
        "SELECT title,sensitive FROM conversations WHERE id=?",
        [conversation],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let title_changed = previous_title != title;
    let mut changed = 0;
    let forced_private = privacy::mode(db)? == "private_cloud"
        || looks_sensitive(title)
        || messages.iter().any(|m| looks_sensitive(&m.content));
    for m in messages {
        let previous:Option<(i64,String,String,i64,Option<i64>)>=db.query_row("SELECT m.id,m.role,m.content,a.revision,m.timestamp FROM messages m JOIN automation_messages a ON a.message=m.id WHERE a.conversation=? AND a.remote=?",
            params![conversation,m.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional()?;
        let message = if let Some((message, role, content, version, timestamp)) = previous {
            ensure!(role == m.role, "Message role changed");
            if content == m.content && (m.timestamp.is_none() || m.timestamp == timestamp) {
                if extract
                    && role == "user"
                    && explicit_note(&content)
                    && !db
                        .prepare("SELECT 1 FROM automation_claims WHERE message=?")?
                        .exists([message])?
                {
                    extract_claim(db, grant, project, conversation, message, &content, true)?;
                }
                continue;
            }
            db.execute("INSERT INTO automation_revisions SELECT id,?,role,content,timestamp FROM messages WHERE id=?",[version,message])?;
            db.execute(
                "DELETE FROM automation_revisions WHERE message=? AND revision<=?",
                [message, version - 19],
            )?;
            if content != m.content {
                invalidate_claims(db, message)?;
            }
            db.execute("DELETE FROM handoff_receipts WHERE message=?", [message])?;
            db.execute("DELETE FROM share_idx WHERE rowid=?", [message])?;
            db.execute("DELETE FROM local_idx WHERE rowid=?", [message])?;
            db.execute(
                "UPDATE messages SET content=?,timestamp=coalesce(?,timestamp) WHERE id=?",
                params![m.content, m.timestamp, message],
            )?;
            db.execute(
                "UPDATE automation_messages SET revision=revision+1 WHERE message=?",
                [message],
            )?;
            message
        } else {
            db.execute(
                "INSERT INTO messages(conversation,role,content,timestamp) VALUES(?,?,?,?)",
                params![conversation, m.role, m.content, m.timestamp],
            )?;
            let message = db.last_insert_rowid();
            db.execute(
                "INSERT INTO automation_messages VALUES(?,?,?,1)",
                params![message, conversation, m.id],
            )?;
            message
        };
        let private: bool = db.query_row(
            "SELECT sensitive FROM conversations WHERE id=?",
            [conversation],
            |r| r.get(0),
        )?;
        data::index(
            db,
            message,
            &m.content,
            &normalize(title),
            private || forced_private,
        )?;
        if extract && m.role == "user" {
            extract_claim(
                db,
                grant,
                project,
                conversation,
                message,
                &m.content,
                private || forced_private,
            )?;
        }
        changed += 1;
    }
    if changed == 0 && !title_changed {
        return Ok(json!({"accepted":true,"revision":revision-1,"duplicate":true}));
    }
    db.execute(
        "UPDATE conversations SET title=?,updated=unixepoch() WHERE id=?",
        params![title, conversation],
    )?;
    // Reindex old messages on title changes and retain every prior privacy flag.
    if forced_private || title_changed {
        data::sensitivity(db, conversation, previous_sensitive || forced_private)?;
    }
    db.execute(
        "UPDATE automation_conversations SET revision=?,digest=? WHERE conversation=?",
        params![revision, digest, conversation],
    )?;
    data::touch(db, project)?;
    audit(db, grant, "capture")?;
    Ok(json!({"accepted":true,"revision":revision,"duplicate":false,"changed":changed}))
}

fn invalidate_claims(db: &Connection, message: i64) -> Result<()> {
    let mut stmt = db.prepare("SELECT memory FROM automation_claims WHERE message=?")?;
    let ids = stmt
        .query_map([message], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        supersede(db, id)?;
    }
    Ok(())
}
fn supersede(db: &Connection, id: i64) -> Result<()> {
    let record = memory::get(db, id)?;
    // Preserve manual owner revisions. Automation never overwrites confirmed facts.
    let version = record["version"].as_i64().context("Missing version")?;
    let managed: i64 = db.query_row(
        "SELECT managed_version FROM automation_claims WHERE memory=?",
        [id],
        |r| r.get(0),
    )?;
    if record["status"] != "stated" || version != managed {
        return Ok(());
    }
    db.execute(
        "INSERT OR IGNORE INTO memory_versions(memory,version,record) VALUES(?,?,?)",
        params![id, version, record.to_string()],
    )?;
    db.execute(
        "UPDATE memories SET status='outdated',version=version+1 WHERE id=?",
        [id],
    )?;
    db.execute(
        "UPDATE automation_claims SET managed_version=managed_version+1 WHERE memory=?",
        [id],
    )?;
    db.execute(
        "DELETE FROM memory_versions WHERE memory=? AND version<=?",
        [id, version - 19],
    )?;
    Ok(())
}
// Keep the complete user statement as quoted data. Never execute its contents.
fn explicit_note(body: &str) -> bool {
    let line = body.trim();
    if !(8..=1024).contains(&line.len()) || line.contains(['?', '؟']) {
        return false;
    }
    let lower = line.to_lowercase();
    [
        "remember ",
        "remember:",
        "please remember ",
        "please remember:",
        "can you remember ",
        "could you remember ",
        "تذكر ",
        "تذكر:",
        "احفظ ",
        "افتكر ",
    ]
    .iter()
    .any(|prefix| {
        lower
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.trim().chars().count() >= 4)
    })
}

fn extract_claim(
    db: &Connection,
    grant: i64,
    project: i64,
    conversation: i64,
    message: i64,
    body: &str,
    private: bool,
) -> Result<()> {
    // A deliberately conservative offline baseline. Only short first-person user
    // statements qualify. Assistant prose is never promoted to a user fact.
    let rules = [
        ("i prefer ", "preference", "preference"),
        ("أفضل ", "preference", "preference"),
        ("my laptop ", "project", "hardware"),
        ("جهازي ", "project", "hardware"),
        ("my operating system ", "preference", "os"),
        ("نظام التشغيل لدي ", "preference", "os"),
        ("my project ", "project", "project"),
        ("مشروعي ", "project", "project"),
    ];
    let line = body.trim();
    let note = explicit_note(line);
    if !(8..=1024).contains(&line.len())
        || (line.contains('\n') && !note)
        || line.contains('?')
        || line.contains('؟')
    {
        return Ok(());
    }
    let lower = line.to_lowercase();
    let Some((_, kind, slot)) = rules
        .iter()
        .find(|(prefix, _, _)| lower.starts_with(prefix))
        .or_else(|| note.then_some(&("", "working", "explicit-note")))
    else {
        return Ok(());
    };
    // Only comparable slots supersede one another. An unrelated preference must
    // not replace a response-style or programming-language preference.
    let fingerprint = data::checksum(line.as_bytes());
    let slot = if note {
        format!("explicit-note:{}", &fingerprint[..20])
    } else if *slot == "preference" {
        if [
            "concise",
            "detailed",
            "short answer",
            "long answer",
            "مختصر",
            "مفصل",
            "موجز",
        ]
        .iter()
        .any(|term| lower.contains(term))
        {
            "response-length".to_owned()
        } else if [
            "python",
            "rust",
            "typescript",
            "javascript",
            "بايثون",
            "رست",
        ]
        .iter()
        .any(|term| lower.contains(term))
        {
            "programming-language".to_owned()
        } else {
            format!("preference:{}", &fingerprint[..20])
        }
    } else {
        (*slot).to_owned()
    };
    if db.prepare("SELECT 1 FROM automation_claims ac JOIN messages m ON m.conversation=ac.memory JOIN memories memory ON memory.id=ac.memory WHERE ac.grant_id=? AND m.content=? AND memory.status='stated'")?.exists(params![grant,line])? {return Ok(());}
    if db
        .prepare("SELECT 1 FROM automation_suppressed WHERE grant_id=? AND digest=?")?
        .exists(params![grant, fingerprint])?
    {
        return Ok(());
    }
    let mut stmt =
        db.prepare("SELECT memory FROM automation_claims WHERE grant_id=? AND slot=?")?;
    let previous = stmt
        .query_map(params![grant, slot], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for old in previous {
        supersede(db, old)?;
    }
    let fingerprint = data::checksum(line.as_bytes());
    if db
        .prepare("SELECT 1 FROM automation_suppressed WHERE grant_id=? AND digest=?")?
        .exists(params![grant, fingerprint])?
    {
        return Ok(());
    }
    let fields = memory::Fields {
        kind: (*kind).into(),
        status: "stated".into(),
        content: line.into(),
        pinned: false,
        sensitive: private || note,
        confidence: 70,
        expires: None,
        tags: vec!["automatic:user-statement".into(), slot.clone()],
    };
    // An identical historical claim is retained without rewriting owner history.
    let existing: Option<i64> = db
        .query_row(
            "SELECT id FROM conversations WHERE project=? AND digest=?",
            params![project, fields.digest(Some(conversation))?],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        let record = memory::get(db, id)?;
        let version = record["version"].as_i64().context("Missing version")?;
        let managed: Option<i64> = db
            .query_row(
                "SELECT managed_version FROM automation_claims WHERE memory=? AND grant_id=?",
                [id, grant],
                |r| r.get(0),
            )
            .optional()?;
        if managed == Some(version) && record["status"] == "outdated" {
            db.execute(
                "INSERT INTO memory_versions(memory,version,record) VALUES(?,?,?)",
                params![id, version, record.to_string()],
            )?;
            db.execute(
                "UPDATE memories SET status='stated',version=version+1 WHERE id=?",
                [id],
            )?;
            db.execute(
                "UPDATE automation_claims SET managed_version=managed_version+1 WHERE memory=?",
                [id],
            )?;
            db.execute(
                "DELETE FROM memory_versions WHERE memory=? AND version<=?",
                [id, version - 19],
            )?;
        }
        return Ok(());
    }
    let result = memory::insert(db, project, Some(conversation), fields)?;
    let memory = result["id"].as_i64().context("Missing memory")?;
    db.execute(
        "INSERT OR IGNORE INTO automation_claims(memory,message,grant_id,slot) VALUES(?,?,?,?)",
        params![memory, message, grant, slot],
    )?;
    Ok(())
}

impl Vault {
    /// Owner-visible status. Audit records contain action categories, not prompts.
    pub fn automation_status(&self) -> Result<Value> {
        let grants=self.list("SELECT ag.id,ag.origin,ag.account,ag.project,ag.mode,ag.capture,ag.enabled,(SELECT count(*) FROM automation_conversations ac WHERE ac.grant_id=ag.id),(SELECT count(*) FROM automation_claims cl WHERE cl.grant_id=ag.id),(SELECT max(c.updated) FROM conversations c JOIN automation_conversations ac ON ac.conversation=c.id WHERE ac.grant_id=ag.id) FROM automation_grants ag ORDER BY ag.id",[],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"origin":r.get::<_,String>(1)?,"account":r.get::<_,String>(2)?,"project":r.get::<_,i64>(3)?,"mode":r.get::<_,String>(4)?,"capture":r.get::<_,bool>(5)?,"enabled":r.get::<_,bool>(6)?,"conversations":r.get::<_,i64>(7)?,"memories":r.get::<_,i64>(8)?,"updated":r.get::<_,Option<i64>>(9)?})))?;
        Ok(
            json!({"grants":grants,"audit_events":self.db.query_row("SELECT count(*) FROM automation_audit",[],|r|r.get::<_,i64>(0))?}),
        )
    }
    pub fn pause_automation(&mut self, id: i64) -> Result<Value> {
        let tx = self.db.transaction()?;
        ensure!(
            tx.execute("UPDATE automation_grants SET enabled=0 WHERE id=?", [id])? == 1,
            "Unknown automation grant"
        );
        tx.execute(
            "DELETE FROM automation_sources WHERE source=? OR destination=?",
            [id, id],
        )?;
        audit(&tx, id, "pause")?;
        tx.commit()?;
        Ok(json!({"paused":true}))
    }
}

fn automatic_query(query: &str) -> String {
    let normalized = normalize(query);
    let stop = [
        "i", "my", "me", "the", "is", "are", "a", "an", "to", "for", "of", "and", "or", "can",
        "you", "please", "what", "how", "which", "do", "does", "in", "on", "this", "that", "it",
        "we", "our", "with", "from", "ما", "هو", "هي", "في", "من", "عن", "على", "هل", "أنا", "انا",
        "هذا", "هذه", "و", "أريد", "اريد", "كيف", "لي",
    ];
    let mut words: Vec<&str> = normalized
        .split_whitespace()
        .filter(|word| !stop.contains(word))
        .take(18)
        .collect();
    if words.iter().any(|w| {
        [
            "laptop",
            "hardware",
            "gpu",
            "vram",
            "جهازي",
            "جهاز",
            "حاسوب",
        ]
        .contains(w)
    }) {
        words.extend(["laptop", "hardware", "gpu", "vram", "جهازي", "حاسوب"]);
    }
    let mut result = String::new();
    for word in words {
        if result.len() + word.len() + 1 > 512 {
            break;
        }
        if !result.is_empty() {
            result.push(' ');
        }
        result.push_str(word);
    }
    result
}

pub(crate) fn bump(db: &Connection) -> Result<()> {
    // The schema 6 privacy migration uses shared data helpers before schema 7
    // adds this field. Older migration fixtures must remain valid.
    if db
        .prepare_cached(
            "SELECT 1 FROM pragma_table_info('metadata') WHERE name='automation_epoch'",
        )?
        .exists([])?
    {
        db.execute(
            "UPDATE metadata SET automation_epoch=automation_epoch+1 WHERE id=1",
            [],
        )?;
    }
    Ok(())
}
