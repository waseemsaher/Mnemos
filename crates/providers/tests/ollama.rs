mod common;
use common::{MODEL, Mock, PASSPHRASE, Reply, generation, seed, status, tags};
use mnemos_core::Vault;
use mnemos_providers::{Context, Ollama, Plan, Ranking, Task};
use serde_json::{Value, json};
use std::{
    io::Write,
    net::TcpListener,
    process::{Command, Stdio},
    time::Duration,
};

fn fixture() -> Vault {
    let mut vault = Vault::incognito().unwrap();
    seed(&mut vault);
    vault
}

fn context() -> Context {
    Context {
        budget: 500,
        query: None,
        conversation: None,
    }
}
fn search(ranking: Ranking) -> Task {
    Task::Search {
        query: "SQLite".into(),
        ranking,
        limit: 2,
    }
}
fn run(vault: &mut Vault, model: &Ollama, task: Task) -> Value {
    let plan = Plan::prepare(vault, 1, task, model).unwrap();
    let preview = plan.preview();
    plan.run_approved(vault, preview["approval"].as_str().unwrap())
        .unwrap()
}

#[test]
fn preview_and_consent_bind_the_exact_target_payload_and_project() {
    let mut vault = fixture();
    let server = Mock::new(vec![status(), tags(), generation()]);
    let provider = server.provider();
    let task = Task::Ask {
        context: context(),
        question: "Which storage engine?".into(),
    };
    let plan = Plan::prepare(&mut vault, 1, task.clone(), &provider).unwrap();
    let preview = plan.preview();
    assert_eq!(preview["status"], "preview");
    let digest = preview["approval"].as_str().unwrap();
    assert_eq!(digest.len(), 64);
    assert_eq!(preview["sources"].as_array().unwrap().len(), 2);
    let output = preview.to_string();
    for protected in [
        "Confidential-project",
        "cross-project",
        "hidden-by-user",
        "credential@example.invalid",
    ] {
        assert!(!output.contains(protected));
    }
    for altered in [
        Ollama::new(
            "alternative:local".into(),
            server.port,
            Duration::from_secs(3),
        )
        .unwrap(),
        Ollama::new(
            MODEL.into(),
            if server.port == 65535 {
                65534
            } else {
                server.port + 1
            },
            Duration::from_secs(3),
        )
        .unwrap(),
    ] {
        assert!(
            Plan::prepare(&mut vault, 1, task.clone(), &altered)
                .unwrap()
                .run_approved(&mut vault, digest)
                .is_err()
        );
    }
    assert!(
        Plan::prepare(&mut vault, 2, task.clone(), &provider)
            .unwrap()
            .run_approved(&mut vault, digest)
            .is_err()
    );
    assert!(
        Plan::prepare(&mut vault, 1, Task::Summarize(context()), &provider)
            .unwrap()
            .run_approved(&mut vault, digest)
            .is_err()
    );
    let response = plan.run_approved(&mut vault, digest).unwrap();
    assert_eq!(response["status"], "local_ai");
    assert_eq!(response["generated"], "Local search [1].");
    let recorded = server.recorded();
    assert_eq!(recorded[0].line, "GET /api/status HTTP/1.1");
    assert_eq!(recorded[1].line, "GET /api/tags HTTP/1.1");
    assert_eq!(recorded[2].line, "POST /api/generate HTTP/1.1");
    assert_eq!(recorded[2].body, preview["post"]["body"]);
    assert_eq!(recorded[2].body["stream"], false);
    assert_eq!(recorded[2].body["keep_alive"], 0);
    assert_eq!(recorded[2].body["options"]["num_predict"], 256);
    assert!(!recorded[2].body.to_string().contains("Storage decision"));
    assert_eq!(
        vault.execute(json!({"op":"stats"})).unwrap()["conversations"],
        5
    );
}

