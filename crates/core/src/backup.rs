use crate::{
    Vault,
    data::checksum,
    storage::{APPLICATION, VERSION, output, persist, regular},
};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde_json::json;
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

fn verify(db: &Connection) -> Result<()> {
    ensure!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "Database integrity check failed"
    );
    ensure!(
        !db.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "Missing reference"
    );
    for (table, sensitive) in [("share_idx", 0), ("local_idx", 1)] {
        db.execute(
            &format!("INSERT INTO {table}({table}) VALUES('integrity-check')"),
            [],
        )?;
        ensure!(db.query_row(&format!("SELECT (SELECT count(*) FROM {table})=
            (SELECT count(*) FROM messages m JOIN conversations c ON c.id=m.conversation WHERE c.sensitive=?1)
            AND NOT EXISTS(SELECT 1 FROM messages m JOIN conversations c ON c.id=m.conversation
              WHERE c.sensitive=?1 AND m.id NOT IN (SELECT rowid FROM {table}))"),[sensitive],|r|r.get::<_,bool>(0))?,"Index membership mismatch");
    }
    ensure!(
        !db.prepare(
            "SELECT 1 FROM files f LEFT JOIN conversations c ON f.conversation=c.id
            WHERE (f.protected AND (f.sensitive=0 OR EXISTS(
                SELECT 1 FROM messages WHERE conversation=f.conversation)))
            OR f.sensitive<>c.sensitive OR f.project<>c.project"
        )?
        .exists([])?,
        "Inconsistent file classification"
    );
    let mut stmt = db.prepare("SELECT sha256,data FROM blobs")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        ensure!(
            checksum(r.get_ref(1)?.as_blob()?) == r.get_ref(0)?.as_str()?,
            "Attachment checksum mismatch"
        );
    }
    Ok(())
}

impl Vault {
    pub(crate) fn verify(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        verify(&tx)?;
        tx.rollback()?;
        Ok(())
    }

    pub(crate) fn backup(&mut self, path: &Path) -> Result<u64> {
        let key = self
            .password
            .as_ref()
            .context("Backups disabled in incognito")?;
        let tmp = output(path)?;
        // SQLCipher explicitly disallows the regular SQLite backup API.
        // Bind both path and key, then snapshot within a single transaction.
        self.db.execute(
            "ATTACH DATABASE ? AS snapshot KEY ?",
            [tmp.path().to_str().context("Invalid path")?, key.as_str()],
        )?;
        let copy = (|| -> Result<()> {
            let tx = self.db.transaction()?;
            tx.query_row("SELECT sqlcipher_export('snapshot')", [], |_| Ok(()))?;
            // A copy must never reactivate an integration grant after revocation.
            tx.execute("UPDATE snapshot.permissions SET access='deny',expires=NULL WHERE client LIKE 'mcp:%'",[])?;
            tx.execute("DELETE FROM snapshot.handoff_receipts", [])?;
            tx.execute("UPDATE snapshot.automation_grants SET enabled=0", [])?;
            tx.execute("DELETE FROM snapshot.automation_sources", [])?;
            tx.pragma_update(Some("snapshot"), "application_id", APPLICATION)?;
            tx.pragma_update(Some("snapshot"), "user_version", VERSION)?;
            tx.commit()?;
            Ok(())
        })();
        let detach = self.db.execute("DETACH DATABASE snapshot", []);
        copy?;
        detach?;
        Self::open(tmp.path(), key)?.verify()?;
        let size = persist(tmp, path)?;
        self.db
            .execute("UPDATE metadata SET last_backup=unixepoch()", [])?;
        Ok(size)
    }

    pub fn restore(from: &Path, to: &Path, passphrase: &str) -> Result<Self> {
        let len = regular(from)?;
        ensure!(len > 0 && len.is_multiple_of(4096), "Invalid backup length");
        let mut tmp = output(to)?;
        let mut input = File::open(from)?;
        ensure!(
            io::copy(&mut std::io::Read::take(&mut input, len), &mut tmp)? == len,
            "Backup changed while restoring"
        );
        let mut staged = Self::open(tmp.path(), passphrase)?;
        staged.verify()?;
        staged.db.execute(
            "UPDATE permissions SET access='deny',expires=NULL WHERE client LIKE 'mcp:%'",
            [],
        )?;
        staged.db.execute("DELETE FROM handoff_receipts", [])?;
        staged
            .db
            .execute("UPDATE automation_grants SET enabled=0", [])?;
        staged.db.execute("DELETE FROM automation_sources", [])?;
        drop(staged);
        persist(tmp, to)?;
        Self::open(to, passphrase)
    }

    pub(crate) fn extract(&self, file: i64, path: &Path) -> Result<u64> {
        ensure!(self.password.is_some(), "Export disabled in incognito");
        let mut tmp = output(path)?;
        let mut q = self.db.prepare(
            "SELECT b.sha256,b.data FROM files f JOIN blobs b ON b.sha256=f.sha256 WHERE f.id=?",
        )?;
        let mut rows = q.query([file])?;
        let r = rows.next()?.context("Unknown attachment")?;
        let bytes = r.get_ref(1)?.as_blob()?;
        ensure!(
            checksum(bytes) == r.get_ref(0)?.as_str()?,
            "Invalid checksum"
        );
        tmp.write_all(bytes)?;
        persist(tmp, path)
    }

    pub(crate) fn export(&mut self, project: Option<i64>, path: &Path) -> Result<u64> {
        ensure!(self.password.is_some(), "Export disabled in incognito");
        let tx = self.db.transaction()?;
        if let Some(id) = project {
            crate::data::project_exists(&tx, id)?;
        }
        let mut tmp = output(path)?;
        {
            let mut out = io::BufWriter::new(&mut tmp);
            out.write_all(b"[")?;
            let mut q=tx.prepare("SELECT id,title,source,(sensitive OR EXISTS(SELECT 1 FROM memories WHERE id=conversations.id)) FROM conversations WHERE (?1 IS NULL OR project=?1)
                AND NOT EXISTS(SELECT 1 FROM files WHERE conversation=conversations.id) ORDER BY id")?;
            let mut rows = q.query([project])?;
            let mut messages = tx.prepare(
                "SELECT role,content,timestamp FROM messages WHERE conversation=? ORDER BY id",
            )?;
            let mut first = true;
            while let Some(c) = rows.next()? {
                if !first {
                    out.write_all(b",")?;
                }
                first = false;
                out.write_all(br#"{"title":"#)?;
                serde_json::to_writer(&mut out, c.get_ref(1)?.as_str()?)?;
                out.write_all(br#","source":"#)?;
                serde_json::to_writer(&mut out, c.get_ref(2)?.as_str()?)?;
                out.write_all(br#","sensitive":"#)?;
                serde_json::to_writer(&mut out, &c.get::<_, bool>(3)?)?;
                out.write_all(br#","messages":["#)?;
                let mut transcript = messages.query([c.get::<_, i64>(0)?])?;
                let mut first_msg = true;
                while let Some(m) = transcript.next()? {
                    if !first_msg {
                        out.write_all(b",")?;
                    }
                    first_msg = false;
                    serde_json::to_writer(
                        &mut out,
                        &json!({"role":m.get_ref(0)?.as_str()?,"content":m.get_ref(1)?.as_str()?,"timestamp":m.get::<_,Option<i64>>(2)?}),
                    )?;
                }
                out.write_all(b"]}")?;
            }
            out.write_all(b"]\n")?;
            out.flush()?;
        }
        tx.commit()?;
        persist(tmp, path)
    }
}
