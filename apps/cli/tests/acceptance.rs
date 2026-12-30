use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn call(vault: &Path, args: &[&str]) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mnemos"))
        .arg("--vault")
        .arg(vault)
        .arg("--passphrase-stdin")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"Synthetic test phrase only\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}: {}",
        args[0],
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn local_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("alpha");
    let backup = dir.path().join("snapshot");
    let restored = dir.path().join("beta");
    let input = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/madar.json");
    let run = |args: &[&str]| call(&source, args);
    assert_eq!(run(&["init"])["messages"], 0);
    assert_eq!(run(&["project", "Madar", "--alias", "مدار"])["id"], 1);
    assert_eq!(run(&["import", "--project", "1", input])["imported"], 2);
    let hits = run(&["search", "اختبار"]);
    assert_eq!(hits[0]["project"], 1);
    assert_eq!(run(&["search", "SQLite"])[0]["title"], "Offline design");
    run(&["backup", backup.to_str().unwrap()]);
    assert_eq!(
        call(&restored, &["restore", backup.to_str().unwrap()])["messages"],
        3
    );
    assert_eq!(call(&restored, &["search", "اختبار"]), hits);
    assert_eq!(call(&restored, &["verify"]), json!({"ok":true}));
    for args in [["forget", "1"], ["forget-file", "1"], ["export", "file"]] {
        let rejected = Command::new(env!("CARGO_BIN_EXE_mnemos"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(rejected.status.code(), Some(2));
    }
    assert!(fs::metadata(&backup).unwrap().len() > 0);
}
