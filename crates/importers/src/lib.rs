//! Explicit, local imports of untrusted data. No network access or archive extraction.
//!
//! Callers must stage emitted records in a transaction and roll back if any later
//! input fails validation, including final ZIP checksum or JSON syntax checks.

use serde::{Deserialize, Serialize};

const MIB: usize = 1 << 20;
const MAX_MESSAGE_BYTES: usize = 4 * MIB;
const MAX_MESSAGES: usize = 100_000;
const MAX_CONVERSATION_BYTES: usize = 128 * MIB;
const MAX_TOTAL_BYTES: u64 = 2 << 30;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub title: String,
    #[serde(default = "manual")]
    pub source: String,
    #[serde(default)]
    pub sensitive: bool,
    pub messages: Vec<Message>,
}

fn manual() -> String {
    "manual".into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub timestamp: Option<i64>,
}

/// An attachment path is an archive-relative label. Never write it to disk as-is.
pub enum Entry {
    Conversation(Conversation),
    File {
        path: String,
        bytes: Vec<u8>,
        protected: bool,
    },
}

mod archive;
mod json;
mod markdown;
mod providers;

pub use archive::{CheckedZip, import_legacy, is_protected};

use anyhow::{Result, bail, ensure};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Text,
    Markdown,
    Json,
    JsonLines,
    ChatGpt,
    Claude,
}

impl Format {
    fn new(name: &str) -> Result<Self> {
        match name {
            "txt" => Ok(Self::Text),
            "md" => Ok(Self::Markdown),
            "json" => Ok(Self::Json),
            "jsonl" => Ok(Self::JsonLines),
            "chatgpt" => Ok(Self::ChatGpt),
            "claude" => Ok(Self::Claude),
            _ => bail!("Unknown conversation format"),
        }
    }
}

impl Conversation {
    fn checked(self) -> Result<Self> {
        ensure!(
            !self.title.trim().is_empty() && self.title.len() <= 1024 && !self.title.contains('\0'),
            "Invalid conversation title"
        );
        ensure!(
            !self.source.trim().is_empty()
                && self.source.len() <= 128
                && !self.source.contains('\0'),
            "Invalid conversation source"
        );
        ensure!(
            (1..=MAX_MESSAGES).contains(&self.messages.len()),
            "Expected 1 to 100000 messages"
        );
        let mut bytes = 0;
        for message in &self.messages {
            ensure!(
                !message.content.trim().is_empty()
                    && message.content.len() <= MAX_MESSAGE_BYTES
                    && !message.content.contains('\0'),
                "Message must be nonempty UTF-8 text up to 4 MiB without NUL"
            );
            ensure!(
                matches!(
                    message.role.as_str(),
                    "user" | "assistant" | "system" | "tool" | "unknown"
                ),
                "Unrecognized message role"
            );
            bytes += message.content.len();
            ensure!(
                bytes <= MAX_CONVERSATION_BYTES,
                "Conversation exceeds 128 MiB"
            );
        }
        Ok(self)
    }
}

/// Parse a paste or other small in-memory input. Prefer [`import_export`] for files.
pub fn parse(format: &str, title: &str, bytes: &[u8]) -> Result<Vec<Conversation>> {
    ensure!(
        bytes.len() <= MAX_CONVERSATION_BYTES,
        "Paste exceeds 128 MiB. Import from a file instead"
    );
    let mut out = vec![];
    parse_reader(Format::new(format)?, title, Cursor::new(bytes), &mut |c| {
        out.push(c);
        Ok(())
    })?;
    ensure!(!out.is_empty(), "No readable conversations");
    Ok(out)
}

/// Import a selected transcript or provider export, streaming one conversation at a time.
/// ZIP support is restricted to recognized provider files or explicit legacy mode.
pub fn import_export(
    path: &Path,
    format: &str,
    mut emit: impl FnMut(Entry) -> Result<()>,
) -> Result<()> {
    if format == "legacy" {
        return import_legacy(path, emit);
    }
    let format = Format::new(format)?;
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported");
    let mut input = BufReader::new(open_file(path)?);
    let mut found = false;
    let mut conversation = |c| {
        found = true;
        emit(Entry::Conversation(c))
    };
    if input.fill_buf()?.starts_with(b"PK\x03\x04") {
        ensure!(
            matches!(format, Format::ChatGpt | Format::Claude),
            "Choose a provider or legacy format for ZIP import"
        );
        archive::provider(input, format, &mut conversation)?;
    } else {
        parse_reader(
            format,
            title,
            input.take(MAX_TOTAL_BYTES + 1),
            &mut conversation,
        )?;
    }
    ensure!(found, "No readable conversations");
    Ok(())
}

/// Open an explicit regular input up to 2 GiB. Apply a read limit as a file may grow.
pub fn open_file(path: &Path) -> Result<File> {
    ensure!(path.symlink_metadata()?.is_file(), "Select a regular file");
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_TOTAL_BYTES,
        "Select a regular file up to 2 GiB"
    );
    Ok(file)
}

fn parse_reader(
    format: Format,
    title: &str,
    input: impl Read,
    emit: &mut dyn FnMut(Conversation) -> Result<()>,
) -> Result<()> {
    let mut input = BufReader::new(input);
    if input.fill_buf()?.starts_with(b"\xef\xbb\xbf") {
        input.consume(3);
    }
    match format {
        Format::Text | Format::Markdown => {
            let mut text = String::new();
            let max = if format == Format::Text {
                MAX_MESSAGE_BYTES
            } else {
                MAX_CONVERSATION_BYTES
            };
            input.take(max as u64 + 1).read_to_string(&mut text)?;
            ensure!(text.len() <= max, "Text input exceeds size limit");
            let messages = if format == Format::Markdown {
                markdown::parse(&text)?
            } else {
                vec![Message {
                    role: "unknown".into(),
                    content: text,
                    timestamp: None,
                }]
            };
            emit(
                Conversation {
                    title: title.into(),
                    source: manual(),
                    sensitive: false,
                    messages,
                }
                .checked()?,
            )
        }
        _ => json::stream(format, title, input, emit),
    }
}

/// Read one explicit regular file without accepting a link or special device.
/// Reject truncation and growth to avoid importing a partial attachment.
pub fn read_attachment(path: &Path) -> Result<Vec<u8>> {
    let file = open_file(path)?;
    let len = file.metadata()?.len();
    ensure!(
        len <= MAX_CONVERSATION_BYTES as u64,
        "Attachment exceeds 128 MiB"
    );
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(len + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 == len,
        "Attachment changed while reading"
    );
    Ok(bytes)
}
