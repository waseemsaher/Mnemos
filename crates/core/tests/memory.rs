use anyhow::Result;
use mnemos_core::Vault;
use serde_json::{Value, json};

fn record(content: &str) -> Value {
    json!({"op":"remember","project":1,"kind":"preference","status":"suggested","content":content,
        "pinned":true,"confidence":30,"tags":["atlas"],"sensitive":false})
}
fn demo() -> Result<Vault> {
    let mut v = Vault::incognito()?;
    for name in ["First", "Second"] {
        v.execute(json!({"op":"project","name":name}))?;
    }
    Ok(v)
}

#[test]
fn suggestion_remains_unconfirmed_and_old_versions_stay_out_of_context() -> Result<()> {
    let mut v = demo()?;
    let x = record("blueberry");
    assert_eq!(v.execute(x.clone())?, json!({"id":1,"version":1}));
    assert!(v.execute(x.clone()).is_err());
    let ctx = json!({"op":"context","project":1});
    let find = json!({"op":"search","query":"atlas","shareable_only":true});
    assert_eq!(v.execute(ctx.clone())?["text"], "");
    assert_eq!(v.execute(find.clone())?, json!([]));
    let mut edit = x;
    edit.as_object_mut().unwrap().remove("project");
    edit["op"] = json!("revise");
    edit["id"] = json!(1);
    edit["version"] = json!(1);
    edit["status"] = json!("confirmed");
    edit["content"] = json!("apricot");
    assert_eq!(v.execute(edit.clone())?["version"], 2);
    assert!(v.execute(edit.clone()).is_err());
    assert!(
        v.execute(ctx.clone())?["text"]
            .as_str()
            .unwrap()
            .contains("preference/confirmed")
    );
    assert_eq!(v.execute(find.clone())?[0]["excerpt"], "apricot");
    assert_eq!(
        v.execute(json!({"op":"search","query":"blueberry"}))?,
        json!([])
    );
    let history = json!({"op":"memory_history","id":1});
    assert_eq!(v.execute(history.clone())?[0]["status"], "suggested");
    edit["expires"] = json!(1234);
    edit["version"] = json!(2);
    v.execute(edit)?;
    assert_eq!(v.execute(ctx)?["text"], "");
    assert_eq!(v.execute(find)?, json!([]));
    assert_eq!(v.execute(json!({"op":"memory","id":1}))?["version"], 3);
    assert_eq!(
        v.execute(json!({"op":"conversation","conversation":1}))?["memory"],
        true
    );
    v.execute(json!({"op":"forget","conversation":1}))?;
    assert_eq!(v.execute(history)?, json!([]));
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn provenance_prevents_cross_project_leaks_and_revokes_derivatives() -> Result<()> {
    let mut v = demo()?;
    v.execute(json!({"op":"import","project":1,"title":"design","data":"Open question"}))?;
    let mut x = record("prefer roses");
    x["status"] = json!("confirmed");
    x["source_conversation"] = json!(1);
    x["project"] = json!(2);
    assert!(v.execute(x.clone()).is_err());
    x["project"] = json!(1);
    assert_eq!(v.execute(x)?["id"], 2);
    let share = json!({"op":"search","query":"roses","shareable_only":true});
    assert_eq!(v.execute(share.clone())?[0]["conversation"], 2);
    assert!(
        v.execute(json!({"op":"move","conversation":1,"project":2}))
            .is_err()
    );
    v.execute(json!({"op":"sensitivity","conversation":1,"sensitive":true}))?;
    assert_eq!(v.execute(share)?, json!([]));
    assert_eq!(v.execute(json!({"op":"memory","id":2}))?["sensitive"], true);
    v.execute(json!({"op":"forget","conversation":1}))?;
    assert_eq!(v.execute(json!({"op":"stats"}))?["messages"], 0);
    assert_eq!(v.execute(json!({"op":"memory_history","id":2}))?, json!([]));
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn restore_upgrades_v1_without_touching_source() -> Result<()> {
    use rusqlite::Connection;
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("v1");
    let pass = "synthetic migration input";
    let db = Connection::open(&source)?;
    db.key(Some("main"), pass, false)?;
    db.execute_batch(include_str!("../src/schema.sql"))?;
    db.execute_batch("PRAGMA application_id=0x4d4e454d; PRAGMA user_version=1; INSERT INTO projects(name) VALUES('Earlier project');")?;
    drop(db);
    let original = std::fs::read(&source)?;
    let path = tmp.path().join("v2");
    let mut v = Vault::restore(&source, &path, pass)?;
    assert_eq!(
        v.execute(json!({"op":"projects"}))?[0]["name"],
        "Earlier project"
    );
    v.execute(record("note"))?;
    drop(v);
    assert_eq!(std::fs::read(&source)?, original);
    let mut reopened = Vault::open(&path, pass)?;
    assert_eq!(
        reopened.execute(json!({"op":"memory","id":1}))?["content"],
        "note"
    );
    reopened.execute(json!({"op":"verify"}))?;
    Ok(())
}
