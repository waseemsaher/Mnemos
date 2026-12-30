use super::{
    Attachment, Kind, MANIFEST, MAX_MANIFEST, MAX_TOTAL, Manifest, Member, ROOT, Vault, claims,
    data,
};
use anyhow::{Context, Result, anyhow, ensure};
use mnemos_importers::{CheckedZip, Conversation, is_protected, parse, read_attachment};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub(super) struct Package {
    pub(super) manifest: Manifest,
    manifest_sha256: String,
    zip: CheckedZip,
    base: Option<CheckedZip>,
    index: HashMap<String, usize>,
}

fn payload(
    zip: &mut CheckedZip,
    base: &mut Option<CheckedZip>,
    member: &Member,
) -> Result<Vec<u8>> {
    let zip = if member.from_base {
        base.as_mut().context("A base archive is required")?
    } else {
        zip
    };
    let bytes = zip.read(&format!("{ROOT}{}", member.path), member.size as usize)?;
    ensure!(
        member.size == bytes.len() as u64 && data::checksum(&bytes) == member.sha256,
        "Portable checksum mismatch"
    );
    Ok(bytes)
}

fn transcript(bytes: &[u8]) -> Result<Conversation> {
    let mut conversations = parse("json", "", bytes)?;
    ensure!(conversations.len() == 1, "Expected one transcript");
    let mut c = conversations.pop().context("Empty transcript")?;
    if c.source.eq_ignore_ascii_case("memory") {
        // A plain transcript cannot carry or enforce a typed claim's provenance.
        c.sensitive = true;
    }
    Ok(c)
}

impl Package {
    pub(super) fn open(path: &Path) -> Result<Self> {
        Self::load(path, None)
    }

    pub(super) fn base(path: &Path) -> Result<Self> {
        let mut base = Self::open(path)?;
        ensure!(
            base.manifest.kind == Kind::Full,
            "Select a self-contained full base archive"
        );
        base.verify()?;
        Ok(base)
    }

    pub(super) fn reference(&self) -> String {
        self.manifest_sha256.clone()
    }

    pub(super) fn matches(&self, path: &str, hash: &str, size: u64) -> bool {
        self.index.get(path).is_some_and(|&i| {
            let m = &self.manifest.members[i];
            m.size == size && m.sha256 == hash
        })
    }

    pub(super) fn incremental(path: &Path, base: &Path) -> Result<Self> {
        Self::load(path, Some(Self::base(base)?))
    }

    fn load(path: &Path, base: Option<Self>) -> Result<Self> {
        let mut zip = CheckedZip::open(path)?;
        let bytes = zip.read(MANIFEST, MAX_MANIFEST)?;
        let manifest: Manifest =
            serde_json::from_slice(&bytes).map_err(|_| anyhow!("Invalid portable manifest"))?;
        let mut expected = manifest.check()?;
        ensure!(
            manifest.base_manifest_sha256 == base.as_ref().map(Self::reference),
            "Missing or mismatched incremental base"
        );
        if let Some(b) = &base {
            ensure!(
                manifest
                    .members
                    .iter()
                    .filter(|m| m.from_base)
                    .all(|m| b.matches(&m.path, &m.sha256, m.size)),
                "Incremental member missing from base"
            );
        }
        for name in zip.paths().filter(|p| *p != MANIFEST) {
            ensure!(
                name.strip_prefix(ROOT).is_some_and(|p| expected.remove(p)),
                "Unexpected portable member"
            );
        }
        ensure!(expected.is_empty(), "Missing portable member");
        let index = manifest
            .members
            .iter()
            .enumerate()
            .map(|(i, m)| (m.path.clone(), i))
            .collect();
        Ok(Self {
            manifest,
            manifest_sha256: data::checksum(&bytes),
            base: base.map(|b| b.zip),
            zip,
            index,
        })
    }

