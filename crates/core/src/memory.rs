//! Explicit, versioned claims. No transcript is promoted to a fact by inference.
use crate::{Vault, data, looks_sensitive, retrieval::normalize};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[derive(Deserialize, serde::Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fields {
    pub kind: String,
    pub status: String,
    pub content: String,
    pub pinned: bool,
    pub sensitive: bool,
    pub confidence: u8,
    pub expires: Option<i64>,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl Fields {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            matches!(
                self.kind.as_str(),
                "identity"
                    | "project"
                    | "episode"
                    | "working"
                    | "file"
                    | "decision"
                    | "preference"
                    | "relationship"
            ),
            "Unknown memory category"
        );
        ensure!(
            matches!(
                self.status.as_str(),
                "stated"
                    | "decided"
                    | "suggested"
                    | "confirmed"
                    | "inferred"
                    | "outdated"
                    | "question"
            ),
            "Unknown claim status"
        );
        ensure!(
            self.confidence <= 100 && self.tags.len() <= 24,
            "Invalid confidence or too many tags"
        );
        data::label(&self.content, 32768)?;
        for t in &self.tags {
            data::label(t, 64)?;
        }
        Ok(())
    }
    pub(crate) fn title(&self) -> String {
        format!("{} · {}", self.kind, self.status)
    }
    pub(crate) fn digest(&self, origin: Option<i64>) -> Result<Vec<u8>> {
        let mut h = Sha256::new();
        h.update([2]);
        h.update(serde_json::to_vec(&(&self.kind, &self.content, origin))?);
        Ok(h.finalize().to_vec())
    }
    fn private(&self, db: &Connection, project: i64, origin: Option<i64>) -> Result<bool> {
        let mut private = self.sensitive
            || looks_sensitive(&self.content)
            || self.tags.iter().any(|t| looks_sensitive(t));
        if let Some(id) = origin {
            // Only actual conversations or indexed files can be sources. No cycles.
            let restricted: bool = db
                .query_row(
                    "SELECT sensitive FROM conversations WHERE id=?1 AND project=?2
              AND NOT EXISTS(SELECT 1 FROM memories WHERE id=?1)",
                    [id, project],
                    |r| r.get(0),
                )
                .context("The source must be a conversation from this project")?;
            private |= restricted;
        }
        Ok(private)
    }
}

const SELECT: &str = "SELECT c.id,c.project,c.updated,c.sensitive,m.kind,m.status,m.pinned,
    m.confidence,m.source_conversation,m.expires,m.created,m.version,m.tags,b.content
    FROM memories m JOIN conversations c ON c.id=m.id JOIN messages b ON b.conversation=c.id";

fn read(r: &rusqlite::Row<'_>) -> Result<Value> {
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"project":r.get::<_,i64>(1)?,"updated":r.get::<_,i64>(2)?,
        "sensitive":r.get::<_,bool>(3)?,"kind":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,
        "pinned":r.get::<_,bool>(6)?,"confidence":r.get::<_,u8>(7)?,
        "source_conversation":r.get::<_,Option<i64>>(8)?,"expires":r.get::<_,Option<i64>>(9)?,
        "created":r.get::<_,i64>(10)?,"version":r.get::<_,i64>(11)?,
        "tags":serde_json::from_str::<Vec<String>>(r.get_ref(12)?.as_str()?)?,
        "content":r.get_ref(13)?.as_str()?
    }))
}

pub(crate) fn get(db: &Connection, id: i64) -> Result<Value> {
    let mut stmt = db.prepare_cached(&format!("{SELECT} WHERE c.id=?"))?;
    let mut rows = stmt.query([id])?;
    read(rows.next()?.context("Unknown memory")?)
}

/// Validate the stamp inside the same transaction as the change.
fn archive(db: &Connection, record: &Value) -> Result<()> {
    let id = record["id"].as_i64().context("Missing ID")?;
    let version = record["version"].as_i64().context("Missing version")?;
    db.execute(
        "INSERT INTO memory_versions(memory,version,record) VALUES(?,?,?)",
        params![id, version, serde_json::to_string(record)?],
    )?;
    db.execute(
        "DELETE FROM memory_versions WHERE memory=? AND version<=?",
        [id, version - 20],
    )?;
    Ok(())
}

