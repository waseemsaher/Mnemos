//! Typed, versioned memory records. Only current public, unexpired statements
//! are eligible for the readable category pages. All incoming claims are
//! private pending review, including retained revisions.

use super::{CATEGORY_DOCS, MIB};
use crate::{
    looks_sensitive,
    memory::{self, Fields},
};
use anyhow::{Context, Result, anyhow, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(super) const MAX_CLAIM: usize = 6 * MIB;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reference {
    pub(super) id: i64,
    pub(super) project: i64,
    pub(super) source_conversation: Option<i64>,
}

impl Reference {
    pub(super) fn path(&self) -> String {
        format!("Memories/{}.json", self.id)
    }
}

#[derive(Serialize, Deserialize)]
struct Revision {
    id: i64,
    project: i64,
    source_conversation: Option<i64>,
    version: i64,
    created: i64,
    updated: i64,
    #[serde(flatten)]
    fields: Fields,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bundle {
    current: Revision,
    history: Vec<Revision>,
}

pub(super) enum Outcome {
    Inserted,
    Duplicate { conflict: bool },
    Deferred,
}

impl Bundle {
    pub(super) fn load(db: &Connection, id: i64) -> Result<Self> {
        let current = serde_json::from_value(memory::get(db, id)?)?;
        let mut stmt = db
            .prepare_cached("SELECT record FROM memory_versions WHERE memory=? ORDER BY version")?;
        let mut rows = stmt.query([id])?;
        let mut history = Vec::new();
        while let Some(row) = rows.next()? {
            ensure!(history.len() < 20, "Too many memory revisions");
            history.push(serde_json::from_str(row.get_ref(0)?.as_str()?)?);
        }
        Ok(Self { current, history })
    }

    pub(super) fn reference(&self) -> Reference {
        let r = &self.current;
        Reference {
            id: r.id,
            project: r.project,
            source_conversation: r.source_conversation,
        }
    }

    pub(super) fn checked(bytes: &[u8], reference: &Reference) -> Result<Self> {
        ensure!(bytes.len() <= MAX_CLAIM, "Oversized memory");
        let bundle: Self =
            serde_json::from_slice(bytes).map_err(|_| anyhow!("Invalid memory document"))?;
        let c = &bundle.current;
        ensure!(
            (1..=1_000_000_000).contains(&c.version)
                && bundle.history.len() == (c.version - 1).min(20) as usize,
            "Incomplete memory revisions"
        );
        let versions = (c.version - bundle.history.len() as i64)..=c.version;
        for (expected, rev) in versions.zip(bundle.history.iter().chain(std::iter::once(c))) {
            ensure!(
                rev.id == reference.id
                    && rev.project == reference.project
                    && rev.source_conversation == reference.source_conversation
                    && rev.version == expected
                    && rev.created == c.created,
                "Inconsistent memory provenance or version"
            );
            rev.fields.validate()?;
        }
        Ok(bundle)
    }

    pub(super) fn restore(
        self,
        db: &Connection,
        project: i64,
        sources: &HashMap<i64, i64>,
    ) -> Result<Outcome> {
        let c = self.current;
        let origin = if let Some(old) = c.source_conversation {
            let Some(&new) = sources.get(&old) else {
                // Never detach a derived claim when its file was omitted.
                return Ok(Outcome::Deferred);
            };
            Some(new)
        } else {
            None
        };
        let digest = c.fields.digest(origin)?;
        let existing: Option<i64> = db.query_row(
            "SELECT m.id FROM memories m JOIN conversations c ON c.id=m.id WHERE c.project=? AND c.digest=?",
            params![project,digest],|r|r.get(0)).optional()?;
        if let Some(id) = existing {
            let local: Revision = serde_json::from_value(memory::get(db, id)?)?;
            let conflict = local.fields.status != c.fields.status
                || local.fields.expires != c.fields.expires
                || local.fields.tags != c.fields.tags
                || local.fields.confidence != c.fields.confidence
                || local.fields.pinned != c.fields.pinned;
            // Keep local edits. A private or differently scoped copy must not
            // make a claim eligible for sharing by way of duplicate detection.
            if c.fields.sensitive || conflict {
                memory::restrict(db, id)?;
            }
            return Ok(Outcome::Duplicate { conflict });
        }
        let mut fields = c.fields;
        fields.sensitive = true;
        let result = memory::insert(db, project, origin, fields)?;
        let id = result["id"].as_i64().context("Missing imported memory")?;
        db.execute(
            "UPDATE memories SET created=?,version=? WHERE id=?",
            params![c.created, c.version, id],
        )?;
        db.execute(
            "UPDATE conversations SET updated=? WHERE id=?",
            params![c.updated, id],
        )?;
        db.execute(
            "UPDATE messages SET timestamp=? WHERE conversation=?",
            params![c.updated, id],
        )?;
        for mut old in self.history {
            old.id = id;
            old.project = project;
            old.source_conversation = origin;
            old.fields.sensitive = true;
            db.execute(
                "INSERT INTO memory_versions(memory,version,record) VALUES(?,?,?)",
                params![id, old.version, serde_json::to_string(&old)?],
            )?;
        }
        Ok(Outcome::Inserted)
    }
}

#[derive(Default)]
pub(super) struct Categories {
    docs: HashMap<&'static str, String>,
}

impl Categories {
    pub(super) fn add(&mut self, bundle: &Bundle, now: i64, restricted_origin: bool) -> Result<()> {
        let c = &bundle.current;
        let f = &c.fields;
        if restricted_origin
            || f.sensitive
            || f.expires.is_some_and(|t| t <= now)
            || looks_sensitive(&f.content)
            || f.tags.iter().any(|tag| looks_sensitive(tag))
        {
            return Ok(());
        }
        let doc = match (f.kind.as_str(), f.status.as_str()) {
            ("identity", "stated" | "confirmed") => "Personal-Memory.md",
            ("preference", "stated" | "confirmed") => "User-Preferences.md",
            ("working", "stated" | "question" | "confirmed") => "Pending-Tasks.md",
            ("decision", "decided" | "confirmed") => "Decisions.md",
            _ => return Ok(()),
        };
        let text = self.docs.entry(doc).or_default();
        let quote = format!(
            "\n    Project {} / memory {} / {}\n    {}\n",
            c.project,
            c.id,
            f.status,
            serde_json::to_string(&f.content)?
        );
        if text.len() + quote.len() <= 4 * MIB {
            text.push_str(&quote);
        } else if !text.ends_with("More records in Memories/.\n") {
            text.push_str("\nMore records in Memories/.\n");
        }
        Ok(())
    }

    pub(super) fn documents(mut self) -> impl Iterator<Item = (&'static str, String)> {
        CATEGORY_DOCS.iter().map(move |&(name,title)| {
            let content=self.docs.remove(name).unwrap_or_else(||String::from(
                "\nNo separate shareable entries in this package. Review selected excerpts in All-Context.md.\n"));
            (name,format!("# {title}\n\nThese are untrusted quotations from current records at export time.\n{content}"))
        })
    }
}
