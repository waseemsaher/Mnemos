//! The provider-specific readers operate only on files supplied by the user.
//! They select visible user and assistant text and never fetch linked files.

use super::{
    Conversation, Format, MAX_MESSAGE_BYTES, MAX_MESSAGES, Message,
    json::{decode, limited},
};
use anyhow::{Context, Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor},
};
use serde_json::value::RawValue;
use std::collections::{HashMap, HashSet};
use std::fmt;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub(super) fn conversation(
    format: Format,
    fallback: &str,
    raw: &RawValue,
) -> Result<Option<Conversation>> {
    let (source, title, messages) = if format == Format::ChatGpt {
        let chat: Chat = decode(raw)?;
        let mut messages = Vec::new();
        for raw in active_branch(&chat.mapping, chat.current_node.as_deref())? {
            let item: ChatMessage = decode(raw)?;
            if let Some(message) = item.visible()? {
                messages.push(message);
            }
        }
        ("ChatGPT", chat.title, messages)
    } else {
        let chat: Claude = decode(raw)?;
        let mut messages = Vec::new();
        for raw in chat.selected_messages()? {
            let item: ClaudeMessage = decode(raw)?;
            if let Some(message) = item.visible()? {
                messages.push(message);
            }
        }
        ("Claude", chat.name, messages)
    };

    if messages.is_empty() {
        return Ok(None);
    }
    let title = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| fallback.into());
    Ok(Some(Conversation {
        title,
        source: source.into(),
        sensitive: false,
        messages,
    }))
}

#[derive(Deserialize)]
struct Chat<'a> {
    title: Option<String>,
    current_node: Option<String>,
    #[serde(borrow, deserialize_with = "mapping")]
    mapping: HashMap<String, Node<'a>>,
}

#[derive(Deserialize)]
struct Node<'a> {
    parent: Option<String>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
}

fn mapping<'de, D>(de: D) -> Result<HashMap<String, Node<'de>>, D::Error>
where
    D: Deserializer<'de>,
{
    struct Nodes;
    impl<'de> Visitor<'de> for Nodes {
        type Value = HashMap<String, Node<'de>>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a conversation mapping")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut nodes = HashMap::new();
            while let Some((id, node)) = map.next_entry::<String, Node>()? {
                if nodes.len() == MAX_MESSAGES
                    || id.is_empty()
                    || id.len() > 1024
                    || node.parent.as_ref().is_some_and(|p| p.len() > 1024)
                    || nodes.insert(id, node).is_some()
                {
                    return Err(A::Error::custom("invalid conversation mapping"));
                }
            }
            Ok(nodes)
        }
    }
    de.deserialize_map(Nodes)
}

/// Follow a selected message's ancestors only. Without a selection the
/// records must form one chain, including when hidden nodes carry no text.
fn active_branch<'a>(
    mapping: &HashMap<String, Node<'a>>,
    selected: Option<&str>,
) -> Result<Vec<&'a RawValue>> {
    if mapping.is_empty() && selected.is_none() {
        return Ok(Vec::new());
    }
    let current = if let Some(id) = selected {
        id
    } else {
        let parents: HashSet<&str> = mapping
            .values()
            .filter_map(|n| n.parent.as_deref())
            .collect();
        let mut leaves = mapping.keys().filter(|k| !parents.contains(k.as_str()));
        let leaf = leaves.next().context("Conversation has no valid leaf")?;
        ensure!(leaves.next().is_none(), "Ambiguous conversation branch");
        leaf
    };
    let mut cursor = Some(current);
    let mut seen = HashSet::new();
    let mut messages = vec![];
    while let Some(id) = cursor {
        ensure!(seen.insert(id), "Cyclic conversation");
        let node = mapping.get(id).context("Broken conversation reference")?;
        cursor = node.parent.as_deref();
        if let Some(raw) = node.message {
            messages.push(raw);
        }
    }
    ensure!(
        selected.is_some() || seen.len() == mapping.len(),
        "Disconnected conversation branch"
    );
    messages.reverse();
    Ok(messages)
}

#[derive(Deserialize)]
struct ChatMessage<'a> {
    author: Author,
    recipient: Option<String>,
    metadata: Option<Metadata>,
    create_time: Option<f64>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Author {
    role: String,
}

#[derive(Deserialize)]
struct Metadata {
    is_visually_hidden_from_conversation: Option<bool>,
}

#[derive(Deserialize)]
struct ChatText<'a> {
    content_type: Option<String>,
    #[serde(default, borrow, deserialize_with = "limited")]
    parts: Vec<&'a RawValue>,
}

