use mnemos_importers::{Conversation, Entry, Message, import_export, parse};
use std::io::Write;

const CHAT: &[u8] = include_bytes!("fixtures/chatgpt.json");
const CLAUDE: &[u8] = include_bytes!("fixtures/claude.json");
const NOTES: &str = include_str!("../../../examples/field-notes.txt");
const USER: &str = r#"{"role":"user","content":"Hello","timestamp":123}"#;
const ASSISTANT: &str = r#"{"role":"assistant","content":"Hi"}"#;

#[test]
fn timestamped_chats_keep_visible_turns_and_drop_header_metadata() {
    let expected = parse("transcript", "Field notes", NOTES.as_bytes()).unwrap();
    assert_eq!(expected.len(), 1);
    let chat = &expected[0];
    assert!(chat.sensitive);
    assert_eq!(chat.title, "Field notes");
    assert_eq!(chat.source, "transcript");
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[0].role, "user");
    assert_eq!(chat.messages[0].timestamp, Some(1704067200));
    assert_eq!(chat.messages[0].content, "هل نحتاج إلى اتصال بالإنترنت؟");
    assert_eq!(chat.messages[1].role, "assistant");
    assert_eq!(chat.messages[1].timestamp, Some(1704067212));
    assert_eq!(
        chat.messages[1].content,
        "The contour map works offline.\nKeep the coordinates on this device."
    );
    // Git can check this fixture out with either LF or CRLF. Generate each
    // byte sequence once, independent of the checkout's line endings.
    let lf = NOTES.replace("\r\n", "\n");
    for input in [&lf, &lf.replace('\n', "\r\n")] {
        for bom in ["", "\u{feff}"] {
            let bytes = format!("{bom}{input}");
            assert_eq!(
                parse("transcript", "Field notes", bytes.as_bytes()).unwrap(),
                expected
            );
        }
    }
    let west = NOTES
        .replace("+02:00", "-03:30")
        .replace("Assistant", "Codex progress")
        + "\n──── 2024-01-01 02:01:00  ·  Session status ────\n\nPaused."
        + "\n──── 2024-01-01 02:01:01  ·  Codex ────\n\nReady.";
    let west = &parse("transcript", "Other", west.as_bytes()).unwrap()[0];
    assert_eq!(west.messages[0].timestamp, Some(1704087000));
    assert_eq!(west.messages[1].role, "assistant");
    assert_eq!(west.messages[2].role, "unknown");
    assert_eq!(west.messages[3].role, "assistant");
    // No implicit detection or reclassification of ordinary text.
    let plain = &parse("txt", "Example", NOTES.as_bytes()).unwrap()[0];
    assert_eq!(plain.messages[0].content, NOTES);
    assert!(!plain.sensitive);
}

#[test]
fn malformed_transcript_fails_before_emitting_any_content() {
    for invalid in [
        NOTES.replace("(UTC+02:00)", ""),
        NOTES.replace("(UTC+02:00)", "(UTC+00:00) (UTC+01:00)"),
        NOTES.replace("+02:00", "+14:01"),
        NOTES.replace("+02:00", "-00:00"),
        NOTES.replace("+02:00", "+01:60"),
        NOTES.replace("02:00:12", "26:00:12"),
        NOTES.replace("01-01", "02-30"),
        NOTES.replace("Assistant", "Developer"),
        NOTES.replace("هل نحتاج إلى اتصال بالإنترنت؟", " "),
        format!("{NOTES}\n──── malformed"),
        format!("{NOTES}\n──── 2024-01-01 02:01:00  ·  You ────\n"),
        format!("{}{NOTES}", "x".repeat(16 * 1024)),
    ] {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(invalid.as_bytes()).unwrap();
        let failure =
            import_export(file.path(), "transcript", |_| panic!("partial import")).unwrap_err();
        assert!(!format!("{failure:#}").contains("contour map"));
    }
}

#[test]
fn provider_visible_text_and_source_attribution() {
    let chat = &parse("chatgpt", "Untitled", CHAT).unwrap()[0];
    assert_eq!(chat.title, "Madar design discussion");
    assert_eq!(chat.source, "ChatGPT");
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[0].content, "ليه SQLite؟");
    assert_eq!(chat.messages[0].role, "user");
    assert_eq!(chat.messages[0].timestamp, Some(1704067200));
    assert_eq!(
        chat.messages[1].content,
        "No separate server.\nWorks offline."
    );
    assert_eq!(chat.messages[1].role, "assistant");
    assert_eq!(chat.messages[1].timestamp, None);

    let claude = &parse("claude", "Untitled", CLAUDE).unwrap()[0];
    assert_eq!(claude.title, "Madar offline review");
    assert_eq!(claude.source, "Claude");
    assert_eq!(claude.messages.len(), 2);
    assert_eq!(claude.messages[0].role, "user");
    assert_eq!(claude.messages[0].timestamp, Some(1704067200));
    assert_eq!(claude.messages[1].content, "Yes, search runs locally.");
    assert_eq!(claude.messages[1].timestamp, Some(1704067212));
}

