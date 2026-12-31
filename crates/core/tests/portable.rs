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

fn claim(kind: &str, status: &str, content: &str, source: Option<i64>) -> Value {
    json!({"op":"remember","project":1,"source_conversation":source,"kind":kind,"status":status,
        "content":content,"pinned":true,"confidence":87,"sensitive":false,"tags":["SearchNotes"]})
}

#[test]
fn typed_memory_restoration_remaps_links_and_keeps_history_out_of_handoffs() -> Result<()> {
    let dir = tempdir()?;
    let folder = dir.path();
    let mut source = seeded(folder)?;
    let id = source.execute(claim("decision", "suggested", "FirstDraft", Some(1)))?["id"]
        .as_i64()
        .unwrap();
    let mut revision = claim("decision", "decided", "Draft", None);
    let body = revision.as_object_mut().unwrap();
    body.remove("project");
    body.remove("source_conversation");
    revision["op"] = json!("revise");
    revision["id"] = json!(id);
    for n in 1..=22 {
        revision["version"] = json!(n);
        revision["content"] = json!(if n == 22 {
            "ChosenDecision".to_owned()
        } else {
            format!("EarlierRevision{n}")
        });
        source.execute(revision.clone())?;
    }
    source.execute(claim("identity", "confirmed", "ApprovedIdentity", None))?;
    source.execute(claim("preference", "confirmed", "ApprovedChoice", None))?;
    source.execute(claim("working", "question", "OpenQuestion", None))?;
    source.execute(claim("preference", "suggested", "ModelSuggestion", None))?;
    source.execute(claim("preference", "stated", "RestrictedOrigin", Some(2)))?;
    let mut expired = claim("decision", "decided", "ExpiredClaim", None);
    expired["expires"] = json!(86400);
    source.execute(expired)?;
    let path = folder.join("memory.zip");
    let mut zip = package(&mut source, &path, "full")?;
    let metadata = manifest(&mut zip)?;
    assert_eq!(metadata["version"], 2);
    assert_eq!(metadata["conversations"].as_array().unwrap().len(), 2);
    assert_eq!(metadata["memories"].as_array().unwrap().len(), 7);
    for (page, expected) in [
        ("Personal-Memory.md", "ApprovedIdentity"),
        ("User-Preferences.md", "ApprovedChoice"),
        ("Decisions.md", "ChosenDecision"),
        ("Pending-Tasks.md", "OpenQuestion"),
    ] {
        let bytes = zip.read(&format!("Mnemos-Backup/{page}"), 1 << 20)?;
        let page = std::str::from_utf8(&bytes)?;
        assert!(page.contains(expected));
        for hidden in [
            "EarlierRevision",
            "ModelSuggestion",
            "ExpiredClaim",
            "RestrictedOrigin",
        ] {
            assert!(!page.contains(hidden));
        }
    }
    let mut handoff = package(&mut source, &folder.join("handoff.zip"), "context")?;
    let text = contents(&mut handoff)?;
    assert!(text.contains("ChosenDecision"));
    for hidden in [
        "EarlierRevision",
        "ModelSuggestion",
        "ExpiredClaim",
        "RestrictedOrigin",
    ] {
        assert!(!text.contains(hidden));
    }
    let mut dest = Vault::create(&folder.join("fresh.vault"), PASS)?;
    dest.execute(json!({"op":"project","name":"Unrelated"}))?;
    dest.execute(
        json!({"op":"import","project":1,"title":"Separate","data":"Outside the package"}),
    )?;
    let request = json!({"op":"import_portable","path":path});
    let result = dest.execute(request.clone())?;
    assert_eq!(result["memories"], 7);
    assert_eq!(dest.execute(request)?["memories"], 0);
    let origin =
        dest.execute(json!({"op":"search","query":"LocalStorage"}))?[0]["conversation"].clone();
    assert_ne!(origin, 1);
    let records = dest.execute(json!({"op":"memories","project":2}))?;
    let records = records.as_array().unwrap();
    assert!(records.iter().all(|m| m["sensitive"] == true));
    assert!(records.iter().any(|m| m["expires"] == 86400));
    let choice = records
        .iter()
        .find(|m| m["content"] == "ChosenDecision")
        .unwrap();
    assert_eq!(choice["status"], "decided");
    assert_eq!(choice["version"], 23);
    assert_eq!(choice["confidence"], 87);
    assert_eq!(choice["tags"], json!(["SearchNotes"]));
    assert_eq!(choice["source_conversation"], origin);
    let old = dest.execute(json!({"op":"memory_history","id":choice["id"]}))?;
    let old = old.as_array().unwrap();
    assert_eq!(old.len(), 20);
    assert_eq!(old.last().unwrap()["version"], 3);
    assert!(old.iter().all(|r| r["sensitive"] == true
        && r["source_conversation"] == origin
        && r["project"] == 2));
    assert_eq!(
        dest.execute(json!({"op":"search","query":"EarlierRevision"}))?,
        json!([])
    );
    assert_eq!(
        dest.execute(json!({"op":"search","query":"ChosenDecision","shareable_only":true}))?,
        json!([])
    );
    dest.execute(json!({"op":"forget","conversation":origin}))?;
    assert!(
        dest.execute(json!({"op":"memory","id":choice["id"]}))
            .is_err()
    );
    dest.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn lightweight_file_claim_waits_for_its_source() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    let mut source = seeded(root)?;
    let file_id =
        source.execute(json!({"op":"search","query":"TextAttachment"}))?[0]["conversation"]
            .as_i64()
            .unwrap();
    source.execute(claim("file", "stated", "SourceDependent", Some(file_id)))?;
    let path = root.join("without-originals.zip");
    package(&mut source, &path, "lightweight")?;
    let mut dest = Vault::create(&root.join("recovered.vault"), PASS)?;
    let result = dest.execute(json!({"op":"import_portable","path":path}))?;
    assert_eq!(result["memories"], 0);
    assert_eq!(result["deferred_memories"], 1);
    let selected = root.join("selected");
    fs::create_dir(&selected)?;
    fs::write(selected.join("copy.bin"), "TextAttachment")?;
    let report = dest.execute(json!({"op":"reconstruct","path":path,"directories":[selected]}))?;
    assert_eq!(report["memories"], 1);
    assert_eq!(report["deferred_memories"], 0);
    let link = dest.execute(json!({"op":"memories"}))?[0]["source_conversation"].clone();
    let source = dest.execute(json!({"op":"conversation","conversation":link}))?;
    assert!(source["file_id"].is_number());
    dest.execute(json!({"op":"forget_file","file":source["file_id"]}))?;
    assert_eq!(dest.execute(json!({"op":"memories"}))?, json!([]));
    Ok(())
}

