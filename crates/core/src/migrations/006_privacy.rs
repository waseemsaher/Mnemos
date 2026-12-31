//! Reclassify public rows once, inside the same transaction as the version bump.
//! Never load blobs or a complete transcript while inspecting a large old vault.
use crate::{data, memory};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};

pub(super) fn apply(db: &Connection) -> Result<()> {
    let mut next_file = db.prepare(
        "SELECT id,name,sha256 FROM files WHERE protected=0 AND id>? ORDER BY id LIMIT 1",
    )?;
    let mut last = 0;
    while let Some((id, name, hash)) = next_file
        .query_row([last], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .optional()?
    {
        last = id;
        if mnemos_importers::is_protected(&name) {
            protect_copies(db, &hash)?;
        } else if crate::looks_sensitive(&name) {
            db.execute(
                "UPDATE files SET sensitive=1 WHERE id=? AND conversation IS NULL",
                [id],
            )?;
        }
    }

    let mut next = db.prepare(
        "SELECT c.id,m.id IS NOT NULL FROM conversations c
         LEFT JOIN memories m ON m.id=c.id WHERE c.sensitive=0 AND c.id>?
         ORDER BY c.id LIMIT 1",
    )?;
    let mut last = 0;
    while let Some((id, claim)) = next
        .query_row([last], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))
        .optional()?
    {
        last = id;
        if data::contains_sensitive_text(db, id)? {
            if claim {
                memory::restrict(db, id)?;
            } else {
                data::sensitivity(db, id, true)?;
            }
        }
    }
    Ok(())
}

// Match all names for the same bytes, including copies in another project.
// The encrypted original survives. Remove derived text from both indexes.
// A source with dependent claims keeps a private, message-free reference so
// the claims retain provenance and forgetting the file still cascades.
fn protect_copies(db: &Connection, hash: &str) -> Result<()> {
    let mut next =
        db.prepare("SELECT id,conversation FROM files WHERE sha256=? AND protected=0 LIMIT 1")?;
    while let Some((file, conversation)) = next
        .query_row([hash], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?))
        })
        .optional()?
    {
        db.execute(
            "UPDATE files SET protected=1,sensitive=1 WHERE id=?",
            [file],
        )?;
        if let Some(source) = conversation {
            let dependents = memory::derived(db, source)?;
            data::unindex(db, source)?;
            if dependents.is_empty() {
                db.execute("UPDATE files SET conversation=NULL WHERE id=?", [file])?;
                db.execute("DELETE FROM conversations WHERE id=?", [source])?;
            } else {
                for id in dependents {
                    memory::restrict(db, id)?;
                }
                db.execute("DELETE FROM messages WHERE conversation=?", [source])?;
                db.execute("UPDATE conversations SET sensitive=1 WHERE id=?", [source])?;
            }
        }
    }
    Ok(())
}