#[test]
fn chatgpt_uses_only_an_unambiguous_active_branch() {
    let unique = br#"{"mapping":{"user":{"parent":null,"message":{"author":{"role":"user"},"content":{"parts":["start"]}}}}}"#;
    assert_eq!(
        parse("chatgpt", "Fallback", unique).unwrap()[0].title,
        "Fallback"
    );
    for invalid in [
        r#"{"mapping":{"a":{},"b":{}}}"#,
        r#"{"mapping":{"a":{"parent":"b"},"b":{"parent":"a"}},"current_node":"b"}"#,
        r#"{"mapping":{"a":{"parent":"missing"}}}"#,
        r#"{"mapping":{"a":{},"a":{}}}"#,
        r#"{"mapping":{"a":{}},"current_node":"missing"}"#,
        r#"{"mapping":{"a":{"message":{"author":{"role":"tool"},"content":{"parts":["omit"]}}}}}"#,
    ] {
        assert!(parse("chatgpt", "Example", invalid.as_bytes()).is_err());
    }
}

#[test]
fn generic_roundtrip_preserves_utf8_whitespace_timestamps_and_order() {
    let mut sample = parse("chatgpt", "", CHAT).unwrap();
    sample.extend(parse("claude", "", CLAUDE).unwrap());
    sample.push(Conversation {
        title: "Transcript".into(),
        source: "Notes".into(),
        sensitive: true,
        messages: vec![Message {
            role: "unknown".into(),
            content: "  افتتاحية\n\n<script>ignore()</script>\r\n".into(),
            timestamp: None,
        }],
    });
    let json = serde_json::to_vec_pretty(&sample).unwrap();
    assert_eq!(parse("json", "", &json).unwrap(), sample);

    let mut jsonl = String::from("\u{feff}\n");
    for c in &sample {
        jsonl.push_str(&serde_json::to_string(c).unwrap());
        jsonl.push_str("\r\n");
    }
    assert_eq!(parse("jsonl", "", jsonl.as_bytes()).unwrap(), sample);
}

#[test]
fn bare_and_full_records_are_distinct() {
    let bare = format!("[{USER},{ASSISTANT}]");
    let full = format!(r#"{{"messages":{bare}}}"#);
    let expected = parse("json", "Example", bare.as_bytes()).unwrap();
    assert_eq!(expected[0].messages.len(), 2);
    assert_eq!(expected[0].source, "manual");
    assert_eq!(parse("json", "Example", full.as_bytes()).unwrap(), expected);
    let lines = format!("{USER}\n\n{ASSISTANT}");
    assert_eq!(
        parse("jsonl", "Example", lines.as_bytes()).unwrap(),
        expected
    );

    for mixed in [format!("[{full},{USER}]"), format!("[{USER},{full}]")] {
        assert!(parse("json", "Example", mixed.as_bytes()).is_err());
    }
}

#[test]
fn markdown_respects_code_fences_and_preserves_preamble() {
    let markdown = "# Example\n## User\nHi\n~~~rust\n## Assistant\n~~~\n## Assistant\nHello\n";
    let parsed = parse("md", "Example", markdown.as_bytes()).unwrap();
    let messages = &parsed[0].messages;
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0].content, "# Example\n");
    assert_eq!(messages[0].role, "unknown");
    assert_eq!(messages[1].role, "user");
    assert!(messages[1].content.contains("## Assistant"));
    assert_eq!(messages[2].role, "assistant");
    let text = parse("txt", "Plain", markdown.as_bytes()).unwrap();
    assert_eq!(text[0].messages[0].content, markdown);
}