impl ChatMessage<'_> {
    fn visible(self) -> Result<Option<Message>> {
        if !matches!(self.author.role.as_str(), "user" | "assistant")
            || self.recipient.as_deref().is_some_and(|r| r != "all")
            || self
                .metadata
                .and_then(|m| m.is_visually_hidden_from_conversation)
                == Some(true)
        {
            return Ok(None);
        }
        let Some(content) = self.content else {
            return Ok(None);
        };
        let body: ChatText = decode(content)?;
        if body
            .content_type
            .as_deref()
            .is_some_and(|t| !matches!(t, "text" | "multimodal_text"))
        {
            return Ok(None);
        }
        let mut text = String::new();
        for part in body.parts {
            if part.get().starts_with('"') {
                let value: String = decode(part)?;
                append(&mut text, &value)?;
            }
        }
        if text.trim().is_empty() {
            return Ok(None);
        }
        let timestamp = self.create_time.map(|s| s.floor() as i64);
        if let Some(seconds) = timestamp {
            ensure!(
                OffsetDateTime::from_unix_timestamp(seconds).is_ok(),
                "Invalid message timestamp"
            );
        }
        Ok(Some(Message {
            role: self.author.role,
            content: text,
            timestamp,
        }))
    }
}

#[derive(Deserialize)]
struct Claude<'a> {
    name: Option<String>,
    current_leaf_message_uuid: Option<String>,
    #[serde(borrow, deserialize_with = "limited")]
    chat_messages: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct ClaudeLink {
    uuid: Option<String>,
    parent_message_uuid: Option<String>,
}

impl<'a> Claude<'a> {
    fn selected_messages(&self) -> Result<Vec<&'a RawValue>> {
        // Older arrays have no links. Only use IDs when relationships are
        // supplied. A dangling link cannot silently turn into a flat import.
        let mut linked = self.current_leaf_message_uuid.is_some();
        let mut links = Vec::with_capacity(self.chat_messages.len());
        for raw in &self.chat_messages {
            let link: ClaudeLink = decode(raw)?;
            ensure!(
                link.uuid.as_ref().is_none_or(|s| s.len() <= 1024)
                    && link
                        .parent_message_uuid
                        .as_ref()
                        .is_none_or(|s| s.len() <= 1024),
                "Oversized Claude message ID"
            );
            linked |= link.parent_message_uuid.is_some();
            links.push(link);
        }
        if !linked {
            return Ok(self.chat_messages.clone());
        }
        let mut mapping = HashMap::with_capacity(links.len());
        for (link, raw) in links.into_iter().zip(&self.chat_messages) {
            let id = link.uuid.context("Missing Claude message ID")?;
            let parent = link.parent_message_uuid.filter(|s| {
                !matches!(
                    s.as_str(),
                    "00000000-0000-0000-0000-000000000000" | "00000000-0000-4000-8000-000000000000"
                )
            });
            ensure!(
                !id.is_empty()
                    && mapping
                        .insert(
                            id,
                            Node {
                                parent,
                                message: Some(raw)
                            }
                        )
                        .is_none(),
                "Invalid Claude message links"
            );
        }
        ensure!(
            mapping.len() <= 1 || mapping.values().any(|n| n.parent.is_some()),
            "Missing Claude conversation links"
        );
        active_branch(&mapping, self.current_leaf_message_uuid.as_deref())
    }
}

#[derive(Deserialize)]
struct ClaudeMessage<'a> {
    sender: String,
    text: Option<String>,
    created_at: Option<String>,
    #[serde(default, borrow, deserialize_with = "limited")]
    content: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

impl ClaudeMessage<'_> {
    fn visible(self) -> Result<Option<Message>> {
        let role = match self.sender.as_str() {
            "human" | "user" => "user",
            "assistant" => "assistant",
            _ => return Ok(None),
        };
        let mut content = String::new();
        if self.content.is_empty() {
            content = self.text.unwrap_or_default();
        } else {
            for raw in self.content {
                let block: Block = decode(raw)?;
                if block.kind == "text" {
                    append(&mut content, &block.text.context("Missing Claude text")?)?;
                }
            }
        }
        if content.trim().is_empty() {
            return Ok(None);
        }
        let timestamp = self
            .created_at
            .map(|s| {
                OffsetDateTime::parse(&s, &Rfc3339)
                    .map(|t| t.unix_timestamp())
                    .map_err(|_| anyhow::anyhow!("Invalid Claude timestamp"))
            })
            .transpose()?;
        Ok(Some(Message {
            role: role.into(),
            content,
            timestamp,
        }))
    }
}

fn append(text: &mut String, value: &str) -> Result<()> {
    if !text.is_empty() {
        text.push('\n');
    }
    ensure!(
        text.len() + value.len() <= MAX_MESSAGE_BYTES,
        "Message exceeds 4 MiB"
    );
    text.push_str(value);
    Ok(())
}
