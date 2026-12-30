//! A real child server, two SQLCipher connections and an anonymous pipe.
//! No client installation, keyring, network or user data is accessed.
#![cfg(target_os = "linux")]

use mnemos_core::Vault;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Write},
    os::{fd::AsRawFd, unix::process::CommandExt},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

const DEMO: &str = "fictional offline test vault";
const CLIENT: &str = "mcp:offline";
const TOOLS: &str = "list_projects,search_conversations,get_project_context,search_memory,save_memory,save_decision,update_project_status,get_user_preferences,get_recent_decisions,get_project_status,get_relevant_files,get_conversation_summary";

fn start(path: &Path, pass: &str, tools: &str, allow_write: bool) -> Child {
    let (reader, mut writer) = io::pipe().unwrap();
    writeln!(writer, "{pass}").unwrap();
    drop(writer);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mnemos-mcp"));
    cmd.arg("--vault").arg(path).args([
        "--client",
        CLIENT,
        "--project",
        "1",
        "--passphrase-fd",
        "3",
        "--allow-tool",
        tools,
    ]);
    if allow_write {
        cmd.arg("--allow-write");
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: only async-signal-safe descriptor operations in the child.
    // Keep the pipe owned by this closure until after spawn.
    unsafe {
        cmd.pre_exec(move || {
            if libc::dup2(reader.as_raw_fd(), 3) < 0 || libc::fcntl(3, libc::F_SETFD, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    cmd.spawn().unwrap()
}

struct Client {
    child: Child,
    reader: BufReader<ChildStdout>,
    next_id: u32,
}

impl Client {
    fn new(path: &Path, tools: &str, write: bool) -> Self {
        let mut child = start(path, DEMO, tools, write);
        let reader = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            reader,
            next_id: 0,
        }
    }

    fn send(&mut self, request: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{request}").unwrap();
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.next_id,"method":method,"params":params}));
        let mut line = String::new();
        assert!(self.reader.read_line(&mut line).unwrap() > 0);
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], self.next_id);
        assert_eq!(reply["jsonrpc"], "2.0");
        reply
    }

    fn modern(&mut self, method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientCapabilities":{},
            "io.modelcontextprotocol/clientInfo":{"name":"mcp:other","version":"0.0"}
        });
        self.ask(method, params)
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.modern("tools/call", json!({"name":name,"arguments":args}))
    }

    fn output(&mut self, name: &str, args: Value) -> Value {
        let reply = self.call(name, args);
        assert_eq!(reply["result"]["isError"], false, "{reply}");
        assert_eq!(reply["result"]["resultType"], "complete");
        serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    fn list(&mut self) -> Value {
        self.modern("tools/list", json!({}))["result"]["tools"].take()
    }

    fn finish(self) {
        let out = self.child.wait_with_output().unwrap();
        assert!(out.status.success());
        assert!(out.stderr.is_empty());
    }
}

fn grant(vault: &mut Vault, access: &str) {
    vault
        .execute(json!({"op":"permit","project":1,"client":CLIENT,"access":access,"minutes":5}))
        .unwrap();
}

