//! Playwright integration harness, compiled only in the Rust test binary.
//! The webview exercises the same core and allowlists with native file choices
//! substituted by deterministic files inside one newly allocated test directory.
use super::*;
use serde_json::json;
use std::{
    fs,
    io::{self, BufRead, Write},
    path::Path,
};

fn run(hub: &Hub, dir: &Path, input: Value) -> Reply<Value> {
    let args = &input["args"];
    let id = args["id"].as_u64().unwrap_or_default();
    let primary = dir.join("first.vault");
    let snapshot = dir.join("backup.vault");
    let picked = dir.join("itinerary.md");
    match input["cmd"].as_str() {
        Some("startup") => {
            hub.reset()?;
            Ok(json!({
                "default_exists": primary.exists(),
                "preferences": preferences::read(dir).unwrap_or_default(),
            }))
        }
        Some("choose") => {
            let kind: Selection =
                serde_json::from_value(args["kind"].clone()).map_err(|_| "invalid")?;
            let choice = match kind {
                Selection::OpenDefault => Choice::Open(primary),
                Selection::NewDefault => Choice::New(primary),
                Selection::Open => Choice::Open(dir.join("second.vault")),
                Selection::New => Choice::New(dir.join("second.vault")),
                Selection::Restore => Choice::Restore {
                    from: snapshot,
                    to: dir.join("recovered.vault"),
                },
                Selection::Incognito => Choice::Incognito,
            };
            Ok(json!(hub.choose(choice)?))
        }
        Some("unlock") => Ok(json!(hub.unlock(
            args["selection"].as_u64().ok_or("invalid")?,
            args["phrase"].as_str().ok_or("invalid")?,
            args["minutes"].as_u64().ok_or("invalid")? as u8,
        )?)),
        Some("operate") => {
            let operation = Request::validate(args["request"].clone())?;
            hub.with_session(id, |vault, _| {
                vault.execute(operation).map_err(|_| "operation")
            })
        }
        Some("transfer") => {
            let selected = Transfer::validate(args["request"].clone())?;
            hub.with_session(id, |vault, incognito| {
                selected.permitted(incognito)?;
                let request = selected
                    .collect(|prompt| {
                        use Prompt::*;
                        Ok(Some(match prompt {
                            Backup => snapshot.clone(),
                            Json => dir.join("transcripts.json"),
                            Extract => dir.join("copy.txt"),
                            Import => {
                                fs::write(
                                    &picked,
                                    "Offline itinerary for the mountain observatory.",
                                )
                                .unwrap();
                                picked.clone()
                            }
                            Package | Base | SavePackage => dir.join("package.zip"),
                            Delta | SaveDelta => dir.join("incremental.zip"),
                            OriginalsFolder | SaveVolumes => dir.to_owned(),
                            VolumesFolder => dir.join("Mnemos-Volumes"),
                            SaveJoined => dir.join("joined.zip"),
                        }))
                    })?
                    .ok_or("transfer")?;
                vault.execute(request).map_err(|_| "transfer")
            })
        }
        #[cfg(feature = "local-ai")]
        Some("local") => local_ai::dispatch(hub, id, args["request"].clone(), |review| {
            review.model != "demo:decline"
        }),
        Some("activity") => {
            hub.activity(id, args["minutes"].as_u64().ok_or("invalid")? as u8)?;
            Ok(Value::Null)
        }
        Some("save_preferences") => {
            let prefs =
                serde_json::from_value(args["preferences"].clone()).map_err(|_| "invalid")?;
            hub.with_session(id, |_, incognito| {
                if incognito {
                    return Err("incognito");
                }
                preferences::save(dir, prefs)?;
                Ok(Value::Null)
            })
        }
        Some("lock") => {
            hub.lock(id)?;
            Ok(Value::Null)
        }
        _ => Err("invalid"),
    }
}

#[test]
#[ignore = "stdin fixture used by npm test"]
fn browser_bridge() {
    // Reconstruction deliberately excludes hidden and protected folder names.
    let root = tempfile::Builder::new()
        .prefix("mnemos-renderer-")
        .tempdir()
        .unwrap();
    let hub = Hub::default();
    let mut out = io::stdout().lock();
    for request in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&request.unwrap()).unwrap();
        let result = run(&hub, root.path(), input);
        writeln!(out, "MNEMOS_TEST {}", json!(result)).unwrap();
        out.flush().unwrap();
    }
}
