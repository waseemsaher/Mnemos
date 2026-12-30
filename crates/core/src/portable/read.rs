use super::{
    Attachment, Kind, MANIFEST, MAX_MANIFEST, MAX_TOTAL, Manifest, Member, ROOT, Vault, data,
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
    conversations.pop().context("Empty transcript")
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
        for member in &self.manifest.members {
            let bytes = payload(&mut self.zip, &mut self.base, member)?;
            if member.path.starts_with("Conversations/") {
                transcript(&bytes)?;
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
                    if report.insert(&tx, id, c, p.updated)? {
                        changed.insert(id);
                    }
                }
            }
        }
        for c in &self.manifest.conversations {
            let id = ids[&c.project];
            let bytes = fetch(&mut self.zip, &format!("Conversations/{}.json", c.id))?;
            if report.insert(&tx, id, transcript(&bytes)?, c.updated)? {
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
            if data::save_file(&tx, id, file.name.clone(), bytes, false, file.sensitive)? {
                report.files += 1;
                report.conflicts += usize::from(conflict);
                changed.insert(id);
            } else {
                report.duplicates += 1;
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
    ) -> Result<bool> {
        let conflict = db
            .prepare_cached("SELECT 1 FROM conversations WHERE project=? AND title=? AND source=?")?
            .exists(params![project, record.title, record.source])?;
        let (id, added) = data::insert(db, project, record, false, false)?;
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
        Ok(added)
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