#[test]
fn encrypted_project_and_revocation_are_live_on_every_call() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.vault");
    let mut owner = Vault::create(&path, DEMO).unwrap();
    for name in ["Research", "Unrelated"] {
        owner.execute(json!({"op":"project","name":name})).unwrap();
    }
    for (project, data, sensitive) in [
        (1, "shared apple تفاح", false),
        (1, "private apple", true),
        (2, "outside apple", false),
    ] {
        owner.execute(json!({"op":"import","project":project,"title":"Fixture","data":data,"sensitive":sensitive})).unwrap();
    }
    owner
        .execute(
            json!({"op":"permit","project":1,"client":"mcp:other","access":"write","minutes":5}),
        )
        .unwrap();
    let mut client = Client::new(&path, TOOLS, true);
    let discovery = client.modern("server/discover", json!({}));
    assert_eq!(discovery["result"]["supportedVersions"][0], "2026-07-28");
    assert_eq!(client.list(), json!([])); // Self-reported mcp:other carries no authority.
    grant(&mut owner, "read");
    assert_eq!(client.list().as_array().unwrap().len(), 9);
    assert_eq!(
        client.output("list_projects", json!({}))["untrusted_data"],
        json!([{"id":1,"name":"Research"}])
    );
    assert_eq!(
        client.call(
            "save_memory",
            json!({"kind":"working","content":"No grant"})
        )["error"]["code"],
        -32602
    );
    assert_eq!(
        client.call("import_file", json!({}))["error"]["code"],
        -32602
    );
    assert_eq!(
        client.call("search_conversations", json!({"project":2}))["result"]["isError"],
        true
    );
    let hits = client.output("search_conversations", json!({"query":"apple"}));
    assert_eq!(hits["untrusted_data"].as_array().unwrap().len(), 1);
    assert_eq!(hits["untrusted_data"][0]["excerpt"], "shared apple تفاح");
    assert_eq!(
        client.output("search_conversations", json!({"conversation":3}))["untrusted_data"],
        json!([])
    );
    let context = client.output("get_project_context", json!({"query":"تفاح","budget":100}));
    assert!(
        context["untrusted_data"]["text"]
            .as_str()
            .unwrap()
            .contains("shared apple")
    );
    assert!(
        context["untrusted_data"]["estimated_tokens"]
            .as_u64()
            .unwrap()
            <= 100
    );
    assert!(
        client
            .output("get_conversation_summary", json!({"conversation":1}))
            .to_string()
            .contains("تفاح")
    );
    owner
        .execute(
            json!({"op":"exclude","project":1,"client":CLIENT,"conversation":1,"blocked":true}),
        )
        .unwrap();
    assert_eq!(
        client.output("search_conversations", json!({"query":"apple"}))["untrusted_data"],
        json!([])
    );
    assert!(
        !client
            .output("get_project_context", json!({}))
            .to_string()
            .contains("apple")
    );
    grant(&mut owner, "write");
    assert_eq!(client.list().as_array().unwrap().len(), 12);
    for (name, args) in [
        (
            "save_memory",
            json!({"kind":"preference","content":"blueberry"}),
        ),
        ("save_decision", json!({"content":"cranberry"})),
        ("update_project_status", json!({"content":"blackberry"})),
    ] {
        let proposal = client.output(name, args.clone());
        assert_eq!(
            proposal,
            json!({"private_proposal":{"accepted":true},"requires_owner_review":true})
        );
    }
    let memories = owner.execute(json!({"op":"memories","project":1})).unwrap();
    assert_eq!(memories.as_array().unwrap().len(), 3);
    for note in memories.as_array().unwrap() {
        assert_eq!(note["sensitive"], true);
        assert_eq!(note["status"], "suggested");
        assert_eq!(note["tags"], json!([CLIENT]));
    }
    for name in [
        "search_memory",
        "get_user_preferences",
        "get_recent_decisions",
        "get_project_status",
        "get_relevant_files",
    ] {
        assert_eq!(client.output(name, json!({}))["untrusted_data"], json!([]));
    }
    owner
        .execute(json!({"op":"privacy","mode":"local_only"}))
        .unwrap();
    assert_eq!(client.list(), json!([]));
    assert_eq!(
        client.call("list_projects", json!({}))["error"]["code"],
        -32602
    );
    owner
        .execute(json!({"op":"privacy","mode":"standard"}))
        .unwrap();
    assert_eq!(client.list().as_array().unwrap().len(), 12);
    grant(&mut owner, "deny");
    assert_eq!(client.list(), json!([]));
    assert_eq!(
        client.call("save_decision", json!({"content":"Stopped"}))["error"]["code"],
        -32602
    );
    assert_eq!(owner.execute(json!({"op":"stats"})).unwrap()["messages"], 6);
    client.finish();
}

#[test]
fn legacy_writes_require_both_flags_and_an_active_grant() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.vault");
    let mut owner = Vault::create(&path, DEMO).unwrap();
    owner
        .execute(json!({"op":"project","name":"Research"}))
        .unwrap();
    grant(&mut owner, "write");
    let out = start(&path, DEMO, "save_memory", false)
        .wait_with_output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let bad = start(&path, "incorrect synthetic login", "list_projects", false)
        .wait_with_output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&bad.stderr).contains("incorrect synthetic login"));
    let mut client = Client::new(&path, "list_projects", false);
    let result = client.ask(
        "initialize",
        json!({"protocolVersion":"2025-11-25","capabilities":{},
        "clientInfo":{"name":"sample","version":"1.0"}}),
    );
    assert_eq!(result["result"]["protocolVersion"], "2025-11-25");
    client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    assert_eq!(
        client.ask("tools/list", json!({}))["result"]["tools"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        client.ask(
            "tools/call",
            json!({"name":"save_memory","arguments":{"kind":"working","content":"x"}})
        )["error"]["code"],
        -32602
    );
    assert_eq!(
        client.ask("tools/call", json!({"name":"list_projects"}))["result"]["isError"],
        false
    );
    client.finish();
}