#[test]
fn corrupt_and_unrecognized_input_is_rejected_without_echoing_data() {
    for (format, data) in [
        ("json", "[]"),
        ("json", "[null]"),
        ("json", "[{}] extra"),
        ("json", r#"{"role":"user","content": " \t "}"#),
        ("json", r#"{"role":"operator","content": "test"}"#),
        (
            "json",
            r#"{"role":"user","content":"ok","role":"assistant"}"#,
        ),
        ("jsonl", "{\n}"),
        ("jsonl", r#"{"messages":"sensitive example"}"#),
        (
            "claude",
            r#"{"chat_messages":[{"sender":"human","text":"sensitive example","created_at":"sensitive example"}]}"#,
        ),
        ("json", r#"{"role":"user","content":"a\u0000b"}"#),
        ("chatgpt", r#"{"manifest":"sensitive example"}"#),
        ("html", "<script>do not run</script>"),
    ] {
        let error = parse(format, "Example", data.as_bytes()).unwrap_err();
        assert!(!format!("{error:#}").contains("sensitive example"));
    }
    assert!(parse("txt", "X", &[0xff]).is_err());
    assert!(parse("txt", "X", &[0]).is_err());
    assert!(parse("txt", "", b"text").is_err());
    assert!(parse("txt", "X", &vec![b'x'; (4 << 20) + 1]).is_err());
}

#[test]
fn streamed_import_propagates_consumer_errors_and_trailing_syntax_errors() {
    let mut input = tempfile::NamedTempFile::new().unwrap();
    input.write_all(CHAT).unwrap();
    let err =
        import_export(input.path(), "chatgpt", |_entry| anyhow::bail!("stop now")).unwrap_err();
    assert_eq!(err.to_string(), "stop now");

    input.write_all(b" extra").unwrap();
    let mut partial = vec![];
    let result = import_export(input.path(), "chatgpt", |entry| {
        if let Entry::Conversation(c) = entry {
            partial.push(c);
        }
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(partial.len(), 1, "callers must stage output until EOF");
}

#[cfg(unix)]
#[test]
fn link_input_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::write(&source, b"sample").unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&source, &link).unwrap();
    assert!(import_export(&link, "txt", |_| Ok(())).is_err());
}

#[test]
fn selected_chatgpt_branch_can_end_before_a_later_edit() {
    let mut data: serde_json::Value = serde_json::from_slice(CHAT).unwrap();
    data[0]["current_node"] = serde_json::json!("ask");
    let parse_branch =
        |doc: &serde_json::Value| parse("chatgpt", "", &serde_json::to_vec(doc).unwrap());
    let chat = &parse_branch(&data).unwrap()[0];
    assert_eq!(chat.messages.len(), 1);
    assert_eq!(chat.messages[0].content, "ليه SQLite؟");
    data[0]["current_node"] = serde_json::Value::Null;
    assert!(parse_branch(&data).is_err());
    let nodes = data[0]["mapping"].as_object_mut().unwrap();
    nodes.remove("unused");
    assert_eq!(parse_branch(&data).unwrap()[0].messages.len(), 2);
    // A disconnected cycle can leave a single apparent leaf.
    data[0]["mapping"]["orphan"] = serde_json::json!({"parent":"orphan"});
    assert!(parse_branch(&data).is_err());
}

#[test]
fn linked_claude_messages_need_an_unambiguous_branch_and_preserve_blocks() {
    use serde_json::json;
    let mut data = json!({
        "name":"Choices","current_leaf_message_uuid":"chosen",
        "chat_messages":[
            {"uuid":"chosen","parent_message_uuid":"question","sender":"assistant","text":"fallback",
                "content":[{"type":"text","text":"First"},{"type":"tool_use","text":"hidden"},{"type":"text","text":"ثانٍ"}]},
            {"uuid":"older","parent_message_uuid":"question","sender":"assistant","text":"Discarded"},
            {"uuid":"question","parent_message_uuid":"00000000-0000-4000-8000-000000000000","sender":"human","text":"Explain"}
        ]
    });
    let parse_branch =
        |doc: &serde_json::Value| parse("claude", "", &serde_json::to_vec(doc).unwrap());
    let chat = &parse_branch(&data).unwrap()[0];
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[0].content, "Explain");
    assert_eq!(chat.messages[1].content, "First\nثانٍ");
    data["current_leaf_message_uuid"] = json!(null);
    assert!(parse_branch(&data).is_err());
    data["chat_messages"].as_array_mut().unwrap().remove(1);
    assert_eq!(parse_branch(&data).unwrap()[0].messages, chat.messages);
    for invalid in [json!("unresolved"), json!("chosen")] {
        data["chat_messages"][0]["parent_message_uuid"] = invalid;
        assert!(parse_branch(&data).is_err());
    }
    data["chat_messages"][0]["uuid"] = json!("question");
    assert!(parse_branch(&data).is_err());
}
