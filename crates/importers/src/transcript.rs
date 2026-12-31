//! Read a user-selected plain text copy with visible speaker and time separators.
//! The preamble can contain private export metadata. Keep only its UTC offset.

use super::{MAX_MESSAGE_BYTES, MAX_MESSAGES, Message};
use anyhow::{Context, Result, bail, ensure};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const RULE: &str = "──── ";

fn zone(preamble: &str) -> Result<&str> {
    ensure!(
        preamble.len() <= 16 * 1024,
        "Transcript preamble is too long"
    );
    let mut zones = preamble.split("(UTC").skip(1);
    let offset = zones
        .next()
        .and_then(|s| s.split_once(')'))
        .map(|p| p.0)
        .context("Expected a fixed offset such as (UTC+02:00) above the first speaker")?;
    ensure!(
        zones.next().is_none()
            && offset.len() == 6
            && offset.is_ascii()
            && offset.starts_with(['+', '-'])
            && offset.as_bytes()[3] == b':'
            && &offset[1..] <= "14:00"
            && offset != "-00:00",
        "Invalid or ambiguous transcript offset"
    );
    Ok(offset)
}

fn speaker(header: &str, offset: &str) -> Result<(&'static str, i64)> {
    let (stamp, name) = header
        .strip_suffix(" ────")
        .and_then(|s| s.split_once(" · "))
        .context("Invalid transcript separator")?;
    let stamp = stamp.trim_end_matches(' ');
    let role = match name.trim_start_matches(' ') {
        "You" | "User" => "user",
        "Assistant" | "Codex" | "Codex progress" => "assistant",
        "Session status" => "unknown",
        _ => bail!("Unknown transcript speaker"),
    };
    ensure!(
        stamp.len() == 19 && stamp.as_bytes()[10] == b' ',
        "Invalid transcript time"
    );
    let date = format!("{}T{}{offset}", &stamp[..10], &stamp[11..]);
    let time = OffsetDateTime::parse(&date, &Rfc3339).context("Invalid transcript time")?;
    Ok((role, time.unix_timestamp()))
}

pub(super) fn parse(text: &str) -> Result<Vec<Message>> {
    let mut messages = Vec::new();
    let mut offset = None;
    let mut previous = None;
    let mut cursor = 0;
    for line in text.split_inclusive('\n') {
        if let Some(header) = line.trim_end_matches(['\r', '\n']).strip_prefix(RULE) {
            if let Some((role, time, start)) = previous {
                append(&mut messages, role, time, &text[start..cursor])?;
            } else {
                offset = Some(zone(&text[..cursor])?);
            }
            let (role, time) = speaker(header, offset.context("Missing UTC offset")?)?;
            previous = Some((role, time, cursor + line.len()));
        }
        cursor += line.len();
    }
    let (role, time, start) = previous.context("Missing transcript separators")?;
    append(&mut messages, role, time, &text[start..])?;
    Ok(messages)
}

fn append(out: &mut Vec<Message>, role: &str, time: i64, body: &str) -> Result<()> {
    let body = body.trim_matches(['\r', '\n']);
    ensure!(out.len() < MAX_MESSAGES, "Too many messages");
    ensure!(
        !body.trim().is_empty() && body.len() <= MAX_MESSAGE_BYTES,
        "Invalid transcript message"
    );
    out.push(Message {
        role: role.into(),
        content: body.replace("\r\n", "\n"),
        timestamp: Some(time),
    });
    Ok(())
}
