use anyhow::Result;
use mnemos_core::Vault;
use mnemos_importers::CheckedZip;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};
use tempfile::tempdir;
use zip::{ZipWriter, write::SimpleFileOptions};

const PASS: &str = "fictional test phrase";
const MANIFEST: &str = "Mnemos-Backup/manifest.json";

fn seeded(dir: &Path) -> Result<Vault> {
    let mut vault = Vault::create(&dir.join("source.vault"), PASS)?;
    vault.execute(json!({"op":"project","name":"Madar","aliases":["مدار"]}))?;
    vault.execute(json!({"op":"project","name":"SecondProject"}))?;
    for (project, title, text, sensitive) in [
        (1, "Design", "LocalStorage sample بحث", false),
        (1, "RestrictedTitle", "PrivateCanary", true),
        (2, "Unrelated", "OtherProjectCanary", false),
    ] {
        vault.execute(json!({"op":"import","project":project,"title":title,"data":text,"sensitive":sensitive}))?;
    }
    for (name, data) in [
        ("=sum(1+1).txt", "TextAttachment"),
        ("copy.bin", "TextAttachment"),
        ("opaque.enc", "ProtectedCanary"),
    ] {
        let path = dir.join(name);
        fs::write(&path, data)?;
        vault.execute(json!({"op":"import_file","format":"file","project":1,"path":path}))?;
    }
    Ok(vault)
}

fn package(vault: &mut Vault, path: &Path, kind: &str) -> Result<CheckedZip> {
    let req = json!({"op":"portable","path":path,"project":1,"kind":kind});
    let result = vault.execute(req.clone())?;
    assert_eq!(result["bytes"], path.metadata()?.len());
    assert!(vault.execute(req).is_err());
    assert_eq!(
        vault.execute(json!({"op":"verify_portable","path":path}))?["ok"],
        true
    );
    CheckedZip::open(path)
}

fn contents(zip: &mut CheckedZip) -> Result<String> {
    let names: Vec<_> = zip.paths().map(str::to_owned).collect();
    let mut result = String::new();
    for path in names {
        result.push_str(std::str::from_utf8(&zip.read(&path, 1 << 20)?)?);
    }
    Ok(result)
}

fn manifest(zip: &mut CheckedZip) -> Result<Value> {
    Ok(serde_json::from_slice(&zip.read(MANIFEST, 1 << 20)?)?)
}

