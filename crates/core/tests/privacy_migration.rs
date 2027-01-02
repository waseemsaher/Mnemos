//! Synthetic schema 5 data that was shareable under the earlier classifier.
use anyhow::Result;
use mnemos_core::Vault;
use mnemos_importers::CheckedZip;
use rusqlite::Connection;
use serde_json::json;
use std::{fs, path::Path};
use tempfile::tempdir;

const PASS: &str = "synthetic upgrade phrase";

fn inspect(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.key(Some("main"), PASS, false)?;
    Ok(db)
}

fn legacy(path: &Path, directory: &Path) -> Result<()> {
    let mut v = Vault::create(path, PASS)?;
    for name in ["Atlas", "Delta"] {
        v.execute(json!({"op":"project","name":name}))?;
    }
    for (project, name) in [(1, "old.txt"), (2, "second.txt")] {
        let file = directory.join(name);
        fs::write(&file, b"FictionalViolet")?;
        v.execute(json!({"op":"import_file","project":project,"format":"file","path":file}))?;
    }
    v.execute(json!({"op":"remember","project":1,"source_conversation":1,"kind":"file",
        "content":"ReferencedNotebook","pinned":false,"confidence":85,"sensitive":false,"status":"stated"}))?;
    v.execute(json!({"op":"import","project":1,"title":"Earlier","data":"SampleOrange"}))?;
    v.execute(json!({"op":"remember","project":1,"kind":"decision",
        "content":"MapLedger","pinned":false,"confidence":85,"sensitive":false,"status":"decided"}))?;
    v.execute(json!({"op":"import","project":1,"title":"Keep","data":"MorningView"}))?;
    drop(v);
    // The schema 6 migration changes classification and derived data, not the
    // physical layout. Set older flags and labels on our disposable fixture.
    let db = inspect(path)?;
    db.execute_batch(
        r#"DROP TABLE automation_suppressed; DROP TABLE automation_tombstones;
           DROP TABLE automation_claims; DROP TABLE automation_audit;
           DROP TABLE automation_revisions; DROP TABLE automation_messages;
           DROP TABLE automation_conversations; DROP TABLE automation_sources;
           DROP TABLE automation_grants; ALTER TABLE metadata DROP COLUMN automation_epoch;
           PRAGMA user_version=5;
           UPDATE files SET name='cookies.txt' WHERE id=1;
           UPDATE conversations SET title='cookies.txt' WHERE id=1;
           UPDATE messages SET content='{"password":"SampleOrange"}' WHERE conversation=4;
           UPDATE memories SET tags='["APP_PASSWORD=fixture"]' WHERE id=5;
           INSERT INTO handoff_receipts(project,destination,message,fingerprint,quoted_bytes,expires)
             VALUES(1,'desk',1,'fixture',5,unixepoch()+600),
                   (1,'desk',4,'fixture',5,unixepoch()+600);"#,
    )?;
    Ok(())
}

#[test]
fn private_upgrade_keeps_originals_and_provenance_but_removes_shareable_copies() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    let path = root.join("vault");
    legacy(&path, root)?;
    let mut v = Vault::open(&path, PASS)?;
    v.execute(json!({"op":"verify"}))?;
    let files = v.execute(json!({"op":"files"}))?;
    assert_eq!(files.as_array().unwrap().len(), 2);
    for f in files.as_array().unwrap() {
        assert_eq!(f["protected"], true);
        assert_eq!(f["sensitive"], true);
        assert_eq!(f["indexed"], false);
        assert!(f["conversation"].is_null());
        assert!(
            v.execute(json!({"op":"file_sensitivity","file":f["id"],"sensitive":false}))
                .is_err()
        );
    }
    for id in [1, 4] {
        assert!(
            v.execute(json!({"op":"sensitivity","conversation":id,"sensitive":false}))
                .is_err()
        );
    }
    for id in [3, 5] {
        let memory = v.execute(json!({"op":"memory","id":id}))?;
        assert_eq!(memory["version"], 2);
        assert_eq!(memory["sensitive"], true);
    }
    let content = v.execute(json!({"op":"memory","id":3}))?;
    assert_eq!(content["source_conversation"], 1);
    for (project, query) in [
        (1, "FictionalViolet"),
        (2, "FictionalViolet"),
        (1, "MapLedger"),
        (1, "SampleOrange"),
        (1, "ReferencedNotebook"),
    ] {
        let search = json!({"op":"search","project":project,"query":query});
        assert_eq!(v.execute_as("browser", search.clone())?, json!([]));
        assert_eq!(
            v.execute(search)?.as_array().unwrap().is_empty(),
            query == "FictionalViolet"
        );
    }
    let draft = v.execute(json!({"op":"context","project":1}))?;
    assert_eq!(draft["sources"].as_array().unwrap().len(), 1);
    assert!(draft["text"].as_str().unwrap().contains("MorningView"));
    let full = root.join("migration.zip");
    v.execute(json!({"op":"portable","kind":"full","path":full}))?;
    v.execute(json!({"op":"verify_portable","path":full}))?;
    let zip = CheckedZip::open(&full)?;
    assert!(!zip.paths().any(|p| p.contains("/Originals/")));
    let mut other = Vault::create(&root.join("destination"), PASS)?;
    let result = other.execute(json!({"op":"import_portable","path":full}))?;
    assert_eq!(result["deferred_memories"], 1);
    assert_eq!(result["omitted"], 2);
    let snapshot = root.join("snapshot");
    v.execute(json!({"op":"backup","path":snapshot}))?;
    let mut restored = Vault::restore(&snapshot, &root.join("restored"), PASS)?;
    let output = root.join("copy.bin");
    restored.execute(json!({"op":"extract","file":1,"path":output}))?;
    assert_eq!(fs::read(&output)?, b"FictionalViolet");
    restored.execute(json!({"op":"forget_file","file":1}))?;
    assert!(restored.execute(json!({"op":"memory","id":3})).is_err());
    restored.execute(json!({"op":"verify"}))?;
    drop(v);
    let db = inspect(&path)?;
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
        7
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM handoff_receipts", [], |r| r
            .get::<_, i64>(0))?,
        0
    );
    drop(db);
    let mut reopened = Vault::open(&path, PASS)?;
    assert_eq!(
        reopened.execute(json!({"op":"memory","id":5}))?["version"],
        2
    );
    Ok(())
}

#[test]
fn failed_reclassification_rolls_back_the_entire_upgrade() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("vault");
    legacy(&path, dir.path())?;
    inspect(&path)?.execute("UPDATE memories SET tags='invalid' WHERE id=5", [])?;
    assert!(Vault::open(&path, PASS).is_err());
    let db = inspect(&path)?;
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
        5
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM files WHERE protected=1", [], |r| r
            .get::<_, i64>(0))?,
        0
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM handoff_receipts", [], |r| r
            .get::<_, i64>(0))?,
        2
    );
    db.execute("UPDATE memories SET tags='[]' WHERE id=5", [])?;
    drop(db);
    Vault::open(&path, PASS)?.execute(json!({"op":"verify"}))?;
    Ok(())
}
