//! ZIP entries are consumed as bounded streams or blobs, never extracted.
//! The outer directory is checked before decoding anything. A matching CSV
//! digest establishes internal consistency only. The package can still lie.

use super::{
    Conversation, Entry, Format, MAX_CONVERSATION_BYTES, MAX_MESSAGE_BYTES, MAX_TOTAL_BYTES, MIB,
    Message, is_protected, open_file, parse_reader, paths,
};
use anyhow::{Context, Result, anyhow, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};
use unicode_normalization::UnicodeNormalization;
use zip::{
    ZipArchive,
    read::{ArchiveOffset, Config},
};

const MAX_ENTRIES: usize = 10_000;
const MAX_CENTRAL_BYTES: u64 = 16 * MIB as u64;
const MAX_INVENTORY_BYTES: usize = 8 * MIB;
type Archive = ZipArchive<BufReader<File>>;
type Members = BTreeMap<String, usize>;

/// Require a conventional single-disk ZIP end record. Bound metadata before
/// handing the directory to a reader that allocates per-entry indexes.
fn preflight(input: &mut BufReader<File>) -> Result<usize> {
    let len = input.seek(SeekFrom::End(0))?;
    ensure!((22..=MAX_TOTAL_BYTES).contains(&len), "Invalid ZIP size");
    let tail_len = len.min(65_535 + 22 + 20) as usize;
    input.seek(SeekFrom::End(-(tail_len as i64)))?;
    let mut tail = vec![0; tail_len];
    input.read_exact(&mut tail)?;
    let pos = tail
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .context("Missing ZIP end record")?;
    let end = &tail[pos..];
    ensure!(end.len() >= 22, "Truncated ZIP end record");
    let u16_at = |i| u16::from_le_bytes([end[i], end[i + 1]]) as usize;
    let u32_at = |i| u32::from_le_bytes([end[i], end[i + 1], end[i + 2], end[i + 3]]) as u64;
    let entries = u16_at(10);
    let size = u32_at(12);
    let start = u32_at(16);
    ensure!(
        u16_at(4) == 0
            && u16_at(6) == 0
            && u16_at(8) == entries
            && (1..=MAX_ENTRIES).contains(&entries)
            && size <= MAX_CENTRAL_BYTES
            && size >= 46 * entries as u64
            && start + size + end.len() as u64 == len
            && u16_at(20) + 22 == end.len()
            && (pos < 20 || &tail[pos - 20..pos - 16] != b"PK\x06\x07"),
        "Unsupported, oversized or inconsistent ZIP directory"
    );
    Ok(entries)
}

fn inspect(mut input: BufReader<File>) -> Result<(Archive, Members)> {
    let count = preflight(&mut input)?;
    let config = Config {
        archive_offset: ArchiveOffset::Known(0),
    };
    let mut zip =
        ZipArchive::with_config(config, input).map_err(|_| anyhow!("Invalid ZIP directory"))?;
    ensure!(
        zip.len() == count && !zip.metadata().has_duplicate_names(),
        "Duplicate ZIP members"
    );
    zip.validate_header_consistency()
        .map_err(|_| anyhow!("Inconsistent or overlapping ZIP members"))?;

    let mut size = 0u64;
    let mut names = HashSet::new();
    let mut members = Members::new();
    for i in 0..zip.len() {
        let file = zip.by_index_data(i)?;
        ensure!(
            !file.encrypted(),
            "Unlock outer ZIP encryption before import"
        );
        ensure!(!file.is_symlink(), "ZIP links are not accepted");
        let kind = file.unix_mode().unwrap_or(0) & 0o170000;
        ensure!(
            matches!(kind, 0 | 0o100000 | 0o040000),
            "Unsupported ZIP member type"
        );
        let name = file
            .name()
            .map_err(|_| anyhow!("Invalid ZIP member name"))?;
        let path = if file.is_dir() {
            name.strip_suffix('/').unwrap_or(&name)
        } else {
            &name
        };
        check_path(path)?;
        // Inspect the complete directory before reading any member payload.
        // A credential store must never enter the inventory or the local vault.
        ensure!(
            !paths::credential_path(&path.to_ascii_lowercase()),
            "ZIP contains an excluded credential file or directory"
        );
        ensure!(names.insert(key(path)), "Ambiguous ZIP member names");
        size = size.checked_add(file.size()).context("ZIP size overflow")?;
        ensure!(size <= MAX_TOTAL_BYTES, "ZIP expands beyond 2 GiB");
        if file.is_dir() {
            ensure!(file.size() == 0, "Directory with contents");
        } else {
            members.insert(path.to_owned(), i);
        }
    }
    Ok((zip, members))
}

fn key(path: &str) -> String {
    path.nfc().collect::<String>().to_lowercase()
}

