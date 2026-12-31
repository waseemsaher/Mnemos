//! Offline tests for the approval boundary, independent of the HTTP fixture.
use mnemos_core::Vault;
use mnemos_providers::{
    Approved, Capability, Context, Embeddings, Failure, LocalProvider, Plan, ProviderResult,
    Ranking, Task, TextGeneration, Transfer,
};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Fixture {
    probes: Cell<usize>,
    sends: Cell<usize>,
    offline: bool,
    on_probe: Option<Box<dyn Fn()>>,
    on_send: Option<Box<dyn Fn()>>,
    sent: RefCell<Option<Value>>,
}

impl LocalProvider for Fixture {
    fn preflight(&self, _: Capability) -> ProviderResult<()> {
        self.probes.set(self.probes.get() + 1);
        if let Some(apply) = &self.on_probe {
            apply();
        }
        if self.offline {
            Err(Failure::Unavailable)
        } else {
            Ok(())
        }
    }
}

impl TextGeneration for Fixture {
    fn generation_request(&self, instructions: &str, prompt: &str) -> Transfer {
        Transfer {
            target: "fictional".into(),
            body: json!({"system":instructions,"prompt":prompt}),
        }
    }
    fn generate(&self, approved: Approved<'_>) -> ProviderResult<String> {
        self.sends.set(self.sends.get() + 1);
        self.sent.replace(Some(approved.transfer().body.clone()));
        if let Some(apply) = &self.on_send {
            apply();
        }
        Ok("Fictional output".into())
    }
}

impl Embeddings for Fixture {
    fn embedding_request(&self, inputs: &[&str]) -> Transfer {
        Transfer {
            target: "fixture".into(),
            body: json!({"input":inputs}),
        }
    }
    fn embed(&self, _: Approved<'_>) -> ProviderResult<Vec<Vec<f32>>> {
        panic!("unavailable provider must never receive inputs")
    }
}

fn seed(vault: &mut Vault) {
    vault
        .execute(json!({"op":"project","name":"Madar"}))
        .unwrap();
    for (sensitive, title) in [(false, "Map"), (true, "Hidden")] {
        vault
            .execute(json!({"op":"import","project":1,"title":title,
            "data":format!("SQLite {title}"),"sensitive":sensitive}))
            .unwrap();
    }
}

fn summary() -> Task {
    Task::Summarize(Context {
        budget: 500,
        query: None,
        conversation: None,
    })
}

#[test]
fn only_the_current_profile_and_exact_preview_authorize_a_call() {
    let mut vault = Vault::incognito().unwrap();
    seed(&mut vault);
    let fixture = Fixture::default();
    let plan = Plan::prepare(&mut vault, 1, summary(), &fixture).unwrap();
    let original = plan.preview();
    assert!(!original.to_string().contains("Hidden"));
    assert_eq!(original["profile"], "standard");
    assert_eq!(fixture.probes.get(), 0);
    let old_code = original["approval"].as_str().unwrap();
    vault
        .execute(json!({"op":"privacy","mode":"local_only"}))
        .unwrap();
    assert!(plan.run_approved(&mut vault, old_code).is_err());
    let replacement = Plan::prepare(&mut vault, 1, summary(), &fixture).unwrap();
    let current = replacement.preview();
    assert_eq!(current["post"], original["post"]);
    assert_eq!(current["profile"], "local_only");
    assert_ne!(current["approval"], original["approval"]);
    assert!(replacement.run_approved(&mut vault, old_code).is_err());
    assert_eq!((fixture.probes.get(), fixture.sends.get()), (0, 0));
    let plan = Plan::prepare(&mut vault, 1, summary(), &fixture).unwrap();
    let result = plan
        .run_approved(&mut vault, current["approval"].as_str().unwrap())
        .unwrap();
    assert_eq!(result["generated"], "Fictional output");
    assert_eq!((fixture.probes.get(), fixture.sends.get()), (1, 1));
    assert_eq!(
        fixture.sent.borrow().as_ref().unwrap(),
        &current["post"]["body"]
    );
}

#[test]
fn changing_privacy_during_preflight_prevents_transfer_and_revocation_suppresses_output() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.vault");
    let mut vault = Vault::create(&path, "synthetic profile test").unwrap();
    seed(&mut vault);
    for during_preflight in [true, false] {
        let path = path.clone();
        let change = move |op| {
            Vault::open(&path, "synthetic profile test")
                .unwrap()
                .execute(op)
                .unwrap()
        };
        let fixture = if during_preflight {
            Fixture {
                on_probe: Some(Box::new(move || {
                    change(json!({"op":"privacy","mode":"private_cloud"}));
                })),
                ..Fixture::default()
            }
        } else {
            Fixture {
                on_send: Some(Box::new(move || {
                    change(json!({"op":"permit","project":1,"client":"local-ai","access":"deny"}));
                })),
                ..Fixture::default()
            }
        };
        let plan = Plan::prepare(&mut vault, 1, summary(), &fixture).unwrap();
        let preview = plan.preview();
        let failure = plan
            .run_approved(&mut vault, preview["approval"].as_str().unwrap())
            .unwrap_err();
        assert!(!failure.to_string().contains("Fictional output"));
        assert_eq!(fixture.probes.get(), 1);
        assert_eq!(fixture.sends.get(), usize::from(!during_preflight));
    }
}

#[test]
fn unavailable_provider_keeps_only_eligible_local_results() {
    let mut vault = Vault::incognito().unwrap();
    seed(&mut vault);
    let fixture = Fixture {
        offline: true,
        ..Fixture::default()
    };
    let search = Task::Search {
        query: "SQLite".into(),
        ranking: Ranking::Hybrid,
        limit: 3,
    };
    for (task, method) in [(summary(), "extractive"), (search, "keyword")] {
        let plan = Plan::prepare(&mut vault, 1, task, &fixture).unwrap();
        let preview = plan.preview();
        let result = plan
            .run_approved(&mut vault, preview["approval"].as_str().unwrap())
            .unwrap();
        assert_eq!(result["status"], "fallback");
        assert_eq!(result["method"], method);
        assert!(result.to_string().contains("SQLite"));
        assert!(!result.to_string().contains("Hidden"));
    }
    assert_eq!((fixture.probes.get(), fixture.sends.get()), (2, 0));
}
