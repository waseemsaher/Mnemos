use crate::{Vault, looks_sensitive, retrieval::normalize};
use anyhow::{Context, Result, ensure};
use mnemos_importers::{Conversation, Entry, Message};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

const MAX_FILE: u64 = 128 << 20;

pub(crate) fn label(text: &str, max: usize) -> Result<()> {
    ensure!(
        !text.trim().is_empty() && text.len() <= max && !text.contains('\0'),
        "Invalid label"
    );
    Ok(())
}

pub(crate) fn project_exists(db: &Connection, id: i64) -> Result<()> {
    db.query_row("SELECT 1 FROM projects WHERE id=?", [id], |_| Ok(()))
        .context("Unknown project")
}

pub(crate) fn touch(db: &Connection, id: i64) -> Result<()> {
    crate::automation::bump(db)?;
    db.execute("UPDATE projects SET updated=unixepoch() WHERE id=?", [id])?;
    Ok(())
}

fn digest(c: &Conversation, file: bool) -> Result<Vec<u8>> {
    let mut h = Sha256::new();
    h.update([file as u8]);
    h.update(serde_json::to_vec(&(&c.title, &c.source))?);
    for m in &c.messages {
        h.update(serde_json::to_vec(m)?);
    }
    Ok(h.finalize().to_vec())
}

pub(crate) fn index(
    db: &Connection,
    id: i64,
    body: &str,
    title: &str,
    sensitive: bool,
) -> Result<()> {
    let sql = if sensitive {
        "INSERT INTO local_idx(rowid,body,title) VALUES(?,?,?)"
    } else {
        "INSERT INTO share_idx(rowid,body,title) VALUES(?,?,?)"
    };
    db.prepare_cached(sql)?
        .execute(params![id, normalize(body), title])?;
    Ok(())
}

pub(crate) fn unindex(db: &Connection, id: i64) -> Result<()> {
    for sql in [
        "DELETE FROM handoff_receipts WHERE message IN (SELECT id FROM messages WHERE conversation=?)",
        "DELETE FROM share_idx WHERE rowid IN (SELECT id FROM messages WHERE conversation=?)",
        "DELETE FROM local_idx WHERE rowid IN (SELECT id FROM messages WHERE conversation=?)",
    ] {
        db.execute(sql, [id])?;
    }
    Ok(())
}

