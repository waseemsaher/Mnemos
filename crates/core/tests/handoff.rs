use anyhow::Result;
use mnemos_core::Vault;
use serde_json::{Value, json};

const PASS: &str = "synthetic handoff only";

fn setup(root: &std::path::Path) -> Result<Vault> {
    let mut v = Vault::create(&root.join("source"), PASS)?;
    for name in ["Atlas", "Other"] {
        v.execute(json!({"op":"project","name":name}))?;
    }
    for (project, title, sensitive) in [
        (1, "River", false),
        (1, "Map", false),
        (1, "Hidden", true),
        (2, "Outside", false),
    ] {
        v.execute(json!({"op":"import","project":project,"title":title,"data":format!("{title} route ١٢"),"sensitive":sensitive}))?;
    }
    Ok(v)
}
fn draft() -> Value {
    json!({"op":"handoff","destination":"desk-04","project":1,"level":2})
}
fn confirm(v: &mut Vault, mut req: Value) -> Result<Value> {
    let view = v.execute(req.clone())?;
    assert!(view["review"].is_string());
    req["confirm_shared"] = view["review"].clone();
    v.execute(req)
}

#[test]
fn timestamped_import_is_searchable_only_by_the_owner_until_reviewed() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut vault = setup(d.path())?;
    let text = include_str!("../../../examples/field-notes.txt");
    let import = json!({"op":"import", "project":1, "title":"Trail", "format":"transcript",
        "data":text, "sensitive":false});
    assert_eq!(vault.execute(import.clone())?["imported"], 1);
    let lookup = json!({"op":"search","project":1,"query":"contour"});
    assert_eq!(vault.execute(lookup.clone())?[0]["title"], "Trail");
    for client in ["local-ai", "browser"] {
        assert_eq!(vault.execute_as(client, lookup.clone())?, json!([]));
    }
    assert!(!vault.execute(draft())?.to_string().contains("contour"));
    assert_eq!(vault.execute(import)?["duplicates"], 1);
    let metadata = vault.execute(json!({"op":"search","project":1,"query":"omitted"}))?;
    assert_eq!(metadata, json!([]));
    Ok(())
}

#[test]
fn suppression_requires_owner_confirmation_and_current_retention() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut v = setup(d.path())?;
    let full = draft();
    let view = v.execute(full.clone())?;
    assert_eq!(view["sources"].as_array().unwrap().len(), 2);
    assert!(!view.to_string().contains("Hidden"));
    assert!(!view.to_string().contains("Outside"));
    let mut skip = full.clone();
    skip["retained"] = json!(true);
    assert_eq!(v.execute(skip.clone())?["text"], view["text"]);
    assert_eq!(v.execute(json!({"op":"privacy"}))?["confirmed_handoffs"], 0);
    let receipt = confirm(&mut v, full.clone())?;
    assert_eq!(receipt["confirmed"], true);
    assert_eq!(receipt["estimated_tokens"], view["estimated_tokens"]);
    drop(v);
    let mut v = Vault::open(&d.path().join("source"), PASS)?;
    assert_eq!(v.execute(full.clone())?["text"], view["text"]);
    let empty = v.execute(skip.clone())?;
    assert_eq!(empty["text"], "");
    assert_eq!(empty["omitted_as_retained"], 2);
    assert!(empty.get("review").is_none());
    let mut another = skip.clone();
    another["destination"] = json!("desk-05");
    assert_eq!(v.execute(another)?["text"], view["text"]);
    v.execute(json!({"op":"import","project":1,"title":"New","data":"Waypoint one"}))?;
    let change = v.execute(skip.clone())?;
    assert_eq!(change["sources"].as_array().unwrap().len(), 1);
    assert!(change["text"].as_str().unwrap().contains("Waypoint one"));
    let info = v.execute(json!({"op":"privacy"}))?;
    assert_eq!(info["confirmed_handoffs"], 1);
    assert_eq!(info["confirmed_tokens"], view["estimated_tokens"]);
    let cleared = v.execute(json!({"op":"clear_handoffs","project":1,"destination":"desk-04"}))?;
    assert_eq!(cleared["cleared"], 2);
    assert_eq!(v.execute(skip)?["sources"].as_array().unwrap().len(), 3);
    Ok(())
}

#[test]
fn edited_inputs_and_policy_changes_cannot_confirm_old_drafts() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut v = setup(d.path())?;
    let mut stale = draft();
    stale["confirm_shared"] = v.execute(stale.clone())?["review"].clone();
    for (key, replacement) in [
        ("project", json!(2)),
        ("budget", json!(250)),
        ("destination", json!("desk-07")),
        ("valid_minutes", json!(180)),
        ("retained", json!(true)),
        ("exclude", json!([2])),
    ] {
        let mut altered = stale.clone();
        altered[key] = replacement;
        assert!(v.execute(altered).is_err());
    }
    v.execute(json!({"op":"privacy","mode":"local_only"}))?;
    assert!(v.execute(stale.clone()).is_err());
    assert!(v.execute(draft()).is_err());
    v.execute(json!({"op":"privacy","mode":"standard"}))?;
    v.execute(json!({"op":"sensitivity","conversation":2,"sensitive":true}))?;
    assert!(v.execute(stale).is_err());
    assert_eq!(v.execute(json!({"op":"privacy"}))?["confirmed_tokens"], 0);
    assert!(Vault::incognito()?.execute(draft()).is_err());
    for client in ["browser", "mcp:editor", "local-ai"] {
        assert!(v.execute_as(client, draft()).is_err());
    }
    Ok(())
}

#[test]
fn expired_forgotten_edited_and_restored_receipts_are_never_assumed_retained() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut v = setup(d.path())?;
    let mut change = draft();
    change["retained"] = json!(true);
    let save = json!({"op":"remember","kind":"decision","status":"decided","content":"Wetland route","sensitive":false,
        "pinned":true,"project":1,"confidence":100});
    v.execute(save)?;
    confirm(&mut v, draft())?;
    let backup = d.path().join("old.snapshot");
    v.execute(json!({"op":"backup","path":backup}))?;
    let mut restored = Vault::restore(&backup, &d.path().join("next"), PASS)?;
    assert_eq!(restored.execute(change.clone())?["omitted_as_retained"], 0);
    assert_eq!(v.execute(change.clone())?["text"], "");
    v.execute(json!({"op":"revise","kind":"decision","status":"confirmed","content":"Valley route","sensitive":false,
        "pinned":true,"id":5,"version":1,"confidence":100}))?;
    let result = v.execute(change.clone())?;
    assert_eq!(result["omitted_as_retained"], 2);
    assert!(result["text"].as_str().unwrap().contains("Valley route"));
    v.execute(json!({"op":"forget","conversation":1}))?;
    let db = rusqlite::Connection::open(d.path().join("source"))?;
    db.key(Some("main"), PASS, false)?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM handoff_receipts", [], |r| r
            .get::<_, i64>(0))?,
        1
    );
    db.execute("UPDATE handoff_receipts SET expires=unixepoch()-1", [])?;
    assert_eq!(v.execute(change)?["omitted_as_retained"], 0);
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}