#[test]
fn full_export_restores_one_project_without_protected_payloads() -> Result<()> {
    let dir = tempdir()?;
    let base = dir.path();
    let mut source = seeded(base)?;
    let path = base.join("portable.zip");
    let mut zip = package(&mut source, &path, "full")?;
    for required in [
        "START-HERE.md",
        "All-Context.md",
        "Inventory.csv",
        "Personal-Memory.md",
        "Active-Projects.md",
        "User-Preferences.md",
        "Pending-Tasks.md",
        "Decisions.md",
        "Capabilities.md",
        "Missing.md",
        "Restoration-Prompt.txt",
        "Future-Migration-Prompt.txt",
        "References/Sources.json",
        "Technical-Documentation/Format.md",
        "Projects/1.md",
    ] {
        assert!(
            zip.paths()
                .any(|name| name == format!("Mnemos-Backup/{required}"))
        );
    }
    assert_eq!(zip.paths().filter(|p| p.contains("/Originals/")).count(), 1);
    assert_eq!(manifest(&mut zip)?["files"].as_array().unwrap().len(), 3);
    let text = contents(&mut zip)?;
    assert!(text.contains("PrivateCanary"));
    assert!(!text.contains("OtherProjectCanary"));
    assert!(!text.contains("ProtectedCanary"));
    let summary = zip.read("Mnemos-Backup/All-Context.md", 1 << 20)?;
    assert!(!std::str::from_utf8(&summary)?.contains("PrivateCanary"));
    let csv = zip.read("Mnemos-Backup/Inventory.csv", 1 << 20)?;
    for row in csv::Reader::from_reader(csv.as_slice()).records() {
        assert!(
            row?[1].starts_with('"'),
            "Spreadsheet cells must begin with a JSON quote"
        );
    }

    let mut destination = Vault::create(&base.join("destination.vault"), PASS)?;
    let restore = json!({"op":"import_portable","path":path});
    let report = destination.execute(restore.clone())?;
    assert_eq!(report["projects"], 1);
    assert_eq!(report["imported"], 2);
    assert_eq!(report["files"], 2);
    assert_eq!(report["omitted"], 1);
    let again = destination.execute(restore)?;
    assert_eq!(again["duplicates"], 4);
    assert_eq!(again["conflicts"], 0);
    let projects = destination.execute(json!({"op":"projects"}))?;
    assert_eq!(projects[0]["aliases"], json!(["مدار"]));
    assert_eq!(
        destination.execute(json!({"op":"search","query":"PrivateCanary"}))?[0]["sensitive"],
        true
    );
    assert_eq!(
        destination
            .execute(json!({"op":"search","query":"PrivateCanary","shareable_only":true}))?,
        json!([])
    );
    assert_eq!(
        destination.execute(json!({"op":"search","query":"بحث"}))?[0]["title"],
        "Design"
    );
    destination.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn context_only_has_no_originals_or_sensitive_labels() -> Result<()> {
    let dir = tempdir()?;
    let mut source = seeded(dir.path())?;
    let path = dir.path().join("context.zip");
    let mut zip = package(&mut source, &path, "context")?;
    let manifest = manifest(&mut zip)?;
    assert_eq!(manifest["conversations"], json!([]));
    assert_eq!(manifest["files"], json!([]));
    assert_eq!(manifest["projects"][0]["aliases"], json!([]));
    let text = contents(&mut zip)?;
    assert!(text.contains("LocalStorage"));
    for excluded in [
        "ProtectedCanary",
        "PrivateCanary",
        "opaque.enc",
        "RestrictedTitle",
        "OtherProjectCanary",
    ] {
        assert!(!text.contains(excluded));
    }
    let mut v = Vault::create(&dir.path().join("result.vault"), PASS)?;
    let r = v.execute(json!({"op":"import_portable","path":path}))?;
    assert_eq!(r["imported"], 1);
    let hit = v.execute(json!({"op":"search","query":"LocalStorage"}))?;
    assert_eq!(hit[0]["source"], "portable-context");
    assert_eq!(hit[0]["role"], "unknown");
    Ok(())
}

#[test]
fn lightweight_reconstruction_checks_selected_files_without_recursing() -> Result<()> {
    let dir = tempdir()?;
    let base = dir.path();
    let mut source = seeded(base)?;
    let path = base.join("light.zip");
    let zip = package(&mut source, &path, "lightweight")?;
    assert!(!zip.paths().any(|p| p.contains("/Originals/")));
    let selected = base.join("selected");
    let nested = selected.join("nested");
    fs::create_dir_all(&nested)?;
    fs::write(selected.join("copy.bin"), "FakeAttachment")?;
    fs::write(nested.join("copy.bin"), "TextAttachment")?;
    fs::write(selected.join("opaque.enc"), "ProtectedCanary")?;
    let mut v = Vault::create(&base.join("result.vault"), PASS)?;
    let report = v.execute(json!({"op":"import_portable","path":path}))?;
    assert_eq!(report["omitted"], 3);
    assert_eq!(report["files"], 0);
    let request = json!({"op":"reconstruct","path":path,"directories":[selected]});
    let report = v.execute(request.clone())?;
    assert_eq!(report["matched"], 0);
    #[cfg(unix)]
    {
        let link = selected.join("=sum(1+1).txt");
        std::os::unix::fs::symlink(nested.join("copy.bin"), &link)?;
        assert_eq!(v.execute(request.clone())?["matched"], 0);
    }
    fs::write(selected.join("copy.bin"), "TextAttachment")?;
    let report = v.execute(request)?;
    assert_eq!(report["matched"], 2);
    assert_eq!(report["files"], 2);
    assert_eq!(report["omitted"], 1);
    v.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn additive_merge_preserves_aliases_and_different_versions() -> Result<()> {
    let dir = tempdir()?;
    let mut source = seeded(dir.path())?;
    let path = dir.path().join("delta.zip");
    package(&mut source, &path, "full")?;
    let mut dest = Vault::create(&dir.path().join("destination.vault"), PASS)?;
    dest.execute(json!({"op":"project","name":"Madar","aliases":["LocalAlias"]}))?;
    dest.execute(json!({"op":"import","project":1,"title":"Design","data":"PreviousRevision"}))?;
    let conflict = dir.path().join("copy.bin");
    fs::write(&conflict, "PreviousBinary")?;
    dest.execute(json!({"op":"import_file","format":"file","project":1,"path":conflict}))?;
    let report = dest.execute(json!({"op":"import_portable","path":path}))?;
    assert_eq!(report["conflicts"], 3);
    assert_eq!(
        dest.execute(json!({"op":"projects"}))?[0]["aliases"],
        json!(["LocalAlias"])
    );
    assert_eq!(dest.execute(json!({"op":"stats"}))?["files"], 3);
    for q in ["PreviousRevision", "LocalStorage"] {
        assert_eq!(
            dest.execute(json!({"op":"search","query":q}))?[0]["title"],
            "Design"
        );
    }
    Ok(())
}

fn rewrite(
    source: &Path,
    target: &Path,
    transform: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>,
) -> Result<()> {
    let mut zip = CheckedZip::open(source)?;
    let mut output = ZipWriter::new(File::create_new(target)?);
    let paths: Vec<_> = zip.paths().map(str::to_owned).collect();
    for name in paths {
        let bytes = zip.read(&name, 1 << 20)?;
        if let Some(data) = transform(&name, bytes) {
            output.start_file(name, SimpleFileOptions::default())?;
            output.write_all(&data)?;
        }
    }
    output.finish()?;
    Ok(())
}

#[test]
fn corruption_and_wrong_version_fail_before_restoration() -> Result<()> {
    let dir = tempdir()?;
    let mut source = seeded(dir.path())?;
    let path = dir.path().join("full.zip");
    package(&mut source, &path, "full")?;
    let mut dest = Vault::create(&dir.path().join("target.vault"), PASS)?;
    for case in 0..4 {
        let bad = dir.path().join(format!("bad-{case}.zip"));
        rewrite(&path, &bad, |name, data| match case {
            0 if name.ends_with("Missing.md") => None,
            1 if name.ends_with("START-HERE.md") => Some(b"Altered document".to_vec()),
            2 if name == MANIFEST => {
                let mut value: Value = serde_json::from_slice(&data).unwrap();
                value["version"] = json!(999);
                Some(serde_json::to_vec(&value).unwrap())
            }
            3 if name == MANIFEST => {
                let mut value: Value = serde_json::from_slice(&data).unwrap();
                value["conversations"][0]["project"] = json!(999);
                Some(serde_json::to_vec(&value).unwrap())
            }
            _ => Some(data),
        })?;
        assert!(
            dest.execute(json!({"op":"verify_portable","path":bad}))
                .is_err()
        );
        assert!(
            dest.execute(json!({"op":"import_portable","path":bad}))
                .is_err()
        );
        assert_eq!(dest.execute(json!({"op":"stats"}))?["projects"], 0);
    }
    let mut private = Vault::incognito()?;
    let blocked = dir.path().join("blocked.zip");
    assert!(
        private
            .execute(json!({"op":"portable","path":blocked,"kind":"full"}))
            .is_err()
    );
    assert!(!blocked.exists());
    assert!(
        source
            .execute(json!({"op":"portable","path":blocked,"kind":"full","project":999}))
            .is_err()
    );
    assert!(!blocked.exists());
    Ok(())
}

#[test]
fn incremental_retains_new_rows_and_never_resurrects_absent_ones() -> Result<()> {
    let dir = tempdir()?;
    let folder = dir.path();
    let mut source = seeded(folder)?;
    let base = folder.join("base.zip");
    let other = folder.join("other.zip");
    let path = folder.join("incremental.zip");
    package(&mut source, &base, "full")?;
    source.execute(json!({"op":"forget","conversation":2}))?;
    source
        .execute(json!({"op":"import","title":"New discussion","project":1,"data":"RecentNote"}))?;
    package(&mut source, &other, "full")?;
    source.execute(json!({"op":"incremental","path":path,"base":base,"project":1}))?;
    let mut zip = CheckedZip::open(&path)?;
    assert!(!zip.paths().any(|s| s.contains("/Originals/")));
    assert_eq!(
        zip.paths()
            .filter(|s| s.contains("/Conversations/"))
            .count(),
        1
    );
    let catalog = manifest(&mut zip)?;
    assert_eq!(catalog["base_manifest_sha256"].as_str().unwrap().len(), 64);
    let info = source.execute(json!({"op":"verify_incremental","path":path,"base":base}))?;
    assert_eq!(info["reused"], 2);
    assert_eq!(info["incremental"], true);
    assert!(
        source
            .execute(json!({"op":"verify_portable","path":path}))
            .is_err()
    );
    assert!(
        source
            .execute(json!({"op":"verify_incremental","path":path,"base":other}))
            .is_err()
    );
    assert!(
        source
            .execute(json!({"op":"incremental","path":folder.join("chain.zip"),"base":path}))
            .is_err()
    );
    let mut dest = Vault::create(&folder.join("restored.vault"), PASS)?;
    assert!(
        dest.execute(json!({"op":"import_incremental","path":path,"base":other}))
            .is_err()
    );
    assert_eq!(dest.execute(json!({"op":"stats"}))?["projects"], 0);
    let result = dest.execute(json!({"op":"import_incremental","path":path,"base":base}))?;
    assert_eq!(result["files"], 2);
    assert_eq!(result["imported"], 2);
    for query in ["RecentNote", "LocalStorage", "TextAttachment"] {
        assert!(
            !dest
                .execute(json!({"op":"search","query":query}))?
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(
        dest.execute(json!({"op":"search","query":"PrivateCanary"}))?,
        json!([])
    );
    dest.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn split_reassembles_exact_bytes_and_detects_truncation_or_missing_parts() -> Result<()> {
    let dir = tempdir()?;
    let folder = dir.path();
    let mut vault = seeded(folder)?;
    let large = folder.join("large.bin");
    fs::write(&large, vec![0xa5; 2 << 20])?;
    vault.execute(json!({"op":"import_file","project":1,"format":"file","path":large}))?;
    let original = folder.join("full.zip");
    let parts = folder.join("volumes");
    let output = folder.join("recovered.zip");
    package(&mut vault, &original, "full")?;
    for size in [0, 129] {
        assert!(
            vault
                .execute(
                    json!({"op":"split_portable","path":original,"directory":parts,"part_mib":size})
                )
                .is_err()
        );
        assert!(!parts.exists());
    }
    let split = json!({"op":"split_portable","path":original,"directory":parts,"part_mib":1});
    assert_eq!(vault.execute(split.clone())?["parts"], 3);
    assert!(vault.execute(split).is_err());
    let join = json!({"op":"join_portable","directory":parts,"path":output});
    let second = parts.join("part-0002.bin");
    let expected = fs::read(&second)?;
    fs::write(&second, b"truncated")?;
    assert!(vault.execute(join.clone()).is_err());
    assert!(!output.exists());
    let mut changed = expected.clone();
    changed[100] ^= 1;
    fs::write(&second, &changed)?;
    assert!(vault.execute(join.clone()).is_err());
    assert!(!output.exists());
    fs::remove_file(&second)?;
    assert!(vault.execute(join.clone()).is_err());
    assert!(!output.exists());
    fs::write(&second, &expected)?;
    vault.execute(join.clone())?;
    assert_eq!(fs::read(&output)?, fs::read(&original)?);
    assert!(vault.execute(join).is_err());
    Ok(())
}