/// Use the current detector on an older record, including fields that are not
/// present in an excerpt. Stream one message at a time for long conversations.
pub(crate) fn contains_sensitive_text(db: &Connection, id: i64) -> Result<bool> {
    let mut meta = db.prepare_cached(
        "SELECT c.title,c.source,m.tags FROM conversations c
         LEFT JOIN memories m ON m.id=c.id WHERE c.id=?",
    )?;
    let mut metadata = meta.query([id])?;
    let row = metadata.next()?.context("Unknown conversation")?;
    if looks_sensitive(row.get_ref(0)?.as_str()?) || looks_sensitive(row.get_ref(1)?.as_str()?) {
        return Ok(true);
    }
    if let Some(tags) = row.get_ref(2)?.as_str_or_null()?
        && serde_json::from_str::<Vec<String>>(tags)?
            .iter()
            .any(|tag| looks_sensitive(tag))
    {
        return Ok(true);
    }
    let mut query = db.prepare_cached("SELECT role,content FROM messages WHERE conversation=?")?;
    let mut rows = query.query([id])?;
    while let Some(row) = rows.next()? {
        if looks_sensitive(row.get_ref(0)?.as_str()?) || looks_sensitive(row.get_ref(1)?.as_str()?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn sensitivity(db: &Connection, id: i64, sensitive: bool) -> Result<()> {
    crate::automation::bump(db)?;
    if sensitive {
        for child in crate::memory::derived(db, id)? {
            crate::memory::restrict(db, child)?;
        }
    } else {
        ensure!(
            !contains_sensitive_text(db, id)?,
            "Detected sensitive text. Import a redacted copy before sharing"
        );
    }
    let title: String = db.query_row("SELECT title || ' ' || coalesce((SELECT tags FROM memories WHERE id=?1),'') FROM conversations WHERE id=?1", [id], |r| {
        r.get(0)
    })?;
    let title = normalize(&title);
    unindex(db, id)?;
    let mut q = db.prepare("SELECT id,content FROM messages WHERE conversation=?")?;
    let mut rows = q.query([id])?;
    while let Some(r) = rows.next()? {
        index(db, r.get(0)?, r.get_ref(1)?.as_str()?, &title, sensitive)?;
    }
    db.execute(
        "UPDATE files SET sensitive=? WHERE conversation=?",
        params![sensitive, id],
    )?;
    db.execute(
        "UPDATE conversations SET sensitive=?,updated=unixepoch() WHERE id=?",
        params![sensitive, id],
    )?;
    Ok(())
}

pub(crate) fn insert(
    db: &Connection,
    project: i64,
    c: Conversation,
    sensitive: bool,
    file: bool,
) -> Result<(i64, bool)> {
    label(&c.title, 1024)?;
    label(&c.source, 128)?;
    ensure!(
        (1..=100_000).contains(&c.messages.len()),
        "Invalid message count"
    );
    let hash = digest(&c, file)?;
    let sensitive = sensitive
        || c.sensitive
        || looks_sensitive(&c.title)
        || looks_sensitive(&c.source)
        || c.messages
            .iter()
            .any(|m| looks_sensitive(&m.role) || looks_sensitive(&m.content));
    if let Some((id, was_sensitive)) = db
        .query_row(
            "SELECT id,sensitive FROM conversations WHERE project=? AND digest=?",
            params![project, hash],
            |r| Ok((r.get(0)?, r.get::<_, bool>(1)?)),
        )
        .optional()?
    {
        if sensitive && !was_sensitive {
            sensitivity(db, id, true)?;
        }
        return Ok((id, false));
    }
    db.execute(
        "INSERT INTO conversations(project,title,source,digest,sensitive) VALUES(?,?,?,?,?)",
        params![project, c.title, c.source, hash, sensitive],
    )?;
    let id = db.last_insert_rowid();
    let title = normalize(&c.title);
    let mut stmt = db.prepare_cached(
        "INSERT INTO messages(conversation,role,content,timestamp) VALUES(?,?,?,?)",
    )?;
    for m in c.messages {
        label(&m.content, 4 << 20)?;
        label(&m.role, 64)?;
        stmt.execute(params![id, m.role, m.content, m.timestamp])?;
        index(db, db.last_insert_rowid(), &m.content, &title, sensitive)?;
    }
    Ok((id, true))
}

pub(crate) fn checksum(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub(crate) fn save_file(
    db: &Connection,
    project: i64,
    name: String,
    bytes: Vec<u8>,
    protected: bool,
    sensitive: bool,
) -> Result<bool> {
    label(&name, 4096)?;
    ensure!(bytes.len() as u64 <= MAX_FILE, "Attachment exceeds 128 MiB");
    let sha = checksum(&bytes);
    let ext = Path::new(&name)
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let protected = protected
        || mnemos_importers::is_protected(&name)
        || db
            .prepare("SELECT 1 FROM files WHERE sha256=? AND protected=1")?
            .exists([&sha])?;
    if protected {
        let linked = db
            .prepare("SELECT conversation FROM files WHERE sha256=? AND protected=0 AND conversation IS NOT NULL")?
            .query_map([&sha], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for &id in &linked {
            ensure!(
                crate::memory::derived(db, id)?.is_empty(),
                "A protected duplicate would remove a memory source. Review linked memories first"
            );
        }
        db.execute(
            "UPDATE files SET protected=1,sensitive=1,conversation=NULL WHERE sha256=? AND protected=0",
            [&sha],
        )?;
        for c in linked {
            remove(db, c)?;
        }
    }
    if let Some(conversation) = db
        .query_row(
            "SELECT conversation FROM files WHERE project=? AND name=? AND sha256=?",
            params![project, name, sha],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
    {
        if sensitive {
            if let Some(c) = conversation {
                sensitivity(db, c, true)?;
            } else {
                db.execute(
                    "UPDATE files SET sensitive=1 WHERE project=? AND name=? AND sha256=?",
                    params![project, name, sha],
                )?;
            }
        }
        return Ok(false);
    }
    let mut conversation = None;
    if !protected
        && bytes.len() <= 4 << 20
        && name.len() <= 1024
        && matches!(
            ext.as_str(),
            "txt"
                | "md"
                | "json"
                | "jsonl"
                | "csv"
                | "rs"
                | "ts"
                | "js"
                | "py"
                | "html"
                | "toml"
                | "css"
                | "go"
                | "java"
                | "c"
                | "cpp"
                | "yaml"
                | "yml"
        )
        && let Ok(text) = std::str::from_utf8(&bytes)
        && !text.contains('\0')
        && !text.trim().is_empty()
    {
        let c = Conversation {
            sensitive,
            title: name.clone(),
            source: "file".into(),
            messages: vec![Message {
                role: "unknown".into(),
                content: text.to_owned(),
                timestamp: None,
            }],
        };
        conversation = Some(insert(db, project, c, sensitive, true)?.0);
    }
    db.execute(
        "INSERT INTO blobs(sha256,data) VALUES(?,?) ON CONFLICT DO NOTHING",
        params![sha, bytes],
    )?;
    db.execute(
        "INSERT INTO files(project,name,sha256,protected,conversation,sensitive,stored_at,version)
          VALUES(?1,?2,?3,?4,?5,coalesce((SELECT sensitive FROM conversations WHERE id=?5),?6),unixepoch(),
            (SELECT coalesce(max(version),0)+1 FROM files WHERE project=?1 AND name=?2))",
        params![project, name, sha, protected, conversation, sensitive || protected || crate::looks_sensitive(&name)],
    )?;
    Ok(true)
}

fn remove(db: &Connection, id: i64) -> Result<()> {
    crate::automation::bump(db)?;
    db.execute("INSERT OR IGNORE INTO automation_tombstones SELECT grant_id,remote,branch FROM automation_conversations WHERE conversation=?", [id])?;
    let denied: Option<(i64,String)> = db.query_row("SELECT ac.grant_id,m.content FROM automation_claims ac JOIN messages m ON m.conversation=ac.memory WHERE ac.memory=?", [id], |r|Ok((r.get(0)?,r.get(1)?))).optional()?;
    if let Some((grant, body)) = denied {
        db.execute(
            "INSERT OR IGNORE INTO automation_suppressed VALUES(?,?)",
            params![grant, checksum(body.as_bytes())],
        )?;
    }

    // Sources cannot be claims themselves. Remove linked claims and old versions too.
    for child in crate::memory::derived(db, id)? {
        unindex(db, child)?;
        db.execute("DELETE FROM conversations WHERE id=?", [child])?;
    }
    unindex(db, id)?;
    ensure!(
        db.execute("DELETE FROM conversations WHERE id=?", [id])? == 1,
        "Unknown conversation"
    );
    Ok(())
}

#[derive(Default)]
struct Counts {
    imported: u64,
    duplicates: u64,
    files: u64,
}

impl Vault {
    pub(crate) fn project(&mut self, name: &str, aliases: Option<Vec<String>>) -> Result<Value> {
        let name = name.trim();
        label(name, 256)?;
        if let Some(list) = &aliases {
            ensure!(list.len() <= 32, "Too many aliases");
            for a in list {
                label(a, 256)?;
            }
        }
        let aliases = aliases.map(|a| serde_json::to_string(&a)).transpose()?;
        let id:i64=self.db.query_row("INSERT INTO projects(name,aliases) VALUES(?1,coalesce(?2,'[]'))
            ON CONFLICT(name) DO UPDATE SET aliases=coalesce(?2,aliases),updated=unixepoch() RETURNING id",
            params![name,aliases],|r|r.get(0))?;
        Ok(json!({"id":id}))
    }

    pub(crate) fn ingest(
        &mut self,
        project: i64,
        sensitive: bool,
        load: impl FnOnce(&mut dyn FnMut(Entry) -> Result<()>) -> Result<()>,
    ) -> Result<Value> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        project_exists(&tx, project)?;
        let sensitive = sensitive || crate::privacy::mode(&tx)? == "private_cloud";
        let mut count = Counts::default();
        load(&mut |entry| {
            match entry {
                Entry::Conversation(c) => {
                    if insert(&tx, project, c, sensitive, false)?.1 {
                        count.imported += 1;
                    } else {
                        count.duplicates += 1;
                    }
                }
                Entry::File {
                    path,
                    bytes,
                    protected,
                } => {
                    if save_file(&tx, project, path, bytes, protected, sensitive)? {
                        count.files += 1;
                    } else {
                        count.duplicates += 1;
                    }
                }
            }
            Ok(())
        })?;
        touch(&tx, project)?;
        tx.commit()?;
        Ok(json!({"imported":count.imported,"duplicates":count.duplicates,"files":count.files}))
    }

    pub(crate) fn import_file(
        &mut self,
        project: i64,
        sensitive: bool,
        path: &Path,
        format: &str,
    ) -> Result<Value> {
        let temporary = self.password.is_none();
        ensure!(
            !temporary || format != "legacy",
            "Archive import disabled in incognito"
        );
        self.ingest(project, sensitive, |emit| {
            if !temporary && format != "file" {
                return mnemos_importers::import_export(path, format, emit);
            }
            let protected = mnemos_importers::protected_path(path);
            ensure!(
                !protected || format == "file",
                "Protected files require attachment import"
            );
            let max = if temporary { 8 << 20 } else { MAX_FILE };
            let bytes = mnemos_importers::read_attachment_limited(path, max)?;
            ensure!(
                !temporary || !bytes.starts_with(b"PK\x03\x04"),
                "Archive import disabled in incognito"
            );
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .context("Invalid file name")?;
            if format == "file" {
                emit(Entry::File {
                    path: name.into(),
                    bytes,
                    protected,
                })
            } else {
                let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
                for c in mnemos_importers::parse(format, title, &bytes)? {
                    emit(Entry::Conversation(c))?;
                }
                Ok(())
            }
        })
    }

    pub(crate) fn modify(
        &mut self,
        id: i64,
        project: Option<i64>,
        sensitive: Option<bool>,
    ) -> Result<Value> {
        let tx = self.db.transaction()?;
        let old: i64 = tx.query_row("SELECT project FROM conversations WHERE id=?", [id], |r| {
            r.get(0)
        })?;
        if sensitive.is_some() || project.is_some() {
            ensure!(
                !tx.prepare("SELECT 1 FROM memories WHERE id=?")?
                    .exists([id])?,
                "Use revise for a versioned memory"
            );
        }
        if let Some(sensitive) = sensitive {
            ensure!(
                sensitive
                    || !tx
                        .prepare("SELECT 1 FROM files WHERE conversation=? AND protected=1")?
                        .exists([id])?,
                "Protected files must remain private"
            );
            sensitivity(&tx, id, sensitive)?;
        } else if let Some(project) = project {
            project_exists(&tx, project)?;
            ensure!(
                crate::memory::derived(&tx, id)?.is_empty(),
                "Moving would separate a linked memory from its source"
            );
            tx.execute("DELETE FROM handoff_receipts WHERE message IN (SELECT id FROM messages WHERE conversation=?)",[id])?;
            tx.execute(
                "UPDATE conversations SET project=?,updated=unixepoch() WHERE id=?",
                [project, id],
            )?;
            tx.execute(
                "UPDATE files SET project=?1,version=(SELECT coalesce(max(v.version),0)+1 FROM files v WHERE v.project=?1 AND v.name=files.name)
                 WHERE conversation=?2 AND project<>?1",
                [project, id],
            )?;
            touch(&tx, project)?;
        } else {
            ensure!(
                !tx.prepare("SELECT 1 FROM files WHERE conversation=?")?
                    .exists([id])?,
                "Remove the indexed file to forget this conversation"
            );
            remove(&tx, id)?;
        }
        touch(&tx, old)?;
        tx.commit()?;
        Ok(json!({"id":id}))
    }

    pub(crate) fn file_sensitivity(&mut self, id: i64, sensitive: bool) -> Result<Value> {
        let tx = self.db.transaction()?;
        let (project, protected, conversation, name): (i64, bool, Option<i64>, String) = tx
            .query_row(
                "SELECT project,protected,conversation,name FROM files WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
        ensure!(
            sensitive
                || (!protected
                    && !looks_sensitive(&name)
                    && !mnemos_importers::is_protected(&name)),
            "Protected files must remain private"
        );
        if let Some(source) = conversation {
            sensitivity(&tx, source, sensitive)?;
        } else {
            tx.execute(
                "UPDATE files SET sensitive=? WHERE id=?",
                params![sensitive, id],
            )?;
        }
        touch(&tx, project)?;
        tx.commit()?;
        Ok(json!({"id":id,"sensitive":sensitive}))
    }

    pub(crate) fn forget_file(&mut self, id: i64) -> Result<Value> {
        let tx = self.db.transaction()?;
        let (project, c, sha): (i64, Option<i64>, String) = tx.query_row(
            "DELETE FROM files WHERE id=? RETURNING project,conversation,sha256",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if let Some(c) = c {
            remove(&tx, c)?;
        }
        tx.execute(
            "DELETE FROM blobs WHERE sha256=?1 AND NOT EXISTS(SELECT 1 FROM files WHERE sha256=?1)",
            [sha],
        )?;
        touch(&tx, project)?;
        tx.commit()?;
        Ok(json!({"id":id}))
    }
}