fn check_path(path: &str) -> Result<()> {
    ensure!(
        !path.is_empty()
            && path.len() <= 4096
            && !path.contains(['\\', ':'])
            && !path.chars().any(|c| c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
            && path
                .split('/')
                .all(|part| !part.is_empty() && !part.ends_with(['.', ' '])),
        "Unsafe archive path"
    );
    Ok(())
}

fn bytes(zip: &mut Archive, index: usize, limit: usize) -> Result<Vec<u8>> {
    let file = zip
        .by_index(index)
        .map_err(|_| anyhow!("Unreadable ZIP member"))?;
    let size = file.size();
    ensure!(size <= limit as u64, "ZIP member exceeds size limit");
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(size + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == size, "ZIP member size mismatch");
    Ok(bytes)
}

pub(super) fn provider(
    input: BufReader<File>,
    format: Format,
    emit: &mut dyn FnMut(Conversation) -> Result<()>,
) -> Result<()> {
    let (mut zip, members) = inspect(input)?;
    // Validate the complete set before emission. Lexical path order would
    // otherwise place conversations-10.json ahead of conversations-2.json.
    let mut root = None;
    let mut shards = BTreeMap::new();
    for (path, index) in &members {
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let Some(number) = conversation_number(name) else {
            continue;
        };
        if parent.contains('/') || is_protected(path) {
            continue;
        }
        ensure!(
            *root.get_or_insert(parent) == parent,
            "Ambiguous conversation export folders"
        );
        ensure!(
            shards.insert((number.len(), number), *index).is_none(),
            "Duplicate conversation shard number"
        );
    }
    ensure!(!shards.is_empty(), "No conversations JSON in ZIP");
    for index in shards.into_values() {
        let file = zip
            .by_index(index)
            .map_err(|_| anyhow!("Unreadable conversation export"))?;
        let size = file.size();
        let mut input = file.take(size + 1);
        parse_reader(format, "Imported", &mut input, emit)?;
        ensure!(input.limit() == 1, "Conversation shard size mismatch");
    }
    Ok(())
}

// An empty suffix sorts first. Compare canonical digits without integer overflow.
fn conversation_number(name: &str) -> Option<&str> {
    let suffix = name.strip_prefix("conversations")?.strip_suffix(".json")?;
    if suffix.is_empty() {
        return Some("");
    }
    let number = suffix.strip_prefix(['-', '_']).unwrap_or(suffix);
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = number.trim_start_matches('0');
    Some(if digits.is_empty() { "0" } else { digits })
}

struct Expected {
    digest: String,
    size: Option<u64>,
    protected: bool,
}

fn inventory(bytes: &[u8], prefix: &str, members: &Members) -> Result<HashMap<usize, Expected>> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut csv = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(bytes);
    let headers: Vec<_> = csv
        .headers()
        .map_err(|_| anyhow!("Invalid inventory header"))?
        .iter()
        .map(|name| {
            name.chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .collect();
    ensure!(headers.len() <= 128, "Inventory has too many columns");
    let mut seen = HashSet::new();
    ensure!(
        headers
            .iter()
            .filter(|s| !s.is_empty())
            .all(|h| seen.insert(h)),
        "Duplicate inventory header"
    );
    let column = |names: &[&str]| {
        names
            .iter()
            .find_map(|wanted| headers.iter().position(|h| h == wanted))
    };
    let path_i = column(&[
        "archivepath",
        "zippath",
        "backuppath",
        "storedpath",
        "backuprelativepath",
        "relativepath",
        "path",
        "file",
        "filename",
        "originalpath",
    ])
    .context("Inventory needs a relative path column")?;
    let sha_i = column(&["sha256", "sha256hash", "sha256checksum", "checksumsha256"])
        .context("Inventory needs a SHA-256 column")?;
    let size_i = column(&["sizebytes", "bytes", "filesizebytes", "size"]);
    let protection: Vec<_> = headers
        .iter()
        .enumerate()
        .filter_map(|(i, label)| {
            matches!(
                label.as_str(),
                "protected"
                    | "encrypted"
                    | "private"
                    | "sensitive"
                    | "isprotected"
                    | "isencrypted"
                    | "isprivate"
                    | "issensitive"
            )
            .then_some(i)
        })
        .collect();

    let indexes: HashMap<String, usize> = members
        .iter()
        .map(|(path, index)| (key(path), *index))
        .collect();
    let mut entries = HashMap::new();
    for (i, record) in csv.records().enumerate() {
        let line = i + 2;
        ensure!(line <= MAX_ENTRIES + 1, "Inventory exceeds entry limit");
        let record = record.map_err(|_| anyhow!("Invalid inventory row {line}"))?;
        let path = record[path_i].replace('\\', "/");
        let path = path.strip_prefix("./").unwrap_or(&path);
        let path = path.strip_prefix(prefix).unwrap_or(path);
        check_path(path)?;
        let index = if let Some(&index) = indexes.get(&key(path)) {
            index
        } else {
            let mut candidates = ["Originals", "Private"]
                .into_iter()
                .filter_map(|dir| indexes.get(&key(&format!("{dir}/{path}"))));
            let index = *candidates
                .next()
                .with_context(|| format!("Missing file for inventory row {line}"))?;
            ensure!(
                candidates.next().is_none(),
                "Ambiguous inventory row {line}"
            );
            index
        };
        let digest = record[sha_i].to_ascii_lowercase();
        ensure!(
            digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid SHA-256 on inventory row {line}"
        );
        let size = size_i
            .map(|i| &record[i])
            .filter(|s| !s.is_empty())
            .map(|s| {
                s.parse()
                    .map_err(|_| anyhow!("Invalid byte size on inventory row {line}"))
            })
            .transpose()?;
        let protected = protection.iter().any(|&i| {
            !matches!(
                record[i].to_ascii_lowercase().as_str(),
                "" | "0" | "false" | "no"
            )
        });
        ensure!(
            entries
                .insert(
                    index,
                    Expected {
                        digest,
                        size,
                        protected
                    }
                )
                .is_none(),
            "Duplicate inventory row {line}"
        );
    }
    ensure!(!entries.is_empty(), "Inventory is empty");
    Ok(entries)
}

/// Read a user-selected legacy migration ZIP. The callback must honor the
/// protected flag and discard all emitted entries on any subsequent error.
pub fn import_legacy(path: &Path, mut emit: impl FnMut(Entry) -> Result<()>) -> Result<()> {
    let (mut zip, members) = inspect(BufReader::new(paths::open_transcript(path)?))?;
    let mut roots = members
        .keys()
        .filter_map(|path| path.strip_suffix("Inventory.csv"))
        .filter(|p| p.is_empty() || (p.ends_with('/') && p.matches('/').count() == 1))
        .filter(|p| {
            members.contains_key(&format!("{p}START-HERE.md"))
                && members.contains_key(&format!("{p}All-Context.md"))
        });
    let prefix = roots
        .next()
        .context("Missing legacy package markers")?
        .to_owned();
    ensure!(roots.next().is_none(), "Multiple legacy packages");
    let members: Members = members
        .into_iter()
        .filter_map(|(path, index)| path.strip_prefix(&prefix).map(|p| (p.to_owned(), index)))
        .collect();
    let index = members["Inventory.csv"];
    let csv = bytes(&mut zip, index, MAX_INVENTORY_BYTES)?;
    let expected = inventory(&csv, &prefix, &members)?;

    // A second name cannot make an opaque attachment eligible for indexing.
    // Precompute the restricted digests before emitting any summaries.
    let mut restricted = HashSet::from([hex::encode(Sha256::digest(&csv))]);
    for (path, i) in &members {
        if let Some(info) = expected.get(i) {
            if info.protected || is_protected(path) {
                restricted.insert(info.digest.clone());
            }
        } else if is_protected(path) {
            let data = bytes(&mut zip, *i, MAX_CONVERSATION_BYTES)?;
            restricted.insert(hex::encode(Sha256::digest(&data)));
        }
    }

    for (path, i) in members {
        let expected = expected.get(&i);
        if matches!(key(&path).split('/').next(), Some("originals" | "private")) {
            ensure!(
                expected.is_some(),
                "Original or private file missing from inventory"
            );
        }
        let data = bytes(&mut zip, i, MAX_CONVERSATION_BYTES)?;
        let digest = hex::encode(Sha256::digest(&data));
        let protected = restricted.contains(&digest) || is_protected(&prefix);
        if let Some(info) = expected {
            ensure!(
                info.size.is_none_or(|n| n == data.len() as u64),
                "Inventory size mismatch"
            );
            ensure!(digest == info.digest, "Inventory SHA-256 mismatch");
        }
        if !protected
            && path.starts_with("Context/")
            && data.len() <= MAX_MESSAGE_BYTES
            && matches!(path.rsplit('.').next(), Some("md" | "txt"))
        {
            let title = path["Context/".len()..].to_owned();
            let content = String::from_utf8(data).map_err(|_| anyhow!("Invalid UTF-8 summary"))?;
            let c = Conversation {
                title,
                source: "legacy".into(),
                sensitive: false,
                messages: vec![Message {
                    role: "unknown".into(),
                    content,
                    timestamp: None,
                }],
            };
            emit(Entry::Conversation(c.checked()?))?;
        } else {
            emit(Entry::File {
                path,
                bytes: data,
                protected,
            })?;
        }
    }
    Ok(())
}

/// A single validated archive handle for Mnemos data-portability formats.
/// Member names are lookup keys and must never become filesystem destinations.
pub struct CheckedZip {
    zip: Archive,
    members: Members,
}

impl CheckedZip {
    /// Validate the central directory, member metadata and paths without extraction.
    pub fn open(path: &Path) -> Result<Self> {
        let (zip, members) = inspect(BufReader::new(open_file(path)?))?;
        Ok(Self { zip, members })
    }

    /// Non-directory names only, in a stable order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.members.keys().map(String::as_str)
    }

    /// Read a single member, checking length and ZIP CRC. The caller must also
    /// verify any application-specific inventory checksum.
    pub fn read(&mut self, path: &str, limit: usize) -> Result<Vec<u8>> {
        let index = self.members.get(path).context("Missing ZIP member")?;
        bytes(&mut self.zip, *index, limit.min(MAX_CONVERSATION_BYTES))
    }
}
