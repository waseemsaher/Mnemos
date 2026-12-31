use mnemos_importers::{Entry, import_export, import_legacy, is_protected};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use tempfile::NamedTempFile;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

type Writer = ZipWriter<Cursor<Vec<u8>>>;

fn add(zip: &mut Writer, name: &str, data: &[u8]) {
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(name, opts).unwrap();
    zip.write_all(data).unwrap();
}

fn archive(fill: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    fill(&mut zip);
    zip.finish().unwrap().into_inner()
}

fn saved(bytes: &[u8]) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(bytes).unwrap();
    file
}

fn digest(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn root(zip: &mut Writer, prefix: &str, csv: &str) {
    add(zip, &format!("{prefix}START-HERE.md"), b"Example");
    add(zip, &format!("{prefix}All-Context.md"), b"Outline");
    add(zip, &format!("{prefix}Inventory.csv"), csv.as_bytes());
}

#[test]
fn large_inventory_counts_binary_attachments_opaque_files_and_topics() {
    let nested = archive(|z| add(z, "inside.txt", b"Not a separate file"));
    let prefix = "Training-notes/";
    let bytes = archive(|z| {
        z.add_directory(prefix, SimpleFileOptions::default())
            .unwrap();
        let mut csv = String::from("\u{feff}Backup Path,Size (Bytes),SHA-256,Encrypted\r\n");
        for n in 0..305 {
            let (name, data) = match n {
                0 => ("Private/stub-a.enc".into(), vec![255; 3]),
                1 => ("Private/stub-b.txt".into(), b"Opaque".to_vec()),
                2 => ("Originals/sample.zip".into(), nested.clone()),
                3 => ("Originals/مدار, خريطة.txt".into(), b"Local map".to_vec()),
                _ => (
                    format!("Originals/item-{n}.bin"),
                    n.to_string().into_bytes(),
                ),
            };
            add(z, &format!("{prefix}{name}"), &data);
            csv.push_str(&format!(
                "\"{}\",{},{} ,{}\r\n",
                name.replace('/', "\\"),
                data.len(),
                digest(&data).to_ascii_uppercase(),
                n == 0
            ));
        }
        for n in 0..58 {
            add(
                z,
                &format!("{prefix}Context/topic-{n}.md"),
                format!("Topic {n}").as_bytes(),
            );
        }
        root(z, prefix, &csv);
    });
    let file = saved(&bytes);
    let mut files = 0;
    let mut protected_files = 0;
    let mut topics = 0;
    import_legacy(file.path(), |entry| {
        match entry {
            Entry::Conversation(c) => {
                assert_eq!(c.source, "legacy");
                assert_eq!(c.messages[0].role, "unknown");
                assert!(c.messages[0].content.starts_with("Topic "));
                topics += 1;
            }
            Entry::File {
                path,
                bytes,
                protected,
            } => {
                assert!(!path.starts_with(prefix));
                if path.ends_with(".zip") {
                    assert_eq!(bytes, nested);
                }
                if protected {
                    assert!(path.starts_with("Private/") || path == "Inventory.csv");
                    protected_files += 1;
                }
                files += 1;
            }
        }
        Ok(())
    })
    .unwrap();
    assert_eq!((files, protected_files, topics), (308, 3, 58));
}

#[test]
fn duplicate_protected_data_remains_opaque_even_as_summary() {
    let bytes = archive(|z| {
        let data = b"Opaque text";
        let sha = digest(data);
        root(
            z,
            "",
            &format!("Path,SHA256,Private,Sensitive\ncopy.txt,{sha},false,true\n"),
        );
        add(z, "Originals/copy.txt", data);
        add(z, "Context/duplicate.md", data);
    });
    let file = saved(&bytes);
    let mut count = 0;
    import_export(file.path(), "legacy", |entry| {
        if let Entry::File {
            bytes, protected, ..
        } = entry
        {
            if bytes == b"Opaque text" {
                assert!(protected);
                count += 1;
            }
        } else {
            panic!("Opaque data must not become a conversation");
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(count, 2);
}

#[test]
fn protected_paths_include_windows_and_compound_extensions() {
    for name in [
        "PRIVATE/notes.txt",
        "Originals\\Private\\docs.md",
        "sample.KEY",
        "project.pem.txt",
        "example.jks",
        "table.enc",
        "bundle.age",
        "profile.p12",
    ] {
        assert!(is_protected(name));
    }
    for name in [
        "ordinary.md",
        "account.typed",
        "private-project.txt",
        "sample.zip",
    ] {
        assert!(!is_protected(name));
    }
}

#[test]
fn refuses_missing_corrupt_ambiguous_or_truncated_inventory() {
    let sha = digest(b"abc");
    for csv in [
        "Path,SHA256\n".into(),
        format!("Path,SHA256\nmissing.txt,{sha}\n"),
        format!("Path,SHA256\n../a.txt,{sha}\n"),
        format!("Path,SHA256\na.txt,{sha}\na.txt,{sha}\n"),
        format!("Path,Size,SHA256\na.txt,4,{sha}\n"),
        format!("Path,SHA256,SHA-256\na.txt,{sha},{sha}\n"),
        format!("Path,SHA256\na.txt,{}\n", digest(b"tampered")),
        format!("Path,SHA256\nSTART-HERE.md,{}\n", digest(b"Example")),
        "Path,SHA256\na.txt,x\n".into(),
        "Path,SHA256\na.txt\n".into(),
        "Name,Size\na.txt,3\n".into(),
    ] {
        let file = saved(&archive(|z| {
            root(z, "", &csv);
            add(z, "Originals/a.txt", b"abc");
        }));
        assert!(
            import_legacy(file.path(), |_| Ok(())).is_err(),
            "Accepted malformed inventory"
        );
    }
}

#[test]
fn rejects_unsafe_and_ambiguous_member_paths_before_emitting() {
    for name in [
        "../escape.txt",
        "/absolute.txt",
        "a/../b.txt",
        "Originals/..\\outside",
        "Originals//b",
        "Originals/./b",
        "C:/drive.txt",
        "INVENTORY.CSV",
        "Originals/a.txt ",
        "Originals/\u{202e}name",
        "document:alternate",
    ] {
        let file = saved(&archive(|z| {
            root(z, "", &format!("Path,SHA256\na.txt,{}\n", digest(b"abc")));
            add(z, "Originals/a.txt", b"abc");
            add(z, name, b"x");
        }));
        assert!(import_legacy(file.path(), |_| panic!("Unexpected callback")).is_err());
    }
}

#[test]
fn rejects_links_and_missing_directory_before_emitting() {
    let mut bytes = archive(|z| {
        root(z, "", &format!("Path,SHA256\na.txt,{}\n", digest(b"abc")));
        add(z, "Originals/a.txt", b"abc");
        z.add_symlink("shortcut", "Originals/a.txt", SimpleFileOptions::default())
            .unwrap();
    });
    let file = saved(&bytes);
    assert!(import_legacy(file.path(), |_| panic!("Unexpected callback")).is_err());

    bytes.truncate(bytes.len() - 12);
    let file = saved(&bytes);
    assert!(import_legacy(file.path(), |_| panic!("Unexpected callback")).is_err());
}

#[test]
fn provider_zip_reads_only_selected_conversation_json_shards() {
    let bytes = archive(|z| {
        add(z, "index.html", b"ignored");
        add(z, "account.json", b"ignored");
        add(z, "Private/conversations.json", b"ignored");
        add(z, "document/conversations-old.json", b"ignored");
        add(
            z,
            "conversations-000.json",
            include_bytes!("fixtures/chatgpt.json"),
        );
        add(
            z,
            "conversations-001.json",
            include_bytes!("fixtures/chatgpt.json"),
        );
    });
    let file = saved(&bytes);
    let mut count = 0;
    import_export(file.path(), "chatgpt", |entry| {
        let Entry::Conversation(chat) = entry else {
            panic!("Unexpected attachment")
        };
        assert_eq!(chat.source, "ChatGPT");
        count += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(count, 2);
    assert!(import_export(file.path(), "claude", |_| Ok(())).is_err());
    assert!(import_export(file.path(), "txt", |_| Ok(())).is_err());
    assert!(import_legacy(file.path(), |_| Ok(())).is_err());

    let file = saved(&archive(|z| {
        add(
            z,
            "export/conversations.json",
            include_bytes!("fixtures/claude.json"),
        );
    }));
    import_export(file.path(), "claude", |_| Ok(())).unwrap();
}

#[test]
fn corrupted_member_is_never_accepted_as_a_valid_export() {
    let mut bytes = archive(|z| {
        z.start_file(
            "conversations.json",
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .unwrap();
        z.write_all(include_bytes!("fixtures/claude.json")).unwrap();
    });
    let title = bytes.windows(5).position(|s| s == b"Madar").unwrap();
    bytes[title] = b'X'; // Syntactically valid JSON, stale ZIP checksum.
    let file = saved(&bytes);
    assert!(import_export(file.path(), "claude", |_| Ok(())).is_err());
}

#[test]
fn provider_shards_follow_numeric_order_and_validate_roots_before_emitting() {
    for (format, fixture, field) in [
        (
            "chatgpt",
            include_bytes!("fixtures/chatgpt.json").as_slice(),
            "title",
        ),
        (
            "claude",
            include_bytes!("fixtures/claude.json").as_slice(),
            "name",
        ),
    ] {
        let bytes = archive(|z| {
            for n in [10, 2, 0, 1] {
                let mut value: serde_json::Value = serde_json::from_slice(fixture).unwrap();
                value[0][field] = serde_json::json!(format!("Part {n}"));
                add(
                    z,
                    &format!("Export/conversations-{n}.json"),
                    &serde_json::to_vec(&value).unwrap(),
                );
            }
            add(z, "Private/conversations-3.json", b"ignored");
        });
        let file = saved(&bytes);
        let mut titles = vec![];
        import_export(file.path(), format, |entry| {
            let Entry::Conversation(c) = entry else {
                panic!("unexpected file")
            };
            titles.push(c.title);
            Ok(())
        })
        .unwrap();
        assert_eq!(titles, ["Part 0", "Part 1", "Part 2", "Part 10"]);
        for other in ["conversations_001.json", "other/conversations-2.json"] {
            let file = saved(&archive(|z| {
                add(z, "conversations-1.json", fixture);
                add(z, other, fixture);
            }));
            assert!(import_export(file.path(), format, |_| panic!("ambiguous chunk set")).is_err());
        }
    }
}

#[test]
fn legacy_archive_keeps_signing_names_opaque() {
    let bytes = archive(|z| {
        let sample = b"inert synthetic bytes";
        let hash = digest(sample);
        root(
            z,
            "",
            &format!(
                "Path,SHA256\nOriginals/protected.jks,{hash}\nOriginals/example.pem.txt,{hash}\n"
            ),
        );
        add(z, "Originals/protected.jks", sample);
        add(z, "Originals/example.pem.txt", sample);
        add(z, "Context/repeated.md", sample);
    });
    let file = saved(&bytes);
    let mut count = 0;
    import_legacy(file.path(), |entry| {
        if let Entry::File {
            path, protected, ..
        } = entry
        {
            if path.starts_with("Originals/") || path.starts_with("Context/") {
                assert!(protected);
                count += 1;
            }
        } else {
            panic!("opaque content must not become a transcript")
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(count, 3);
}

#[test]
fn reject_credential_members_before_emitting_any_data() {
    for path in [
        "Originals/id_ed25519",
        "Originals/.env.production",
        "Private/Cookies.txt",
        "Context/.ssh/notes.md",
    ] {
        let zip = saved(&archive(|z| {
            root(z, "", "Path,SHA256");
            add(z, "Context/earlier.md", b"Sample");
            add(z, path, b"inert");
        }));
        let error =
            import_legacy(zip.path(), |_| panic!("must reject entire archive")).unwrap_err();
        assert!(error.to_string().contains("credential"));
    }
}
