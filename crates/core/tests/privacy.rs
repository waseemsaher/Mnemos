use anyhow::Result;
use mnemos_core::Vault;
use serde_json::{Value, json};
use std::fs;
use tempfile::tempdir;

const CLIENT: &str = "mcp:editor";
const PASS: &str = "synthetic test passphrase";

#[test]
fn assignment_examples_match_the_browser_and_desktop_draft_checks() -> Result<()> {
    let samples: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/assignment-patterns.json"
    ))?;
    for (group, expected) in [("restricted", true), ("ordinary", false)] {
        for sample in samples[group].as_array().unwrap() {
            assert_eq!(
                mnemos_core::looks_sensitive(sample.as_str().unwrap()),
                expected,
                "{sample}"
            );
        }
    }
    Ok(())
}

#[test]
fn credential_assignments_stay_visible_to_the_owner_and_out_of_all_handoffs() -> Result<()> {
    let mut v = Vault::incognito()?;
    let name = "APP_PASSWORD=[example]";
    let alias = r#"{"refreshToken":"[example]"}"#;
    v.execute(json!({"op":"project","name":name,"aliases":[alias,"مدار"]}))?;
    v.execute(permit(CLIENT, "read"))?;
    v.execute(json!({"op":"import","project":1,"title":"Map","data":"A quiet lake"}))?;
    for (title, source, body) in [
        ("Draft", "Manual", r#"{"password":"[example]"}"#),
        ("OPENAI_API_KEY=[example]", "Manual", "Caption"),
        ("Field journal", "CLIENT_SECRET=[example]", "Sketch"),
    ] {
        v.execute(json!({"op":"import","project":1,"title":title,"source":source,"data":body}))?;
    }
    v.execute(json!({"op":"remember","project":1,"kind":"working","status":"confirmed",
        "content":"Sensitive metadata","tags":[alias],"sensitive":false,"pinned":false,"confidence":100}))?;
    for id in 2..=4 {
        assert!(
            v.execute(json!({"op":"sensitivity","conversation":id,"sensitive":false}))
                .is_err()
        );
    }
    let file = tempdir()?;
    let path = file.path().join("settings.json");
    fs::write(&path, r#"{"access_token":"[example]"}"#)?;
    v.execute(json!({"op":"import_file","project":1,"path":path,"format":"file"}))?;
    assert!(
        v.execute(json!({"op":"file_sensitivity","file":1,"sensitive":false}))
            .is_err()
    );
    assert_eq!(v.execute(json!({"op":"privacy"}))?["sensitive"], 5);
    let owner = json!({"op":"search","project":1,"query":alias});
    assert_eq!(v.execute(owner.clone())?.as_array().unwrap().len(), 6);
    for client in ["browser", "local-ai", CLIENT] {
        assert_eq!(v.execute_as(client, owner.clone())?, json!([]));
        assert_eq!(
            v.execute_as(client, request("project_info"))?["name"],
            "Private project 1"
        );
        let scope = json!({"op":"context","project":1,"query":"مدار"});
        let output = v.execute_as(client, scope)?;
        assert!(output["text"].as_str().unwrap().contains("quiet lake"));
        assert!(!output.to_string().contains("[example]"));
        assert_eq!(output["sources"].as_array().unwrap().len(), 1);
        let hits = v.execute_as(client, request("search"))?;
        assert_eq!(hits.as_array().unwrap().len(), 1);
        assert_eq!(hits[0]["title"], "Map");
    }
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn a_keyword_window_cannot_separate_an_old_assignment_from_its_value() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("library");
    let mut v = Vault::create(&path, PASS)?;
    v.execute(json!({"op":"project","name":"Orbit"}))?;
    v.execute(json!({"op":"import","project":1,"title":"Notes","data":"Canary"}))?;
    // Model an older index that classified the row before the current checks.
    // The matched text and index membership remain in place.
    let db = rusqlite::Connection::open(&path)?;
    db.key(Some("main"), PASS, false)?;
    db.execute(
        "UPDATE messages SET content=? WHERE id=1",
        [format!("APP_PASSWORD={}Canary", "x".repeat(500))],
    )?;
    drop(db);
    let request = json!({"op":"search","project":1,"query":"Canary"});
    let owner = v.execute(request.clone())?;
    assert!(owner[0]["excerpt"].as_str().unwrap().contains("Canary"));
    assert!(!owner[0]["excerpt"].as_str().unwrap().contains("PASSWORD"));
    assert_eq!(v.execute_as("browser", request)?, json!([]));
    let context = json!({"op":"context","project":1,"query":"Canary"});
    assert_eq!(v.execute(context.clone())?["text"], "");
    assert_eq!(v.execute_as("local-ai", context)?["text"], "");
    Ok(())
}

#[test]
fn hidden_direction_controls_are_preserved_for_the_owner_and_excluded_from_sharing() -> Result<()> {
    let mut v = Vault::incognito()?;
    v.execute(json!({"op":"project","name":"مدار"}))?;
    let visible = "SQLite يعمل دون اتصال";
    let disguised = "Contour \u{202e}map\u{202c}";
    for (title, body) in [("Clear", visible), ("Direction", disguised)] {
        v.execute(json!({"op":"import","project":1,"title":title,"data":body}))?;
    }
    assert_eq!(
        v.execute(json!({"op":"messages","conversation":2}))?[0]["content"],
        disguised
    );
    let request = json!({"op":"context","project":1,"budget":500});
    for response in [
        v.execute(request.clone())?,
        v.execute_as("local-ai", request)?,
    ] {
        assert_eq!(response["sources"].as_array().unwrap().len(), 1);
        assert!(response["text"].as_str().unwrap().contains(visible));
        assert!(!response["text"].as_str().unwrap().contains("Contour"));
    }
    for ch in ['\u{202a}', '\u{202c}', '\u{202e}', '\u{2066}', '\u{2069}'] {
        assert!(mnemos_core::looks_sensitive(&format!("Hello{ch}مرحبا")));
    }
    Ok(())
}

fn populate(v: &mut Vault) -> Result<()> {
    for name in ["Atlas", "Atlas private"] {
        v.execute(json!({"op":"project","name":name}))?;
    }
    for (project, title, sensitive) in [
        (1, "First", false),
        (1, "Sensitive", true),
        (2, "Other", false),
    ] {
        v.execute(json!({"op":"import","project":project,"title":title,"sensitive":sensitive,"data":format!("SQLite {title}")}))?;
    }
    v.execute(json!({"op":"remember","project":1,"kind":"decision","source_conversation":1,
        "status":"decided","pinned":true,"confidence":100,"sensitive":false,"content":"SQLite for local search"}))?;
    Ok(())
}
fn request(op: &str) -> Value {
    json!({"op":op,"project":1})
}
fn permit(client: &str, access: &str) -> Value {
    json!({"op":"permit","client":client,"access":access,"minutes":5,"project":1})
}
fn category(kind: &str, blocked: bool) -> Value {
    json!({"op":"exclude","project":1,"client":CLIENT,"kind":kind,"blocked":blocked})
}
fn demo() -> Result<Vault> {
    let mut v = Vault::incognito()?;
    populate(&mut v)?;
    v.execute(permit(CLIENT, "read"))?;
    Ok(v)
}

#[test]
fn reject_ambient_discovery_and_owner_commands() -> Result<()> {
    let mut v = demo()?;
    let info = request("project_info");
    assert_eq!(
        v.execute_as(CLIENT, info.clone())?,
        json!({"id":1,"name":"Atlas","access":"read"})
    );
    for client in ["mcp:another", "mcp:", "mcp:../../", "unknown", "MCP:editor"] {
        assert!(v.execute_as(client, info.clone()).is_err());
    }
    for op in [
        "stats",
        "projects",
        "permit",
        "privacy",
        "exclude",
        "backup",
        "verify",
        "export",
        "forget",
        "memory",
        "remember",
        "messages",
        "revise",
        "conversation",
        "reconstruct",
    ] {
        assert!(v.execute_as(CLIENT, request(op)).is_err(), "{op}");
    }
    for req in [
        json!({"op":"search","project":2}),
        json!({"op":"search","project":1,"limit":21}),
        json!({"op":"search","project":1,"shareable_only":false}),
        json!({"op":"search","project":1,"client":"browser"}),
        json!({"op":"search"}),
        json!({"op":"context","project":1,"budget":5001}),
        json!({"op":"search","project":1,"kind":"other"}),
    ] {
        assert!(v.execute_as(CLIENT, req).is_err());
    }
    for req in [
        json!({"op":"permit","project":1,"client":CLIENT,"access":"read"}),
        json!({"op":"permit","project":1,"client":CLIENT,"access":"read","minutes":43201}),
        permit("local-ai", "write"),
        permit(CLIENT, "admin"),
        json!({"op":"exclude","project":1,"client":CLIENT,"conversation":3,"blocked":true}),
    ] {
        assert!(v.execute(req).is_err());
    }
    Ok(())
}

#[test]
fn scope_is_applied_before_recent_keyword_results_and_context() -> Result<()> {
    let mut v = demo()?;
    let kw = json!({"op":"search","project":1,"query":"SQLite"});
    let decision = json!({"op":"search","project":1,"kind":"decision","query":"SQLite"});
    let c = json!({"op":"search","project":1,"kind":"conversation"});
    let ctx = json!({"op":"context","project":1,"query":"SQLite"});
    for req in [kw.clone(), request("search")] {
        let rows = v.execute_as(CLIENT, req)?;
        assert_eq!(rows.as_array().unwrap().len(), 2);
        for hit in rows.as_array().unwrap() {
            assert_eq!(hit["project"], 1);
            assert_eq!(hit["sensitive"], false);
        }
    }
    assert_eq!(
        v.execute_as(CLIENT, decision.clone())?[0]["conversation"],
        4
    );
    assert_eq!(v.execute_as(CLIENT, c.clone())?[0]["conversation"], 1);
    v.execute(category("decision", true))?;
    assert_eq!(v.execute_as(CLIENT, decision.clone())?, json!([]));
    assert_eq!(
        v.execute_as(CLIENT, ctx.clone())?["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    v.execute(category("decision", false))?;
    for kind in ["memory", "conversation"] {
        v.execute(category(kind, true))?;
        assert_eq!(v.execute_as(CLIENT, decision.clone())?, json!([]));
        if kind == "conversation" {
            assert_eq!(v.execute_as(CLIENT, c.clone())?, json!([]));
        }
        v.execute(category(kind, false))?;
    }
    v.execute(json!({"op":"exclude","project":1,"client":CLIENT,"conversation":1,"blocked":true}))?;
    for req in [kw, request("search"), decision, c] {
        assert_eq!(v.execute_as(CLIENT, req)?, json!([]));
    }
    for req in [ctx, request("context")] {
        assert_eq!(v.execute_as(CLIENT, req.clone())?["text"], "");
        assert_eq!(
            v.execute_as("local-ai", req)?["sources"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    assert_eq!(
        v.execute(json!({"op":"search","query":"SQLite"}))?
            .as_array()
            .unwrap()
            .len(),
        4
    );
    Ok(())
}

#[test]
fn separate_live_clients_recheck_revocation_and_snapshot_never_restores_mcp_access() -> Result<()> {
    let d = tempdir()?;
    let file = d.path().join("library");
    let backup = d.path().join("backup");
    let mut owner = Vault::create(&file, PASS)?;
    populate(&mut owner)?;
    let mut client = Vault::open(&file, PASS)?;
    for access in ["ask", "deny", "read", "write", "deny", "read"] {
        owner.execute(permit(CLIENT, access))?;
        assert_eq!(
            client.execute_as(CLIENT, request("context")).is_ok(),
            matches!(access, "read" | "write")
        );
    }
    owner.execute(permit("browser", "deny"))?;
    let list = client.execute_as("browser", json!({"op":"projects"}))?;
    assert_eq!(list, json!([{"id":2,"name":"Atlas private"}]));
    assert!(client.execute_as("browser", request("search")).is_err());
    owner.execute(json!({"op":"backup","path":backup}))?;
    client.execute_as(CLIENT, request("context"))?;
    for mut copy in [
        Vault::open(&backup, PASS)?,
        Vault::restore(&file, &d.path().join("copy"), PASS)?,
    ] {
        for label in [CLIENT, "browser"] {
            assert!(copy.execute_as(label, request("context")).is_err());
        }
    }
    // Expire without a time-dependent sleep.
    let db = rusqlite::Connection::open(&file)?;
    db.key(Some("main"), PASS, false)?;
    db.execute(
        "UPDATE permissions SET expires=unixepoch()-1 WHERE client=?",
        [CLIENT],
    )?;
    assert!(client.execute_as(CLIENT, request("context")).is_err());
    Ok(())
}

#[test]
fn proposals_are_private_and_duplicate_response_does_not_reveal_private_history() -> Result<()> {
    let mut v = demo()?;
    let propose =
        json!({"op":"propose","project":1,"kind":"preference","content":"Prefer stone paths"});
    assert!(v.execute_as(CLIENT, propose.clone()).is_err());
    v.execute(permit(CLIENT, "write"))?;
    for _ in 0..2 {
        assert_eq!(
            v.execute_as(CLIENT, propose.clone())?,
            json!({"accepted":true})
        );
    }
    let saved = v.execute(json!({"op":"memory","id":5}))?;
    assert_eq!(saved["sensitive"], true);
    assert_eq!(saved["status"], "suggested");
    assert_eq!(saved["tags"], json!([CLIENT]));
    assert_eq!(
        v.execute_as(CLIENT, json!({"op":"search","project":1,"query":"stone"}))?,
        json!([])
    );
    v.execute(category("preference", true))?;
    assert!(v.execute_as(CLIENT, propose).is_err());
    assert_eq!(v.execute(json!({"op":"privacy"}))?["memories"], 2);
    Ok(())
}

#[test]
fn profiles_protect_new_imports_and_block_external_handoffs() -> Result<()> {
    let mut v = demo()?;
    let item = json!({"op":"import","project":1,"format":"txt","title":"Light","source":"Manual","data":"Marigold","sensitive":false});
    v.execute(permit("browser", "read"))?;
    assert!(v.execute_as("browser", item.clone()).is_err());
    v.execute(permit("browser", "write"))?;
    v.execute(json!({"op":"privacy","mode":"private_cloud"}))?;
    assert_eq!(
        v.execute(json!({"op":"stats"}))?["privacy"],
        "private_cloud"
    );
    for _ in 0..2 {
        assert_eq!(
            v.execute_as("browser", item.clone())?,
            json!({"accepted":true})
        );
    }
    v.execute(json!({"op":"import","project":1,"title":"Window","data":"Marigold"}))?;
    let find = json!({"op":"search","project":1,"query":"Marigold"});
    assert_eq!(v.execute_as("browser", find.clone())?, json!([]));
    assert_eq!(v.execute(find)?.as_array().unwrap().len(), 2);
    v.execute(json!({"op":"privacy","mode":"local_only"}))?;
    assert!(v.execute_as("browser", request("context")).is_err());
    assert!(v.execute_as(CLIENT, request("project_info")).is_err());
    v.execute_as("browser", request("search"))?;
    v.execute_as("local-ai", request("context"))?;
    v.execute(json!({"op":"privacy","mode":"standard"}))?;
    v.execute_as(CLIENT, request("context"))?;
    Ok(())
}

#[test]
fn protected_duplicates_do_not_delete_files_or_dependent_memories() -> Result<()> {
    let d = tempdir()?;
    let mut v = demo()?;
    for name in ["note.md", "private.gpg"] {
        let path = d.path().join(name);
        fs::write(&path, "Iris source file")?;
        let import = json!({"op":"import_file","project":1,"format":"file","path":path});
        if name == "note.md" {
            v.execute(import)?;
            v.execute(json!({"op":"remember","project":1,"kind":"decision","source_conversation":5,
                "status":"decided","pinned":true,"confidence":100,"sensitive":false,"content":"Iris petals"}))?;
        } else {
            assert!(v.execute(import).is_err());
        }
    }
    let files = v.execute(json!({"op":"files"}))?;
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert_eq!(files[0]["indexed"], true);
    let search = json!({"op":"search","project":1,"query":"iris"});
    assert_eq!(
        v.execute_as(CLIENT, search.clone())?
            .as_array()
            .unwrap()
            .len(),
        2
    );
    v.execute(category("attachment", true))?;
    assert_eq!(v.execute_as(CLIENT, search.clone())?, json!([]));
    assert_eq!(v.execute(search)?.as_array().unwrap().len(), 2);
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn hidden_vocabulary_does_not_change_bm25_or_displace_visible_hits() -> Result<()> {
    let mut v = demo()?;
    for word in ["Willow", "Forest"] {
        v.execute(json!({"op":"import","project":1,"title":"Tree","data":word}))?;
    }
    let q = json!({"op":"search","project":1,"query":"forest willow"});
    let initial = v.execute_as(CLIENT, q.clone())?;
    assert_eq!(initial.as_array().unwrap().len(), 2);
    let ctx = json!({"op":"context","project":1,"query":"forest willow"});
    let draft = v.execute_as(CLIENT, ctx.clone())?;
    // Newer matches in another project, plus an excluded thread from this one.
    for project in [2, 1] {
        let rows = (0..300)
            .map(|i| json!({"role":"user","content":format!("Forest {i}")}))
            .collect::<Vec<_>>();
        let messages = json!({"title":"Shared term","messages":rows});
        v.execute(json!({"op":"import","project":project,"title":"Test","data":messages.to_string(),"format":"json"}))?;
        if project == 1 {
            let id = v.execute(json!({"op":"conversations","project":1}))?[0]["id"].clone();
            v.execute(json!({"op":"exclude","project":1,"client":CLIENT,"conversation":id,"blocked":true}))?;
        }
        assert_eq!(v.execute_as(CLIENT, q.clone())?, initial);
        assert_eq!(v.execute_as(CLIENT, ctx.clone())?, draft);
    }
    Ok(())
}

#[test]
fn browser_can_distinguish_vault_policy_from_session_mode() -> Result<()> {
    let mut v = demo()?;
    let info = request("project_info");
    let details = v.execute_as("browser", info.clone())?;
    assert_eq!(details["can_import"], true);
    assert_eq!(details["privacy"], "standard");
    v.execute(
        json!({"op":"exclude","client":"browser","project":1,"kind":"conversation","blocked":true}),
    )?;
    v.execute(json!({"op":"privacy","mode":"private_cloud"}))?;
    let details = v.execute_as("browser", info.clone())?;
    assert_eq!(details["can_import"], false);
    assert_eq!(details["privacy"], "private_cloud");
    let req = json!({"op":"import","project":1,"format":"txt","title":"Light","source":"Manual","data":"Marigold","sensitive":false});
    assert!(v.execute_as("browser", req).is_err());
    v.execute(permit("browser", "deny"))?;
    assert!(v.execute_as("browser", info).is_err());
    Ok(())
}
