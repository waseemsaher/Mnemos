//! Owner-confirmed, expiring excerpts. No network, automatic confirmation or tracking IDs.
use crate::{
    Vault,
    data::{self, checksum},
    privacy,
    retrieval::Selection,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Options {
    project: i64,
    destination: String,
    query: Option<String>,
    conversation: Option<i64>,
    budget: Option<u32>,
    level: Option<u8>,
    #[serde(default)]
    exclude: Vec<i64>,
    #[serde(default)]
    retained: bool,
    valid_minutes: Option<u32>,
    #[serde(skip_serializing)]
    confirm_shared: Option<String>,
}

fn label(s: &str) -> Result<String> {
    ensure!(
        (1..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            && !crate::looks_sensitive(s),
        "Choose a local thread alias of up to 64 ASCII letters, digits, dots, underscores or hyphens"
    );
    Ok(checksum(s.as_bytes()))
}

#[derive(Default)]
pub(crate) struct Delivery {
    previous: HashMap<i64, (String, usize)>,
    current: Vec<(i64, String, usize)>,
    skipped: u32,
}

impl Delivery {
    // Fingerprint the query-specific excerpt, role and source. Only suppress it
    // if the user confirmed at least as much of the same quote as we would use now.
    pub fn covered(&mut self, hit: &Value, quote: &str) -> Result<bool> {
        let id = hit["id"].as_i64().context("Missing source ID")?;
        let hash = checksum(&serde_json::to_vec(hit)?);
        if self
            .previous
            .get(&id)
            .is_some_and(|(h, n)| h == &hash && *n >= quote.len())
        {
            self.skipped += 1;
            return Ok(true);
        }
        self.current.push((id, hash, quote.len()));
        Ok(false)
    }
    fn read(&mut self, db: &Connection, project: i64, destination: &str) -> Result<()> {
        let mut q=db.prepare("SELECT message,fingerprint,quoted_bytes FROM handoff_receipts
            WHERE project=? AND destination=? AND expires>unixepoch() ORDER BY expires DESC,message DESC LIMIT 512")?;
        let mut rows = q.query(params![project, destination])?;
        while let Some(row) = rows.next()? {
            self.previous
                .insert(row.get(0)?, (row.get(1)?, row.get::<_, u32>(2)? as usize));
        }
        Ok(())
    }
}

impl Vault {
    pub(crate) fn handoff(&self, opt: Options) -> Result<Value> {
        ensure!(self.password.is_some(), "Handoffs disabled in incognito");
        ensure!(opt.exclude.len() <= 100, "Too many excluded items");
        let destination = label(&opt.destination)?;
        let minutes = opt.valid_minutes.unwrap_or(60);
        ensure!(
            (1..=1440).contains(&minutes),
            "Choose a duration from 1 to 1440 minutes"
        );
        let db = self.db.unchecked_transaction()?;
        let mode = privacy::mode(&db)?;
        ensure!(
            mode != "local_only",
            "Handoffs disabled by local-only policy"
        );
        let mut delta = Delivery::default();
        if opt.retained {
            delta.read(&db, opt.project, &destination)?;
        }
        let mut view = self.build_context(
            Selection {
                project: Some(opt.project),
                conversation: opt.conversation,
                query: opt.query.as_deref(),
                ..Default::default()
            },
            opt.budget.unwrap_or(500),
            opt.level.unwrap_or(2),
            &opt.exclude,
            Some(&mut delta),
        )?;
        view["destination"] = json!(&opt.destination);
        view["omitted_as_retained"] = json!(delta.skipped);
        view["valid_minutes"] = json!(minutes);
        view["privacy"] = json!(mode);
        // This is a change detector, never a credential. Rebuild the entire
        // preview inside the write transaction. No edited or stale draft counts.
        let review = checksum(&serde_json::to_vec(&(&opt, &view, &delta.current))?);
        if let Some(approved) = opt.confirm_shared {
            ensure!(
                !delta.current.is_empty() && approved == review,
                "Preview changed or empty. Review again"
            );
            let expires: i64 = db.query_row("SELECT unixepoch()+?*60", [minutes], |r| r.get(0))?;
            db.execute(
                "DELETE FROM handoff_receipts WHERE expires<=unixepoch()",
                [],
            )?;
            for (id, hash, size) in &delta.current {
                db.execute("INSERT INTO handoff_receipts(project,destination,message,fingerprint,quoted_bytes,expires)
                  VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(project,destination,message) DO UPDATE SET
                  fingerprint=excluded.fingerprint,quoted_bytes=excluded.quoted_bytes,expires=excluded.expires",
                  params![opt.project,destination,id,hash,*size as i64,expires])?;
            }
            // Bound all retained metadata, including inactive destinations.
            db.execute("DELETE FROM handoff_receipts WHERE rowid IN
                (SELECT rowid FROM handoff_receipts ORDER BY expires DESC,rowid DESC LIMIT -1 OFFSET 4096)",[])?;
            let tokens = view["estimated_tokens"]
                .as_i64()
                .context("Missing estimate")?;
            db.execute("UPDATE metadata SET confirmed_handoffs=confirmed_handoffs+1, confirmed_tokens=confirmed_tokens+? WHERE id=1",[tokens])?;
            db.commit()?;
            Ok(
                json!({"confirmed":true,"estimated_tokens":tokens,"sources":delta.current.len(),"expires":expires}),
            )
        } else {
            if !delta.current.is_empty() {
                view["review"] = json!(review);
            }
            Ok(view)
        }
    }
    pub(crate) fn clear_handoffs(&self, project: i64, destination: &str) -> Result<Value> {
        let key = label(destination)?;
        data::project_exists(&self.db, project)?;
        let n = self.db.execute(
            "DELETE FROM handoff_receipts WHERE project=? AND destination=?",
            params![project, key],
        )?;
        Ok(json!({"cleared":n}))
    }
}
