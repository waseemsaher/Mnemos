//! Exercise the real session process in a synthetic, per-test XDG home.
#![cfg(target_os = "linux")]
use mnemos_core::Vault;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

const ORIGIN: &str = "chrome-extension://domodghcdamfepclcnnnhfomlndmpibp/";
const PASSPHRASE: &str = "fictional-garden-rain";

fn host(home: &Path, origin: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_mnemos-native"))
        .env_clear()
        .env("HOME", home)
        .env("XDG_DATA_HOME", home)
        .arg(origin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn send(process: &mut Child, request: Value) -> Value {
    let bytes = serde_json::to_vec(&request).unwrap();
    let input = process.stdin.as_mut().unwrap();
    input
        .write_all(&(bytes.len() as u32).to_ne_bytes())
        .unwrap();
    input.write_all(&bytes).unwrap();
    input.flush().unwrap();
    let output = process.stdout.as_mut().unwrap();
    let mut len = [0_u8; 4];
    output.read_exact(&mut len).unwrap();
    let size = u32::from_ne_bytes(len) as usize;
    assert!(size < 1024 * 1024);
    let mut reply = vec![0_u8; size];
    output.read_exact(&mut reply).unwrap();
    let text = std::str::from_utf8(&reply).unwrap();
    assert!(!text.contains(PASSPHRASE));
    serde_json::from_slice(&reply).unwrap()
}

fn finish(process: Child) {
    let result = process.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(result.stdout.is_empty());
    // A wrong key can produce internal SQLCipher diagnostics on stderr.
    let diagnostics = String::from_utf8_lossy(&result.stderr);
    for private in [PASSPHRASE, "incorrect-passphrase", "Orbit", "مدار"] {
        assert!(!diagnostics.contains(private));
    }
}

fn login(child: &mut Child, mode: &str) {
    let result = send(
        child,
        json!({"op":"unlock","passphrase":PASSPHRASE,"mode":mode}),
    );
    assert_eq!(result["ok"], true);
    assert_eq!(result["data"].as_array().unwrap().len(), 2);
}

#[test]
fn native_process_enforces_scopes_modes_and_current_consent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Mnemos/memory.vault");
    let mut vault = Vault::create(&path, PASSPHRASE).unwrap();
    for name in ["Orbit", "Harbor"] {
        vault.execute(json!({"op":"project","name":name})).unwrap();
    }
    drop(vault);
    finish(host(dir.path(), "chrome-extension://unrelated/"));
    let mut local = host(dir.path(), ORIGIN);
    let import = json!({"op":"import","project":1,"title":"Choice","source":"chatgpt","data":"Orbit uses مدار and SQLite","sensitive":false});
    let search = json!({"op":"search","project":1,"query":"مَدار"});
    let context = json!({"op":"context","project":1,"budget":500,"level":2});
    assert_eq!(
        send(&mut local, json!({"op":"hello"}))["data"]["protocol"],
        2
    );
    assert_eq!(send(&mut local, search.clone())["error"], "locked");
    assert_eq!(
        send(
            &mut local,
            json!({"op":"unlock","passphrase":"incorrect-passphrase","mode":"review"})
        )["error"],
        "unlock"
    );
    login(&mut local, "local");
    assert_eq!(
        send(&mut local, import.clone())["data"],
        json!({"accepted":true})
    );
    assert_eq!(
        send(&mut local, import.clone())["data"],
        json!({"accepted":true})
    );
    assert_eq!(send(&mut local, context.clone())["error"], "denied");
    for (project, sensitive, data) in [(1, true, "مدار hidden"), (2, false, "مدار private")]
    {
        let mut item = import.clone();
        item["sensitive"] = json!(sensitive);
        item["data"] = json!(data);
        item["project"] = json!(project);
        assert_eq!(send(&mut local, item)["data"], json!({"accepted":true}));
    }
    finish(local);
    let mut read_only = host(dir.path(), ORIGIN);
    assert_eq!(send(&mut read_only, search.clone())["error"], "locked");
    login(&mut read_only, "incognito");
    assert_eq!(send(&mut read_only, import)["error"], "denied");
    assert_eq!(send(&mut read_only, context.clone())["error"], "denied");
    assert_eq!(
        send(&mut read_only, search.clone())["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    finish(read_only);
    let mut share = host(dir.path(), ORIGIN);
    login(&mut share, "review");
    let mut selected = context.clone();
    selected["conversation"] = json!(1);
    assert_eq!(send(&mut share, selected.clone())["error"], "invalid");
    let hits = send(&mut share, search.clone())["data"].clone();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["source"], "ChatGPT (manual)");
    assert_eq!(hits[0]["conversation"], 1);
    let preview = send(&mut share, selected.clone())["data"].clone();
    assert!(preview["text"].as_str().unwrap().contains("SQLite"));
    let mut excluded = context.clone();
    excluded["exclude"] = json!([preview["sources"][0]["message"]]);
    assert_eq!(send(&mut share, excluded)["data"]["text"], "");
    for (field, value) in [
        ("budget", json!(5001)),
        ("level", json!(5)),
        ("project", json!(99)),
        ("query", json!("a".repeat(513))),
    ] {
        let mut invalid = context.clone();
        invalid[field] = value;
        assert_eq!(send(&mut share, invalid)["ok"], false);
    }
    // Another client makes the record sensitive while the popup remains open.
    let mut vault = Vault::open(&path, PASSPHRASE).unwrap();
    vault
        .execute(json!({"op":"sensitivity","conversation":1,"sensitive":true}))
        .unwrap();
    assert_eq!(send(&mut share, selected)["data"]["text"], "");
    assert_eq!(send(&mut share, search)["data"], json!([]));
    assert_eq!(
        vault.execute(json!({"op":"stats"})).unwrap()["conversations"],
        3
    );
    finish(share);
}

#[test]
fn live_policy_and_recent_suggestions_are_bounded_by_the_unlocked_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut owner = Vault::create(&dir.path().join("Mnemos/memory.vault"), PASSPHRASE).unwrap();
    for name in ["Atlas", "Lumen", "Tide", "Orbit", "Harbor"] {
        owner.execute(json!({"op":"project","name":name})).unwrap();
    }
    let grant = |project: u64, access: &str| json!({"op":"permit","project":project,"client":"browser","access":access});
    owner.execute(grant(5, "deny")).unwrap();
    let mut child = host(dir.path(), ORIGIN);
    let recent = json!({"op":"recent_projects"});
    let info = json!({"op":"project_info","project":1});
    let context = json!({"op":"context","project":1,"budget":500,"level":2});
    let save = json!({"op":"import","project":1,"source":"other","title":"Reading","data":"Summer map","sensitive":false});
    let search = json!({"op":"search","project":1,"query":"Summer"});
    for request in [recent.clone(), info.clone()] {
        assert_eq!(send(&mut child, request)["error"], "locked");
    }
    let unlock = |mode: &str| json!({"op":"unlock","passphrase":PASSPHRASE,"mode":mode});
    let choices = send(&mut child, unlock("review"));
    assert_eq!(choices["data"].as_array().unwrap().len(), 4);
    assert!(!choices.to_string().contains("Harbor"));
    assert_eq!(
        send(&mut child, recent.clone())["data"],
        json!([
        {"id":4,"name":"Orbit"},{"id":3,"name":"Tide"},{"id":2,"name":"Lumen"}])
    );
    assert_eq!(
        send(&mut child, info.clone())["data"],
        json!({
            "id":1,"privacy":"standard","access":"write","can_import":true,"can_context":true
        })
    );
    owner.execute(grant(5, "write")).unwrap();
    owner.execute(grant(4, "ask")).unwrap();
    assert_eq!(
        send(&mut child, json!({"op":"project_info","project":5}))["error"],
        "project"
    );
    assert_eq!(
        send(&mut child, recent.clone())["data"],
        json!([
        {"id":3,"name":"Tide"},{"id":2,"name":"Lumen"},{"id":1,"name":"Atlas"}])
    );
    owner.execute(grant(1, "read")).unwrap();
    assert_eq!(send(&mut child, info.clone())["data"]["can_import"], false);
    assert_eq!(send(&mut child, save.clone())["error"], "read_only");
    owner.execute(grant(1, "write")).unwrap();
    let exclude = |blocked: bool| json!({"op":"exclude","project":1,"client":"browser","kind":"conversation","blocked":blocked});
    owner.execute(exclude(true)).unwrap();
    assert_eq!(send(&mut child, info.clone())["data"]["can_import"], false);
    assert_eq!(send(&mut child, save.clone())["error"], "imports_blocked");
    owner.execute(exclude(false)).unwrap();
    owner
        .execute(json!({"op":"privacy","mode":"private_cloud"}))
        .unwrap();
    assert_eq!(
        send(&mut child, info.clone())["data"]["privacy"],
        "private_cloud"
    );
    assert_eq!(
        send(&mut child, save.clone())["data"],
        json!({"accepted":true})
    );
    assert_eq!(send(&mut child, search.clone())["data"], json!([]));
    assert_eq!(
        owner
            .execute(json!({"op":"conversation","conversation":1}))
            .unwrap()["sensitive"],
        true
    );
    owner
        .execute(json!({"op":"privacy","mode":"local_only"}))
        .unwrap();
    assert_eq!(send(&mut child, info.clone())["data"]["can_context"], false);
    assert_eq!(send(&mut child, context.clone())["error"], "local_only");
    owner.execute(grant(1, "deny")).unwrap();
    for request in [info.clone(), save.clone(), search, context] {
        assert_eq!(
            send(&mut child, request),
            json!({"ok":false,"error":"project_access"})
        );
    }
    assert!(!send(&mut child, recent).to_string().contains("Atlas"));
    owner.execute(grant(1, "write")).unwrap();
    owner
        .execute(json!({"op":"privacy","mode":"standard"}))
        .unwrap();
    assert!(send(&mut child, unlock("incognito"))["ok"] == true);
    let restricted = send(&mut child, info);
    assert_eq!(restricted["data"]["can_import"], false);
    assert_eq!(restricted["data"]["can_context"], false);
    assert_eq!(send(&mut child, save)["error"], "denied");
    finish(child);
}
