use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use super::Vault;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, limits::Limit};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

#[path = "migrations/006_privacy.rs"]
mod privacy_upgrade;

pub(crate) const VERSION: i64 = 7;
pub(crate) const APPLICATION: i64 = 0x4d4e454d;

pub fn default_path() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .context("No local data directory")?
        .join("Mnemos")
        .join("memory.vault"))
}

pub(crate) fn regular(path: &Path) -> Result<u64> {
    let info = path.symlink_metadata()?;
    ensure!(
        info.is_file(),
        "Expected a regular file, not a link or device"
    );
    Ok(info.len())
}

pub(crate) fn output(path: &Path) -> Result<NamedTempFile> {
    ensure!(!path.try_exists()?, "Choose a new destination");
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut dirs = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dirs.mode(0o700);
    }
    dirs.recursive(true).create(parent)?;
    ensure!(
        parent.symlink_metadata()?.is_dir(),
        "Destination must be a directory"
    );
    #[cfg(unix)]
    let parent = parent.canonicalize()?;
    Ok(NamedTempFile::new_in(parent)?)
}

pub(crate) fn persist(tmp: NamedTempFile, path: &Path) -> Result<u64> {
    tmp.as_file().sync_all()?;
    let file = tmp.persist_noclobber(path).map_err(|e| e.error)?;
    #[cfg(unix)]
    fs::File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()?;
    Ok(file.metadata()?.len())
}

fn setup(db: &Connection) -> Result<()> {
    db.busy_timeout(Duration::from_secs(5))?;
    db.set_limit(Limit::SQLITE_LIMIT_LENGTH, 132 * 1024 * 1024)?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF;
        PRAGMA temp_store=MEMORY; PRAGMA secure_delete=ON;
        PRAGMA foreign_keys=ON; PRAGMA cache_size=-8192;
        PRAGMA synchronous=FULL;",
    )?;
    Ok(())
}

fn migrate(db: &mut Connection, new: bool) -> Result<()> {
    let (app, version): (i64, i64) = db.query_row(
        "SELECT application_id,user_version FROM pragma_application_id,pragma_user_version",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if new {
        ensure!(version == 0 && app == 0, "Unexpected existing database");
    } else {
        ensure!(
            app == APPLICATION && (1..=VERSION).contains(&version),
            "Unsupported vault or schema version"
        );
        db.query_row("SELECT id FROM metadata WHERE id=1", [], |_| Ok(()))?;
        ensure!(
            !db.prepare("SELECT 1 FROM sqlite_schema WHERE type IN ('trigger','view')")?
                .exists([])?,
            "Unrecognized vault schema"
        );
    }
    if version < VERSION {
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // Another process can migrate while this connection waits for the lock.
        let (current_app, current): (i64, i64) = tx.query_row(
            "SELECT application_id,user_version FROM pragma_application_id,pragma_user_version",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        ensure!(
            if new {
                current_app == 0 && current == 0
            } else {
                current_app == APPLICATION && (version..=VERSION).contains(&current)
            },
            "Vault changed during migration. Check the application version"
        );
        if current == 0 && new {
            tx.execute_batch(include_str!("schema.sql"))?;
            tx.pragma_update(None, "application_id", APPLICATION)?;
        }
        if current < 2 {
            tx.execute_batch(include_str!("migrations/002_memories.sql"))?;
        }
        if current < 3 {
            tx.execute_batch(include_str!("migrations/003_permissions.sql"))?;
        }
        if current < 4 {
            tx.execute_batch(include_str!("migrations/004_files.sql"))?;
        }
        if current < 5 {
            tx.execute_batch(include_str!("migrations/005_handoffs.sql"))?;
        }
        if current < 6 && !new {
            privacy_upgrade::apply(&tx)?;
        }
        if current < 7 {
            tx.execute_batch(include_str!("migrations/007_automation.sql"))?;
        }
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
    }
    // Connection-local cursors over existing FTS5 lexicons. They neither copy
    // vocabulary into the vault nor change the on-disk schema.
    db.execute_batch(
        "CREATE VIRTUAL TABLE temp.shared_terms USING fts5vocab(main,share_idx,'instance');
         CREATE VIRTUAL TABLE temp.private_terms USING fts5vocab(main,local_idx,'instance');",
    )?;
    Ok(())
}

impl Vault {
    pub fn create(path: &Path, passphrase: &str) -> Result<Self> {
        let tmp = output(path)?;
        drop(Self::connect(tmp.path(), passphrase, true)?);
        persist(tmp, path)?;
        Self::open(path, passphrase)
    }
    pub fn open(path: &Path, passphrase: &str) -> Result<Self> {
        Self::connect(path, passphrase, false)
    }
    fn connect(path: &Path, passphrase: &str, new: bool) -> Result<Self> {
        ensure!(
            (12..=1024).contains(&passphrase.len())
                && !passphrase.contains('\0')
                && !passphrase.starts_with("x'")
                && !passphrase.starts_with("X'"),
            "Use a passphrase of 12–1024 bytes without a raw key prefix"
        );
        let len = regular(path)?;
        ensure!(new || len > 0, "Empty vault");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                path.metadata()?.permissions().mode() & 0o077 == 0,
                "Vault must be private (chmod 600)"
            );
        }
        // NOFOLLOW applies to the whole SQLite path. Resolve only the parent
        // (e.g. macOS /var -> /private/var), retaining the file's own link check.
        #[cfg(unix)]
        let path = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?
            .join(path.file_name().context("Expected a vault filename")?);
        let mut db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.key(Some("main"), passphrase.as_bytes(), false)?;
        db.execute_batch("PRAGMA cipher_log_level=NONE;")?;
        let version: String = db.query_row("PRAGMA cipher_version", [], |r| r.get(0))?;
        ensure!(!version.is_empty(), "SQLCipher required");
        db.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
            .map_err(|_| {
                anyhow::anyhow!("Could not unlock vault. Check passphrase and file integrity")
            })?;
        setup(&db)?;
        if !new {
            let pages: u32 = db.query_row("PRAGMA page_count", [], |r| r.get(0))?;
            // Verify size before an older snapshot is upgraded and legitimately grows.
            ensure!(
                u64::from(pages) * 4096
                    == regular(db.path().map(Path::new).context("Missing database path")?)?,
                "Inconsistent database size"
            );
        }
        migrate(&mut db, new)?;
        Ok(Self {
            db,
            password: Some(Zeroizing::new(passphrase.to_owned())),
        })
    }
    pub fn incognito() -> Result<Self> {
        let mut db = Connection::open_in_memory()?;
        setup(&db)?;
        // Bound in-memory page storage independently of importer limits.
        let size: i64 = db.query_row("PRAGMA page_size", [], |r| r.get(0))?;
        db.pragma_update(None, "max_page_count", (64_i64 << 20) / size)?;
        migrate(&mut db, true)?;
        Ok(Self { db, password: None })
    }
}