pub(crate) fn derived(db: &Connection, source: i64) -> Result<Vec<i64>> {
    Ok(db
        .prepare_cached("SELECT id FROM memories WHERE source_conversation=?")?
        .query_map([source], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

pub(crate) fn restrict(db: &Connection, id: i64) -> Result<()> {
    let before = get(db, id)?;
    if before["sensitive"] == true {
        return Ok(());
    }
    archive(db, &before)?;
    data::sensitivity(db, id, true)?;
    db.execute("UPDATE memories SET version=version+1 WHERE id=?", [id])?;
    Ok(())
}

impl Vault {
    pub(crate) fn write_memory(&mut self, mut request: Value) -> Result<Value> {
        let body = request.as_object_mut().context("Expected an object")?;
        let op = body.remove("op").context("Expected operation")?;
        let get_fields = |v| {
            serde_json::from_value::<Fields>(v)
                .map_err(|_| anyhow::anyhow!("Invalid memory fields"))
        };
        if op == "remember" {
            let project = body
                .remove("project")
                .and_then(|v| v.as_i64())
                .context("Missing project")?;
            let source = match body.remove("source_conversation") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_i64().context("Expected source ID")?),
            };
            self.remember(project, source, get_fields(request)?)
        } else {
            let id = body
                .remove("id")
                .and_then(|v| v.as_i64())
                .context("Missing ID")?;
            let version = body
                .remove("version")
                .and_then(|v| v.as_i64())
                .context("Missing version")?;
            self.revise(id, version, get_fields(request)?)
        }
    }
    pub(crate) fn memories(&self, project: Option<i64>, limit: u32, offset: u32) -> Result<Value> {
        self.list(&format!("{SELECT} WHERE (?1 IS NULL OR c.project=?1) ORDER BY m.pinned DESC,c.updated DESC,c.id DESC LIMIT ?2 OFFSET ?3"),params![project,limit,offset],read)
    }
    pub(crate) fn memory_history(&self, id: i64) -> Result<Value> {
        self.list(
            "SELECT record FROM memory_versions WHERE memory=? ORDER BY version DESC",
            [id],
            |r| Ok(serde_json::from_str(r.get_ref(0)?.as_str()?)?),
        )
    }

    pub(crate) fn remember(
        &mut self,
        project: i64,
        source: Option<i64>,
        fields: Fields,
    ) -> Result<Value> {
        let db = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = insert(&db, project, source, fields)?;
        db.commit()?;
        Ok(result)
    }
    pub(crate) fn revise(&mut self, id: i64, version: i64, fields: Fields) -> Result<Value> {
        fields.validate()?;
        let db = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let before = get(&db, id)?;
        ensure!(
            before["version"] == version,
            "Memory changed. Reload before editing"
        );
        let project = before["project"].as_i64().context("Missing project")?;
        let source = before["source_conversation"].as_i64();
        let private = fields.private(&db, project, source)?;
        let title = fields.title();
        let tags = serde_json::to_string(&fields.tags)?;
        let digest = fields.digest(source)?;
        archive(&db, &before)?;
        data::unindex(&db, id)?;
        db.execute(
            "UPDATE conversations SET title=?,updated=unixepoch(),digest=?,sensitive=? WHERE id=?",
            params![title, digest, private, id],
        )?;
        db.execute("UPDATE memories SET kind=?,status=?,pinned=?,confidence=?,expires=?,tags=?,version=version+1 WHERE id=?",
           params![fields.kind,fields.status,fields.pinned,fields.confidence,fields.expires,tags,id])?;
        let message: i64 = db.query_row(
            "UPDATE messages SET content=?,timestamp=unixepoch() WHERE conversation=? RETURNING id",
            params![fields.content, id],
            |r| r.get(0),
        )?;
        data::index(
            &db,
            message,
            &fields.content,
            &normalize(&format!("{title} {tags}")),
            private,
        )?;
        data::touch(&db, project)?;
        db.commit()?;
        Ok(json!({"id":id,"version":version+1}))
    }
}

pub(crate) fn insert(
    db: &Connection,
    project: i64,
    source: Option<i64>,
    fields: Fields,
) -> Result<Value> {
    fields.validate()?;
    data::project_exists(db, project)?;
    let private = fields.private(db, project, source)?;
    let title = fields.title();
    let tags = serde_json::to_string(&fields.tags)?;
    let digest = fields.digest(source)?;
    db.execute(
        "INSERT INTO conversations(project,title,source,digest,sensitive) VALUES(?,?,'Memory',?,?)",
        params![project, title, digest, private],
    )
    .context("A memory with this content and source may already exist")?;
    let id = db.last_insert_rowid();
    db.execute("INSERT INTO messages(conversation,role,content,timestamp) VALUES(?,'unknown',?,unixepoch())",
            params![id,fields.content])?;
    let message = db.last_insert_rowid();
    db.execute("INSERT INTO memories(id,kind,status,source_conversation,pinned,confidence,expires,tags) VALUES(?,?,?,?,?,?,?,?)",
            params![id,fields.kind,fields.status,source,fields.pinned,fields.confidence,fields.expires,tags])?;
    data::index(
        db,
        message,
        &fields.content,
        &normalize(&format!("{title} {tags}")),
        private,
    )?;
    data::touch(db, project)?;
    Ok(json!({"id":id,"version":1}))
}