#[test]
fn no_requests_for_preview_bad_approval_or_revoked_eligibility() {
    let mut vault = fixture();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let provider = Ollama::new(
        MODEL.into(),
        listener.local_addr().unwrap().port(),
        Duration::from_millis(100),
    )
    .unwrap();
    assert!(Plan::prepare(&mut vault, 0, search(Ranking::Semantic), &provider).is_err());
    assert!(
        Plan::prepare(
            &mut vault,
            1,
            Task::Ask {
                context: context(),
                question: "secret=demo".into()
            },
            &provider
        )
        .is_err()
    );
    assert!(
        Plan::prepare(
            &mut vault,
            1,
            Task::Summarize(Context {
                conversation: Some(5),
                ..context()
            }),
            &provider
        )
        .is_err()
    );
    let plan = Plan::prepare(&mut vault, 1, search(Ranking::Hybrid), &provider).unwrap();
    assert!(plan.run_approved(&mut vault, "no").is_err());
    let revoked = Plan::prepare(&mut vault, 1, search(Ranking::Hybrid), &provider).unwrap();
    let preview = revoked.preview();
    vault
        .execute(json!({"op":"sensitivity","conversation":1,"sensitive":true}))
        .unwrap();
    assert!(
        revoked
            .run_approved(&mut vault, preview["approval"].as_str().unwrap())
            .is_err()
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn semantic_and_hybrid_rank_only_eligible_excerpts() {
    let mut vault = fixture();
    for (ranking, expected) in [(Ranking::Semantic, 2), (Ranking::Hybrid, 1)] {
        let server = Mock::new(vec![
            status(),
            tags(),
            Reply::Json(json!({
                "model":MODEL,"embeddings":[[1,0],[0,1],[1,0]]
            })),
        ]);
        let result = run(&mut vault, &server.provider(), search(ranking));
        assert_eq!(result["status"], "local_ai");
        assert_eq!(result["results"][0]["conversation"], expected);
        assert_eq!(result["results"].as_array().unwrap().len(), 2);
        let recorded = server.recorded();
        assert_eq!(recorded[2].line, "POST /api/embed HTTP/1.1");
        assert_eq!(recorded[2].body["truncate"], false);
        let inputs = recorded[2].body["input"].as_array().unwrap();
        assert_eq!(inputs.len(), 3);
        assert_eq!(inputs[0], "SQLite");
        assert!(inputs[1].as_str().unwrap().contains("مدار"));
        assert!(inputs[2].as_str().unwrap().contains("entrance"));
    }
}

#[test]
fn cloud_enabled_remote_or_uninstalled_models_never_receive_content() {
    let mut vault = fixture();
    for replies in [
        vec![Reply::Json(json!({"cloud":{"disabled":false}}))],
        vec![Reply::Json(
            json!({"cloud":{"disabled":true},"error":"could not read status"}),
        )],
        vec![
            status(),
            Reply::Json(json!({"error":"incomplete list","models":[{"name":MODEL,
            "size":1,"digest":"a".repeat(64)}]})),
        ],
        vec![Reply::Json(json!({"cloud":{}}))],
        vec![status(), Reply::Json(json!({"models":[]}))],
        vec![
            status(),
            Reply::Json(json!({"models":[{"name":MODEL, "size":1,
            "digest":"a".repeat(64),"remote_host":"example.invalid"}]})),
        ],
        vec![
            status(),
            Reply::Json(json!({"models":[{"name":MODEL, "size":1,
            "digest":"a".repeat(64),"capabilities":["embedding"]}]})),
        ],
    ] {
        let server = Mock::new(replies);
        let result = run(&mut vault, &server.provider(), Task::Summarize(context()));
        assert_eq!(result["status"], "fallback");
        assert_eq!(result["method"], "extractive");
        assert!(
            result["context"]["text"]
                .as_str()
                .unwrap()
                .contains("SQLite")
        );
        assert!(server.recorded().iter().all(|r| r.body.is_null()));
    }
}

#[test]
fn redirects_timeouts_and_untrusted_replies_fall_back_locally() {
    let mut vault = fixture();
    let sink = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    sink.set_nonblocking(true).unwrap();
    for reply in [
        Reply::Redirect(sink.local_addr().unwrap().port()),
        Reply::Json(json!({"model":"unexpected:local","done":true,"response":"fictional-echo"})),
        Reply::Json(json!({"model":MODEL,"done":false,"response":"fictional-echo"})),
        Reply::Json(json!({"model":MODEL,"done":true,"response":"secret=fictional-echo"})),
        Reply::Json(json!({"model":MODEL,"done":true,"response":"x".repeat(270*1024)})),
    ] {
        let server = Mock::new(vec![status(), tags(), reply]);
        let result = run(&mut vault, &server.provider(), Task::Summarize(context()));
        assert_eq!(result["status"], "fallback");
        assert!(!result.to_string().contains("fictional-echo"));
        assert_eq!(server.recorded().len(), 3);
    }
    assert_eq!(
        sink.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let server = Mock::new(vec![Reply::Delay]);
    let model = Ollama::new(MODEL.into(), server.port, Duration::from_millis(100)).unwrap();
    let result = run(&mut vault, &model, search(Ranking::Semantic));
    assert_eq!(result["status"], "fallback");
    assert_eq!(result["reason"], "timeout");
    assert_eq!(result["method"], "keyword");
    assert_eq!(server.recorded().len(), 1);
}

#[test]
fn malformed_embeddings_and_offline_runtime_return_useful_data() {
    let mut vault = fixture();
    for vectors in [
        json!([]),
        json!([[0], [0], [1]]),
        json!([[1], [1, 2], [1]]),
        json!([[1], [1]]),
    ] {
        let server = Mock::new(vec![
            status(),
            tags(),
            Reply::Json(json!({"model":MODEL,"embeddings":vectors})),
        ]);
        let result = run(&mut vault, &server.provider(), search(Ranking::Hybrid));
        assert_eq!(result["status"], "fallback");
        assert_eq!(result["results"][0]["title"], "Storage decision");
        assert_eq!(result["reason"], "invalid_reply");
        assert_eq!(server.recorded().len(), 3);
    }
    let unused = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let offline = Ollama::new(
        MODEL.into(),
        unused.local_addr().unwrap().port(),
        Duration::from_secs(1),
    )
    .unwrap();
    drop(unused);
    let result = run(
        &mut vault,
        &offline,
        Task::Search {
            query: "unmatched".into(),
            ranking: Ranking::Hybrid,
            limit: 1,
        },
    );
    assert_eq!(result["status"], "fallback");
    assert_eq!(result["method"], "recent");
    assert_eq!(result["results"].as_array().unwrap().len(), 1);
}

#[test]
fn actual_cli_uses_stdin_and_ignores_proxy_environment() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("example.vault");
    let mut vault = Vault::create(&path, PASSPHRASE).unwrap();
    seed(&mut vault);
    drop(vault);
    let proxy = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    proxy.set_nonblocking(true).unwrap();
    let proxy_url = format!("http://{}", proxy.local_addr().unwrap());
    let server = Mock::new(vec![status(), tags(), generation()]);
    let invoke = |extra: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mnemos-local"));
        for name in [
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
            "all_proxy",
            "OLLAMA_HOST",
        ] {
            command.env(name, &proxy_url);
        }
        let mut child = command
            .env("NO_PROXY", "")
            .env("no_proxy", "")
            .args([
                "ask",
                "-",
                "--model",
                MODEL,
                "--port",
                &server.port.to_string(),
                "--passphrase-stdin",
                "--vault",
            ])
            .arg(&path)
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(
            child.stdin.take().unwrap(),
            "{PASSPHRASE}\nWhich storage engine?"
        )
        .unwrap();
        let out = child.wait_with_output().unwrap();
        for buf in [&out.stdout, &out.stderr] {
            assert!(!String::from_utf8_lossy(buf).contains(PASSPHRASE));
        }
        out
    };
    assert!(!invoke(&[]).status.success());
    let preview = invoke(&["--project", "1"]);
    assert!(preview.status.success());
    let report: Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(report["status"], "preview");
    let wrong = invoke(&["--project", "1", "--approve", "wrong"]);
    assert!(!wrong.status.success());
    assert!(wrong.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&wrong.stderr).contains("storage engine"));
    let result = invoke(&[
        "--project",
        "1",
        "--approve",
        report["approval"].as_str().unwrap(),
    ]);
    assert!(result.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["status"],
        "local_ai"
    );
    assert_eq!(server.recorded().len(), 3);
    assert_eq!(
        proxy.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