    pub(super) fn verify(&mut self) -> Result<()> {
        let claims: HashMap<_, _> = self
            .manifest
            .memories
            .iter()
            .map(|m| (m.path(), m))
            .collect();
        for member in &self.manifest.members {
            let bytes = payload(&mut self.zip, &mut self.base, member)?;
            if member.path.starts_with("Conversations/") {
                transcript(&bytes)?;
            } else if let Some(reference) = claims.get(&member.path) {
                claims::Bundle::checked(&bytes, reference)?;
            } else if member.path == "Inventory.csv" {
                ensure!(
                    bytes == self.manifest.inventory()?,
                    "File inventory mismatch"
                );
            } else if !member.path.starts_with("Originals/") {
                std::str::from_utf8(&bytes).context("Invalid UTF-8 document")?;
                if member.path.starts_with("Context/") {
                    ensure!(
                        bytes.len() <= 4 << 20 && !bytes.contains(&0),
                        "Invalid context document"
                    );
                }
            }
        }
        Ok(())
    }

    pub(super) fn merge(
        mut self,
        vault: &mut Vault,
        directories: Option<&[PathBuf]>,
    ) -> Result<Value> {
        ensure!(
            vault.password.is_some(),
            "Portable restoration disabled in incognito"
        );
        // Validate before looking at any selected source directories or holding a write lock.
        // Recheck each referenced payload on use in case the file changes afterwards.
        self.verify()?;
        let local = if let Some(dirs) = directories {
            ensure!(
                self.manifest.kind == Kind::Lightweight,
                "Reconstruction requires a lightweight package"
            );
            locate(&self.manifest.files, dirs)?
        } else {
            HashMap::new()
        };
        let mut fetch = |zip: &mut CheckedZip, name: &str| {
            let index = self.index.get(name).context("Missing portable record")?;
            payload(zip, &mut self.base, &self.manifest.members[*index])
        };
        let tx = vault
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut report = Report::default();
        let mut ids = HashMap::new();
        let mut sources = HashMap::new();
        let mut created = HashSet::new();
        let mut changed = HashSet::new();
        for p in &self.manifest.projects {
            let existing: Option<(i64, String)> = tx
                .query_row(
                    "SELECT id,aliases FROM projects WHERE name=?",
                    [&p.name],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let id = if let Some((id, aliases)) = existing {
                if self.manifest.kind != Kind::Context
                    && p.aliases != serde_json::from_str::<Vec<String>>(&aliases)?
                {
                    report.conflicts += 1;
                }
                id
            } else {
                let aliases = serde_json::to_string(&p.aliases)?;
                let id = tx.query_row(
                    "INSERT INTO projects(name,aliases,updated) VALUES(?,?,?) RETURNING id",
                    params![p.name, aliases, p.updated],
                    |r| r.get(0),
                )?;
                created.insert(id);
                report.projects += 1;
                id
            };
            ids.insert(p.id, id);
            if self.manifest.kind == Kind::Context {
                let bytes = fetch(&mut self.zip, &format!("Context/{}.md", p.id))?;
                if bytes.iter().any(|b| !b.is_ascii_whitespace()) {
                    let mut c = parse("txt", &p.name, &bytes)?
                        .pop()
                        .context("Missing project context")?;
                    c.source = "portable-context".into();
                    c.sensitive = true;
                    if report.insert(&tx, id, c, p.updated)?.1 {
                        changed.insert(id);
                    }
                }
            }
        }
        for c in &self.manifest.conversations {
            let id = ids[&c.project];
            let bytes = fetch(&mut self.zip, &format!("Conversations/{}.json", c.id))?;
            let (local_id, added) = report.insert(&tx, id, transcript(&bytes)?, c.updated)?;
            sources.insert(c.id, local_id);
            if added {
                changed.insert(id);
            }
        }
        for file in &self.manifest.files {
            let id = ids[&file.project];
            let bytes = if file.included {
                fetch(&mut self.zip, &format!("Originals/{}.bin", file.sha256))?
            } else if !file.protected
                && let Some(path) = local.get(&file.sha256)
            {
                let bytes = read_attachment(path)?;
                ensure!(
                    file.size == bytes.len() as u64 && file.sha256 == data::checksum(&bytes),
                    "Selected local attachment changed during reconstruction"
                );
                report.matched += 1;
                bytes
            } else {
                report.omitted += 1;
                continue;
            };
            let conflict = tx
                .prepare_cached("SELECT 1 FROM files WHERE project=? AND name=?")?
                .exists(params![id, file.name])?;
            // Portable packages cannot carry authority into another account.
            // A missing client exclusion must never broaden a file's audience.
            if data::save_file(&tx, id, file.name.clone(), bytes, false, true)? {
                report.files += 1;
                report.conflicts += usize::from(conflict);
                changed.insert(id);
            } else {
                report.duplicates += 1;
            }
            if let Some(source) = file.index_conversation {
                let mapped: Option<i64> = tx.query_row(
                    "SELECT conversation FROM files WHERE project=? AND name=? AND sha256=?",
                    params![id, file.name, file.sha256],
                    |r| r.get(0),
                )?;
                if let Some(local_id) = mapped {
                    sources.insert(source, local_id);
                }
            }
        }
        for reference in &self.manifest.memories {
            let id = ids[&reference.project];
            let bytes = fetch(&mut self.zip, &reference.path())?;
            let bundle = claims::Bundle::checked(&bytes, reference)?;
            match bundle.restore(&tx, id, &sources)? {
                claims::Outcome::Inserted => {
                    report.memories += 1;
                    changed.insert(id);
                }
                claims::Outcome::Deferred => report.deferred_memories += 1,
                claims::Outcome::Duplicate { conflict } => {
                    report.duplicates += 1;
                    report.conflicts += usize::from(conflict);
                }
            }
        }
        for p in &self.manifest.projects {
            let id = ids[&p.id];
            if created.contains(&id) {
                tx.execute(
                    "UPDATE projects SET updated=? WHERE id=?",
                    params![p.updated, id],
                )?;
            }
        }
        for id in changed.difference(&created) {
            data::touch(&tx, *id)?;
        }
        tx.commit()?;
        Ok(serde_json::to_value(report)?)
    }
}

#[derive(Default, Serialize)]
struct Report {
    projects: usize,
    imported: usize,
    memories: usize,
    deferred_memories: usize,
    files: usize,
    omitted: usize,
    matched: usize,
    duplicates: usize,
    conflicts: usize,
}

impl Report {
    fn insert(
        &mut self,
        db: &Connection,
        project: i64,
        record: Conversation,
        updated: i64,
    ) -> Result<(i64, bool)> {
        let conflict = db
            .prepare_cached("SELECT 1 FROM conversations WHERE project=? AND title=? AND source=?")?
            .exists(params![project, record.title, record.source])?;
        // Imported transcripts, like claims and originals, require fresh
        // approval in the destination vault even when marked public by the sender.
        let (id, added) = data::insert(db, project, record, true, false)?;
        if added {
            self.imported += 1;
            self.conflicts += usize::from(conflict);
            db.execute(
                "UPDATE conversations SET updated=? WHERE id=?",
                params![updated, id],
            )?;
        } else {
            self.duplicates += 1;
        }
        Ok((id, added))
    }
}

/// Scan the immediate contents of explicitly selected directories only. Never
/// join an imported name onto a real path. Match basename, length and digest.
fn locate(files: &[Attachment], directories: &[PathBuf]) -> Result<HashMap<String, PathBuf>> {
    let mut wanted: HashMap<(&str, u64), HashSet<&str>> = HashMap::new();
    for f in files.iter().filter(|f| !f.included && !f.protected) {
        if let Some(name) = f.name.rsplit(['/', '\\']).next() {
            wanted.entry((name, f.size)).or_default().insert(&f.sha256);
        }
    }
    let mut found = HashMap::new();
    let mut entries = 0usize;
    let mut read = 0u64;
    for selected in directories {
        ensure!(
            selected.symlink_metadata()?.is_dir(),
            "Select a directory without a symlink"
        );
        let root = selected.canonicalize()?;
        ensure!(
            root.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| !s.starts_with('.') && !is_protected(s)),
            "Protected directory excluded"
        );
        for entry in fs::read_dir(&root)? {
            entries += 1;
            ensure!(
                entries <= 100_000,
                "Selected directories contain too many files"
            );
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if name.starts_with('.')
                || is_protected(&name)
                || matches!(
                    name.as_str(),
                    "id_rsa" | "id_dsa" | "id_ed25519" | "id_ecdsa"
                )
            {
                continue;
            }
            let len = entry.metadata()?.len();
            let Some(hashes) = wanted.get(&(name.as_str(), len)) else {
                continue;
            };
            read += len;
            ensure!(read <= MAX_TOTAL, "Matching candidates exceed 2 GiB");
            let bytes = read_attachment(&entry.path())?;
            let hash = data::checksum(&bytes);
            if hashes.contains(hash.as_str()) {
                found.insert(hash, entry.path());
            }
        }
    }
    Ok(found)
}
