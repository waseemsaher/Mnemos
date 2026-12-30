//! A provider export may contain thousands of conversations. Serde parses the
//! outer array incrementally. A read budget also bounds a malformed first item
//! before serde_json can assemble an arbitrarily large raw JSON value.

use super::{
    Conversation, Format, MAX_CONVERSATION_BYTES, MAX_MESSAGES, MIB, Message, manual, providers,
};
use anyhow::{Result, anyhow, bail, ensure};
use serde::de::{Deserialize, Deserializer, Error, SeqAccess, Visitor};
use serde_json::value::RawValue;
use std::cell::Cell;
use std::fmt;
use std::io::{self, BufRead, Read};
use std::marker::PhantomData;

// Includes quoting, escaped characters and provider metadata.
const MAX_RAW: usize = MAX_CONVERSATION_BYTES + 32 * MIB;
const MAX_RECORDS: usize = 100_000;

/// Bound typed arrays independently from the encoded byte budget. Many compact
/// empty JSON objects can cost much more in memory after deserialization.
pub(super) fn limited<'de, D, T>(de: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Limited<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Limited<T> {
        type Value = Vec<T>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a bounded array")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while let Some(item) = seq.next_element()? {
                if items.len() == MAX_MESSAGES {
                    return Err(A::Error::custom("too many items"));
                }
                items.push(item);
            }
            Ok(items)
        }
    }
    de.deserialize_seq(Limited(PhantomData))
}

#[derive(serde::Deserialize)]
struct Record<'a> {
    #[serde(borrow)]
    messages: Option<&'a RawValue>,
    #[serde(borrow)]
    role: Option<&'a RawValue>,
    title: Option<String>,
    source: Option<String>,
    #[serde(default)]
    sensitive: bool,
}

#[derive(serde::Deserialize)]
struct Messages(#[serde(deserialize_with = "limited")] Vec<Message>);

pub(super) fn stream(
    format: Format,
    title: &str,
    mut input: impl BufRead,
    emit: &mut dyn FnMut(Conversation) -> Result<()>,
) -> Result<()> {
    let mut count = 0;
    let mut bare: Vec<Message> = Vec::new();
    let mut bare_bytes = 0;
    let mut sensitive = false;
    let mut consume = |raw: &RawValue| {
        count += 1;
        ensure!(count <= MAX_RECORDS, "Too many input records");
        ensure!(raw.get().starts_with('{'), "Expected a conversation object");
        if matches!(format, Format::ChatGpt | Format::Claude) {
            if let Some(c) = providers::conversation(format, title, raw)? {
                emit(c.checked()?)?;
            }
            return Ok(());
        }

        let rec: Record<'_> = decode(raw)?;
        if let Some(messages) = rec.messages {
            ensure!(
                bare.is_empty() && rec.role.is_none(),
                "Separate messages and conversations into different imports"
            );
            let messages: Messages = decode(messages)?;
            emit(
                Conversation {
                    title: rec.title.unwrap_or_else(|| title.into()),
                    source: rec.source.unwrap_or_else(manual),
                    sensitive: rec.sensitive,
                    messages: messages.0,
                }
                .checked()?,
            )
        } else {
            ensure!(
                count == bare.len() + 1 && rec.role.is_some(),
                "Expected a conversation or an array of messages"
            );
            let message: Message = decode(raw)?;
            bare_bytes += message.content.len();
            ensure!(
                bare_bytes <= MAX_CONVERSATION_BYTES,
                "Conversation exceeds 128 MiB"
            );
            sensitive |= rec.sensitive;
            bare.push(message);
            Ok(())
        }
    };

    if format == Format::JsonLines {
        let mut line = Vec::new();
        let mut number = 0u64;
        loop {
            line.clear();
            if input
                .by_ref()
                .take(MAX_RAW as u64 + 1)
                .read_until(b'\n', &mut line)?
                == 0
            {
                break;
            }
            number += 1;
            ensure!(line.len() <= MAX_RAW, "JSONL line {number} exceeds 160 MiB");
            if !line.iter().all(u8::is_ascii_whitespace) {
                let raw = serde_json::from_slice(&line)
                    .map_err(|_| anyhow!("Malformed JSON on line {number}"))?;
                consume(raw)?;
            }
        }
    } else {
        // Look at the outer delimiter only. Serde still validates every token.
        let first = loop {
            let bytes = input.fill_buf()?;
            ensure!(!bytes.is_empty(), "Empty JSON input");
            let count = bytes.iter().take_while(|b| b.is_ascii_whitespace()).count();
            if let Some(&b) = bytes.get(count) {
                input.consume(count);
                break b;
            }
            input.consume(count);
        };
        match first {
            b'[' => array(input, &mut consume)?,
            b'{' => {
                let mut bytes = Vec::new();
                input.take(MAX_RAW as u64 + 1).read_to_end(&mut bytes)?;
                ensure!(bytes.len() <= MAX_RAW, "JSON object exceeds 160 MiB");
                let raw = serde_json::from_slice(&bytes).map_err(|_| anyhow!("Malformed JSON"))?;
                consume(raw)?;
            }
            _ => bail!("Expected an array or a conversation object"),
        }
    }

    if !bare.is_empty() {
        emit(
            Conversation {
                title: title.into(),
                source: manual(),
                sensitive,
                messages: bare,
            }
            .checked()?,
        )?;
    }
    Ok(())
}

/// Avoid including untrusted field values in diagnostic messages.
pub(super) fn decode<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T> {
    serde_json::from_str(raw.get()).map_err(|_| anyhow!("Malformed conversation data"))
}

struct Quota<'a, R> {
    left: &'a Cell<usize>,
    inner: R,
}

impl<R: Read> Read for Quota<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let allowed = self.left.get().min(buf.len());
        if allowed == 0 && !buf.is_empty() {
            return Err(io::Error::other("Oversized JSON item"));
        }
        let n = self.inner.read(&mut buf[..allowed])?;
        self.left.set(self.left.get() - n);
        Ok(n)
    }
}

fn array(input: impl Read, consume: &mut dyn FnMut(&RawValue) -> Result<()>) -> Result<()> {
    struct Rows<'a> {
        left: &'a Cell<usize>,
        consume: &'a mut dyn FnMut(&RawValue) -> Result<()>,
        failure: &'a mut Option<anyhow::Error>,
    }
    impl<'de> Visitor<'de> for Rows<'_> {
        type Value = ();

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an array of conversations")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
            while let Some(raw) = seq.next_element::<Box<RawValue>>()? {
                if let Err(e) = (self.consume)(&raw) {
                    *self.failure = Some(e);
                    return Err(A::Error::custom("conversation import failed"));
                }
                self.left.set(MAX_RAW);
            }
            Ok(())
        }
    }

    let left = Cell::new(MAX_RAW);
    let mut json = serde_json::Deserializer::from_reader(Quota {
        left: &left,
        inner: input,
    });
    let mut failure = None;
    let rows = Rows {
        left: &left,
        consume,
        failure: &mut failure,
    };
    json.deserialize_seq(rows)
        .and_then(|_| json.end())
        .map_err(|_| {
            failure.unwrap_or_else(|| anyhow!("Malformed JSON array or entry over 160 MiB"))
        })
}