#[test]
fn portable_schema_one_still_restores_and_cycles_are_rejected() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    let mut source = seeded(root)?;
    let full = root.join("full.zip");
    package(&mut source, &full, "full")?;
    let legacy = root.join("schema1.zip");
    rewrite(&full, &legacy, |name, data| {
        if name != MANIFEST {
            return Some(data);
        }
        let mut manifest: Value = serde_json::from_slice(&data).unwrap();
        manifest["version"] = json!(1);
        manifest.as_object_mut().unwrap().remove("memories");
        for f in manifest["files"].as_array_mut().unwrap() {
            f.as_object_mut().unwrap().remove("index_conversation");
        }
        Some(serde_json::to_vec(&manifest).unwrap())
    })?;
    let mut dest = Vault::create(&root.join("fresh.vault"), PASS)?;
    let r = dest.execute(json!({"op":"import_portable","path":legacy}))?;
    assert_eq!(r["files"], 2);
    assert_eq!(r["imported"], 2);

    source.execute(claim("decision", "decided", "Example", Some(1)))?;
    let claims = root.join("claims.zip");
    package(&mut source, &claims, "full")?;
    let bad = root.join("bad.zip");
    rewrite(&claims, &bad, |name, data| {
        if name != MANIFEST {
            return Some(data);
        }
        let mut manifest: Value = serde_json::from_slice(&data).unwrap();
        manifest["memories"][0]["source_conversation"] = manifest["memories"][0]["id"].clone();
        Some(serde_json::to_vec(&manifest).unwrap())
    })?;
    assert!(
        dest.execute(json!({"op":"import_portable","path":bad}))
            .is_err()
    );
    assert_eq!(dest.execute(json!({"op":"memories"}))?, json!([]));
    Ok(())
}

