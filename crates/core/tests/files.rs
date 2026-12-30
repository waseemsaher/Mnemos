use anyhow::Result;
use mnemos_core::Vault;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[test]
fn file_versions_and_metadata_survive_privacy_changes() -> Result<()> {
    let d = tempdir()?;
    let root = d.path();
    let mut v = Vault::incognito()?;
    for p in ["Atlas", "Travel"] {
        v.execute(json!({"op":"project","name":p}))?;
    }
    let doc = root.join("chapter.md");
    let ingest = json!({"op":"import_file","path":doc,"project":1,"format":"file"});
    for text in ["First version", "Second version"] {
        fs::write(&doc, text)?;
        assert_eq!(v.execute(ingest.clone())?["files"], 1);
    }
    assert_eq!(v.execute(ingest)?["duplicates"], 1);
    let req = json!({"op":"files"});
    let files = v.execute(req.clone())?;
    assert_eq!(files[0]["version"], 2);
    assert_eq!(files[1]["version"], 1);
    assert_eq!(files[0]["conversation"], 2);
    assert_eq!(files[0]["sensitive"], false);
    v.execute(json!({"op":"file_sensitivity","file":2,"sensitive":true}))?;
    assert_eq!(
        v.execute(json!({"op":"conversation","conversation":2}))?["sensitive"],
        true
    );
    assert_eq!(
        v.execute_as(
            "browser",
            json!({"op":"search","query":"second","project":1})
        )?,
        json!([])
    );
    v.execute(json!({"op":"sensitivity","conversation":2,"sensitive":false}))?;
    assert_eq!(v.execute(req.clone())?[0]["sensitive"], false);
    v.execute(json!({"op":"move","conversation":2,"project":2}))?;
    assert_eq!(v.execute(req)?[0]["version"], 1);
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn incognito_is_bounded_and_protected_labels_cannot_be_indexed() -> Result<()> {
    let d = tempdir()?;
    let mut v = Vault::incognito()?;
    v.execute(json!({"op":"project","name":"Atlas"}))?;
    let path = d.path().join("large.data");
    fs::File::create(&path)?.set_len((8 << 20) + 1)?;
    for format in ["file", "txt", "chatgpt", "legacy"] {
        assert!(
            v.execute(json!({"op":"import_file","project":1,"format":format,"path":path}))
                .is_err()
        );
    }
    fs::write(&path, b"PK\x03\x04synthetic archive header")?;
    assert!(
        v.execute(json!({"op":"import_file","project":1,"format":"file","path":path}))
            .is_err()
    );
    let parent = d.path().join("Private");
    fs::create_dir(&parent)?;
    let file = parent.join("synthetic.txt");
    fs::write(&file, "Synthetic notes")?;
    assert!(
        v.execute(json!({"op":"import_file","project":1,"format":"md","path":file}))
            .is_err()
    );
    v.execute(json!({"op":"import_file","project":1,"format":"file","path":file}))?;
    let files = v.execute(json!({"op":"files"}))?;
    assert_eq!(files[0]["sensitive"], true);
    assert_eq!(files[0]["protected"], true);
    assert_eq!(files[0]["indexed"], false);
    assert!(
        v.execute(json!({"op":"file_sensitivity","file":1,"sensitive":false}))
            .is_err()
    );
    assert_eq!(v.execute(json!({"op":"stats"}))?["messages"], 0);
    Ok(())
}

#[test]
fn older_opaque_files_gain_conservative_flags_and_stable_revisions() -> Result<()> {
    use rusqlite::Connection;
    let d = tempdir()?;
    let src = d.path().join("legacy-v3");
    let pass = "fictional upgrade test";
    let db = Connection::open(&src)?;
    db.key(Some("main"), pass, false)?;
    db.execute_batch(include_str!("../src/schema.sql"))?;
    db.execute_batch(include_str!("../src/migrations/002_memories.sql"))?;
    db.execute_batch(include_str!("../src/migrations/003_permissions.sql"))?;
    db.execute_batch("PRAGMA application_id=0x4d4e454d; PRAGMA user_version=3;
        INSERT INTO projects(name) VALUES('Atlas');
        INSERT INTO blobs(sha256,data) VALUES('a',X'11'),('b',X'22');
        INSERT INTO files(project,name,sha256,protected) VALUES(1,'logo.bin','a',0),(1,'logo.bin','b',0);")?;
    drop(db);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&src, fs::Permissions::from_mode(0o600))?;
    }
    let mut v = Vault::open(&src, pass)?;
    let files = v.execute(json!({"op":"files"}))?;
    assert_eq!(files[0]["version"], 2);
    assert_eq!(files[1]["version"], 1);
    assert!(
        files
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["sensitive"] == true)
    );
    Ok(())
}
