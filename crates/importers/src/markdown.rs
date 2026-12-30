//! Parse only the documented transcript heading convention, never arbitrary HTML.

use super::{MAX_MESSAGES, Message};
use anyhow::{Result, ensure};

pub(super) fn parse(text: &str) -> Result<Vec<Message>> {
    let mut out = Vec::new();
    let mut role = "unknown";
    let mut start = 0;
    let mut offset = 0;
    let mut fence: Option<(char, usize)> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end();
        let code = trimmed.trim_start();
        if let Some((ch, n)) = fence {
            if code.len() >= n && code.chars().all(|c| c == ch) {
                fence = None;
            }
        } else if code.starts_with("```") || code.starts_with("~~~") {
            let ch = code.chars().next().expect("nonempty fence");
            fence = Some((ch, code.chars().take_while(|c| *c == ch).count()));
        } else if let Some(next) = trimmed.strip_prefix("## ").and_then(heading) {
            append(&mut out, role, &text[start..offset])?;
            start = offset + line.len();
            role = next;
        }
        offset += line.len();
    }
    append(&mut out, role, &text[start..])?;
    Ok(out)
}

fn heading(value: &str) -> Option<&'static str> {
    ["user", "assistant", "tool", "system", "unknown"]
        .into_iter()
        .find(|role| value.eq_ignore_ascii_case(role))
}

fn append(out: &mut Vec<Message>, role: &str, body: &str) -> Result<()> {
    if !body.trim().is_empty() {
        ensure!(out.len() < MAX_MESSAGES, "Too many messages");
        out.push(Message {
            role: role.into(),
            content: body.into(),
            timestamp: None,
        });
    }
    Ok(())
}