#[test]
fn migration_never_inherits_sharing_permissions() -> Result<()> {
    let d = tempdir()?;
    let folder = d.path().join("synthetic-documents");
    fs::create_dir(&folder)?;
    let root = folder.as_path();
    let mut source = seeded(root)?;
    let full = root.join("full.zip");
    let light = root.join("light.zip");
    let diff = root.join("inc.zip");
    package(&mut source, &full, "full")?;
    package(&mut source, &light, "lightweight")?;
    source.execute(json!({"op":"incremental","base":full,"path":diff,"project":1}))?;
    for (i, request) in [
        json!({"op":"import_portable","path":full}),
        json!({"op":"import_portable","path":light}),
        json!({"op":"import_incremental","path":diff,"base":full}),
        json!({"op":"reconstruct","path":light,"directories":[root]}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut dest = Vault::create(&root.join(format!("next-{i}")), PASS)?;
        dest.execute(json!({"op":"project","name":"Madar"}))?;
        dest.execute(
            json!({"op":"permit","project":1,"access":"read","client":"mcp:fiction","minutes":5}),
        )?;
        if i > 0 {
            dest.execute(json!({"op":"privacy","mode":"private_cloud"}))?;
        }
        dest.execute(request)?;
        let local = dest.execute(json!({"op":"search","project":1}))?;
        assert_eq!(local.as_array().unwrap().len(), if i == 1 { 2 } else { 3 });
        assert!(
            local
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["sensitive"] == true)
        );
        for client in ["browser", "local-ai", "mcp:fiction"] {
            assert_eq!(
                dest.execute_as(client, json!({"op":"search","project":1}))?,
                json!([])
            );
            assert_eq!(
                dest.execute_as(client, json!({"op":"context","project":1}))?["text"],
                ""
            );
        }
    }
    Ok(())
}

#[test]
fn sensitive_binary_and_large_text_keep_flags_in_portable_inventory() -> Result<()> {
    let d = tempdir()?;
    let root = d.path();
    let mut src = Vault::create(&root.join("files.vault"), PASS)?;
    src.execute(json!({"op":"project","name":"Atlas"}))?;
    for (file, data) in [
        ("manual.txt", vec![b'g'; (4 << 20) + 1]),
        ("map.bin", vec![32, 0, 0, 202]),
    ] {
        let path = root.join(file);
        fs::write(&path, data)?;
        src.execute(
            json!({"op":"import_file","project":1,"path":path,"format":"file","sensitive":true}),
        )?;
    }
    for kind in ["full", "lightweight"] {
        let path = root.join(format!("opaque-{kind}.zip"));
        let mut zip = package(&mut src, &path, kind)?;
        let data = manifest(&mut zip)?;
        let files = data["files"].as_array().unwrap();
        assert_eq!(files.len(), 2);
        for file in files {
            assert_eq!(file["sensitive"], true);
            assert!(file["index_conversation"].is_null());
        }
    }
    Ok(())
}

#[test]
fn reconstruction_cannot_use_a_subfolder_of_private() -> Result<()> {
    let d = tempdir()?;
    let mut source = seeded(d.path())?;
    let light = d.path().join("light.zip");
    package(&mut source, &light, "lightweight")?;
    let nested = d.path().join("Private").join("docs");
    fs::create_dir_all(&nested)?;
    fs::write(nested.join("=sum(1+1).txt"), "TextAttachment")?;
    let mut destination = Vault::create(&d.path().join("dest.vault"), PASS)?;
    assert!(
        destination
            .execute(json!({"op":"reconstruct","path":light,"directories":[nested]}))
            .is_err()
    );
    assert_eq!(destination.execute(json!({"op":"stats"}))?["projects"], 0);
    Ok(())
}

#[test]
fn duplicate_public_memory_requires_fresh_review_even_without_a_source() -> Result<()> {
    let folder = tempdir()?;
    let root = folder.path();
    let mut source = Vault::create(&root.join("source.vault"), PASS)?;
    let mut destination = Vault::create(&root.join("destination.vault"), PASS)?;
    let preference = claim("preference", "confirmed", "FictionalLayout", None);
    for vault in [&mut source, &mut destination] {
        vault.execute(json!({"op":"project","name":"Atlas"}))?;
        vault.execute(preference.clone())?;
    }
    let search = json!({"op":"search","project":1,"query":"FictionalLayout"});
    let context = json!({"op":"context","project":1});
    assert_eq!(
        destination.execute_as("browser", search.clone())?[0]["sensitive"],
        false
    );

    let path = root.join("portable.zip");
    package(&mut source, &path, "full")?;
    let import = json!({"op":"import_portable","path":path});
    for _ in 0..2 {
        let report = destination.execute(import.clone())?;
        assert_eq!(report["duplicates"], 1);
        assert_eq!(report["conflicts"], 0);
        let local = destination.execute(json!({"op":"memory","id":1}))?;
        assert_eq!(local["sensitive"], true);
        assert_eq!(local["version"], 2);
        assert_eq!(local["content"], preference["content"]);
        assert_eq!(local["status"], preference["status"]);
        for client in ["browser", "local-ai"] {
            assert_eq!(destination.execute_as(client, search.clone())?, json!([]));
            assert_eq!(destination.execute_as(client, context.clone())?["text"], "");
        }
    }
    destination.execute(json!({"op":"verify"}))?;
    Ok(())
}
