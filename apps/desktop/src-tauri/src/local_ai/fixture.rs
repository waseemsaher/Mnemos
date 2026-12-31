//! Test-only local provider. Construct real request payloads, then use pure
//! in-process responses. Tests never contact an installed local service.
use super::*;
use crate::session::Choice;
use std::cell::Cell;
thread_local! {static CALLS:Cell<u32>=const { Cell::new(0) };}

pub(super) struct Double {
    pub(super) shape: Ollama,
    pub(super) offline: bool,
}

impl TextGeneration for Double {
    fn generation_request(&self, instructions: &str, prompt: &str) -> Transfer {
        self.shape.generation_request(instructions, prompt)
    }
    fn generate(&self, _: Approved<'_>) -> ProviderResult<String> {
        CALLS.set(CALLS.get() + 1);
        Ok("Demo output [1] <b>untrusted</b>".to_string())
    }
}
impl Embeddings for Double {
    fn embedding_request(&self, inputs: &[&str]) -> Transfer {
        self.shape.embedding_request(inputs)
    }
    fn embed(&self, approved: Approved<'_>) -> ProviderResult<Vec<Vec<f32>>> {
        CALLS.set(CALLS.get() + 1);
        let inputs = approved.transfer().body["input"].as_array().unwrap().len();
        Ok(vec![vec![1.0, 0.0]; inputs])
    }
}
impl LocalProvider for Double {
    fn preflight(&self, _: Capability) -> ProviderResult<()> {
        CALLS.set(CALLS.get() + 1);
        if self.offline {
            Err(Failure::Unavailable)
        } else {
            Ok(())
        }
    }
}

fn no_prompt(_: Confirmation<'_>) -> bool {
    panic!("unexpected dialog")
}

fn setup() -> (Hub, u64, tempfile::TempDir) {
    CALLS.set(0);
    let dir = tempfile::tempdir().unwrap();
    let hub = Hub::default();
    let id = hub
        .choose(Choice::New(dir.path().join("sample.vault")))
        .unwrap()
        .id;
    hub.unlock(id, "synthetic testing phrase", 1).unwrap();
    hub.with_session(id,|vault,_|{
        vault.execute(json!({"op":"project","name":"Garden"})).unwrap();
        vault.execute(json!({"op":"import","project":1,"title":"Plan","data":"Check soil moisture every week."})).unwrap();
        Ok(())
    }).unwrap();
    (hub, id, dir)
}

fn preview() -> Value {
    json!({"op":"preview","input":{"model":"demo:instruct","project":1,"task":{"kind":"summarize","budget":250}}})
}
fn ready(hub: &Hub, id: u64) -> Value {
    dispatch(hub, id, json!({"op":"configure","mode":"full"}), no_prompt).unwrap();
    let mut request = preview();
    let plan = dispatch(hub, id, request.clone(), no_prompt).unwrap();
    assert_eq!(
        plan["post"]["target"],
        "http://127.0.0.1:11434/api/generate"
    );
    assert!(
        plan["post"]["body"]["prompt"]
            .as_str()
            .unwrap()
            .contains("moisture")
    );
    assert_eq!(
        plan["wire"].as_str().unwrap().as_bytes(),
        serde_json::to_vec(&plan["post"]["body"]).unwrap()
    );
    request["op"] = json!("run");
    request["review"] = json!({"approval":plan["approval"],"profile":plan["profile"],"mode":plan["mode"],"arabic":false});
    request
}

#[test]
fn no_probe_or_model_in_temporary_or_unconfigured_sessions() {
    let hub = Hub::default();
    let id = hub.choose(Choice::Incognito).unwrap().id;
    hub.unlock(id, "", 1).unwrap();
    let detect = json!({"op":"detect","gpu":true,"runtimes":true});
    assert_eq!(dispatch(&hub, id, detect, no_prompt), Err("disabled"));
    let (hub, id, _dir) = setup();
    assert_eq!(dispatch(&hub, id, preview(), no_prompt), Err("disabled"));
    hub.computing(id, Some(Mode::Hybrid)).unwrap();
    assert_eq!(dispatch(&hub, id, preview(), no_prompt), Err("disabled"));
    let mut invalid = preview();
    invalid["input"]["target"] = json!("https://invalid.example");
    assert_eq!(dispatch(&hub, id, invalid, no_prompt), Err("invalid"));
    assert_eq!(CALLS.get(), 0);
}

#[test]
fn denied_changed_and_cancelled_previews_have_no_runtime_calls() {
    let (hub, id, _dir) = setup();
    let run = ready(&hub, id);
    let mut different = run.clone();
    different["input"]["model"] = json!("another:local");
    assert_eq!(dispatch(&hub, id, different, no_prompt), Err("stale"));
    let cancelled = dispatch(&hub, id, run.clone(), |confirmation| {
        let (message, _, _) = confirmation.labels();
        assert!(message.contains("127.0.0.1:11434"));
        assert!(!message.contains("moisture"));
        false
    })
    .unwrap();
    assert!(cancelled.is_null());
    let revoked = dispatch(&hub, id, run, |_| {
        hub.with_session(id, |vault, _| {
            vault
                .execute(json!({"op":"permit","project":1,"client":"local-ai","access":"deny"}))
                .unwrap();
            Ok(())
        })
        .unwrap();
        true
    });
    assert_eq!(revoked, Err("stale"));
    assert_eq!(CALLS.get(), 0);
}

#[test]
fn lock_while_native_confirmation_is_open_prevents_the_transfer() {
    let (hub, id, _dir) = setup();
    let run = ready(&hub, id);
    let outcome = dispatch(&hub, id, run, |_| {
        hub.lock(id).unwrap();
        true
    });
    assert_eq!(outcome, Err("locked"));
    assert_eq!(CALLS.get(), 0);
}

#[test]
fn explicit_approval_runs_exactly_one_preflight_and_generation() {
    let (hub, id, _dir) = setup();
    let run = ready(&hub, id);
    assert_eq!(CALLS.get(), 0);
    let outcome = dispatch(&hub, id, run, |_| true).unwrap();
    assert_eq!(outcome["status"], "local_ai");
    assert_eq!(CALLS.get(), 2);
    hub.with_session(id, |vault, _| {
        assert_eq!(vault.execute(json!({"op":"stats"})).unwrap()["messages"], 1);
        Ok(())
    })
    .unwrap();
}
