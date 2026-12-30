use anyhow::Result;
use mnemos_core::Vault;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

const PASS: &str = "synthetic fixture only! 'م'";

#[test]
fn encrypted_restore() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("source.vault");
    let backup = dir.path().join("snapshot");
    let restored = dir.path().join("restored");
    let mut v = Vault::create(&path, PASS)?;
    assert!(Vault::create(&path, PASS).is_err());
    v.execute(json!({"op":"project","name":"Madar","aliases":["مدار"]}))?;
    let req = json!({"op":"import","project":1,"title":"Database","data":"UniqueCanary SQLite offline إختبار"});
    assert_eq!(v.execute(req.clone())?["imported"], 1);
    assert_eq!(v.execute(req)?["duplicates"], 1);
    let search =
        json!({"op":"search","query":"Why did we choose SQLite for the previous project?"});
    let hits = v.execute(search.clone())?;
    assert_eq!(hits[0]["title"], "Database");
    for q in ["مدار", "اخْتبار", "SQL", "sqlite OR-"] {
        assert_eq!(v.execute(json!({"op":"search","query":q}))?[0]["id"], 1);
    }
    v.execute(json!({"op":"backup","path":backup}))?;
    assert!(v.execute(json!({"op":"backup","path":backup})).is_err());
    for p in [&path, &backup] {
        let data = fs::read(p)?;
        assert!(!data.starts_with(b"SQLite"));
        assert!(!data.windows(12).any(|w| w == b"UniqueCanary"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(p.metadata()?.permissions().mode() & 0o777, 0o600);
        }
    }
    assert!(Vault::open(&path, "the wrong password").is_err());
    assert!(Vault::restore(&backup, &restored, "the wrong password").is_err());
    assert!(!restored.exists());
    let mut r = Vault::restore(&backup, &restored, PASS)?;
    assert_eq!(r.execute(search.clone())?, hits);
    assert!(Vault::restore(&backup, &restored, PASS).is_err());
    v.execute(json!({"op":"forget","conversation":1}))?;
    assert_eq!(v.execute(search.clone())?, json!([]));
    assert_eq!(r.execute(search)?, hits);
    let broken = dir.path().join("broken");
    let mut data = fs::read(backup)?;
    data[5000] ^= 1;
    fs::write(&broken, data)?;
    let candidate = dir.path().join("candidate");
    assert!(Vault::restore(&broken, &candidate, PASS).is_err());
    assert!(!candidate.exists());
    Ok(())
}

#[test]
fn progress_and_privacy() -> Result<()> {
    let mut v = Vault::incognito()?;
    for name in ["One", "Two"] {
        v.execute(json!({"op":"project","name":name}))?;
    }
    for (project, data, sensitive) in [
        (1, "SQLite public", false),
        (1, "SQLite private", true),
        (2, "SQLite other", false),
        (1, "SQLite api_key=example", false),
    ] {
        v.execute(json!({"op":"import","project":project,"title":"Discussion","data":data,"sensitive":sensitive}))?;
    }
    let query = json!({"op":"search","project":1,"query":"sqlite","shareable_only":true});
    let result = v.execute(query.clone())?;
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["excerpt"], "SQLite public");
    let context = json!({"op":"context","project":1,"level":2,"budget":80});
    let preview = v.execute(context.clone())?;
    assert_eq!(preview["sources"].as_array().unwrap().len(), 1);
    assert!(preview["text"].as_str().unwrap().contains("SQLite public"));
    v.execute(json!({"op":"sensitivity","conversation":1,"sensitive":true}))?;
    assert_eq!(v.execute(query.clone())?, json!([]));
    assert_eq!(v.execute(context)?["text"], "");
    v.execute(json!({"op":"sensitivity","conversation":1,"sensitive":false}))?;
    assert_eq!(v.execute(query.clone())?, result);
    v.execute(json!({"op":"move","conversation":1,"project":2}))?;
    assert_eq!(v.execute(query)?, json!([]));
    v.execute(json!({"op":"verify"}))?;
    let temp = tempdir()?;
    for op in ["backup", "export"] {
        assert!(
            v.execute(json!({"op":op,"path":temp.path().join("blocked")}))
                .is_err()
        );
    }
    assert_eq!(temp.path().read_dir()?.count(), 0);
    Ok(())
}

#[test]
fn files_duplicates_permissions_and_portable_json() -> Result<()> {
    let dir = tempdir()?;
    let file = dir.path().join("map.md");
    let binary = dir.path().join("opaque.enc");
    fs::write(&file, "waterproof notebook")?;
    fs::write(&binary, "not searchable")?;
    let mut v = Vault::create(&dir.path().join("original"), PASS)?;
    v.execute(json!({"op":"project","name":"Contact owner@example.invalid"}))?;
    for path in [&file, &binary] {
        let req = json!({"op":"import_file","project":1,"path":path,"format":"file"});
        assert_eq!(v.execute(req.clone())?["files"], 1);
        assert_eq!(v.execute(req)?["duplicates"], 1);
    }
    let files = v.execute(json!({"op":"files"}))?;
    assert_eq!(files[0]["protected"], true);
    assert_eq!(files[0]["indexed"], false);
    assert_eq!(files[1]["indexed"], true);
    let ctx = v.execute(json!({"op":"context","project":1}))?;
    assert!(!ctx.to_string().contains("owner@"));
    assert!(ctx.to_string().contains("waterproof"));
    assert_eq!(
        v.execute(json!({"op":"search","query":"searchable"}))?,
        json!([])
    );
    let out = dir.path().join("recovered");
    v.execute(json!({"op":"extract","file":2,"path":out}))?;
    assert_eq!(fs::read(&binary)?, fs::read(&out)?);
    let req =
        json!({"op":"import","project":1,"title":"Diary","data":"private moon","sensitive":true});
    v.execute(req)?;
    let data = dir.path().join("portable.json");
    v.execute(json!({"op":"export","path":data}))?;
    assert!(!fs::read_to_string(&data)?.contains("notebook"));
    let mut fresh = Vault::incognito()?;
    fresh.execute(json!({"op":"project","name":"copy"}))?;
    fresh.execute(json!({"op":"import_file","path":data,"format":"json","project":1}))?;
    assert_eq!(
        fresh.execute(json!({"op":"search","query":"moon"}))?[0]["sensitive"],
        true
    );
    assert_eq!(
        fresh.execute(json!({"op":"context","project":1}))?["text"],
        ""
    );
    let backup = dir.path().join("full");
    v.execute(json!({"op":"backup","path":backup}))?;
    let mut copy = Vault::restore(&backup, &dir.path().join("new"), PASS)?;
    assert_eq!(copy.execute(json!({"op":"files"}))?, files);
    copy.execute(json!({"op":"forget_file","file":1}))?;
    assert_eq!(
        copy.execute(json!({"op":"search","query":"waterproof"}))?,
        json!([])
    );
    copy.execute(json!({"op":"verify"}))?;
    Ok(())
}

#[test]
fn rollback_and_scope() -> Result<()> {
    let dir = tempdir()?;
    let bad = dir.path().join("malformed.jsonl");
    fs::write(
        &bad,
        concat!(
            r#"{"title":"Fiction","messages":[{"role":"user","content":"partial"}]}"#,
            "\n{"
        ),
    )?;
    let mut v = Vault::incognito()?;
    v.execute(json!({"op":"project","name":"Alpha"}))?;
    assert!(
        v.execute(json!({"op":"import_file","project":1,"format":"jsonl","path":bad}))
            .is_err()
    );
    assert_eq!(v.execute(json!({"op":"stats"}))?["messages"], 0);
    for n in 1..=2 {
        v.execute(json!({"op":"import","project":1,"title":n.to_string(),"data":"trail اردو اختبار","source":"Map"}))?;
    }
    assert_eq!(
        v.execute(json!({"op":"search","query":"trail","source":"other"}))?,
        json!([])
    );
    assert_eq!(
        v.execute(json!({"op":"search","query":"trail","since":i64::MAX}))?,
        json!([])
    );
    assert_eq!(
        v.execute(json!({"op":"context","project":1}))?["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        v.execute(json!({"op":"context","project":1,"exclude":[1,2]}))?["text"],
        ""
    );
    for budget in 1..100 {
        let text = v.execute(json!({"op":"context","project":1,"budget":budget}))?;
        assert!(text["text"].as_str().unwrap().len() <= budget * 3);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn rejects_unsafe_files() -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempdir()?;
    let path = dir.path().join("vault");
    let link = dir.path().join("link");
    let mut v = Vault::create(&path, PASS)?;
    symlink(&path, &link)?;
    assert!(Vault::open(&link, PASS).is_err());
    assert!(v.execute(json!({"op":"backup","path":link})).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644))?;
    assert!(Vault::open(&path, PASS).is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn accepts_os_directory_alias_but_never_a_linked_vault() -> Result<()> {
    use std::os::unix::fs::symlink;
    let root = tempdir()?;
    let real = root.path().join("private");
    fs::create_dir_all(real.join("tmp"))?;
    let alias = root.path().join("var");
    symlink(&real, &alias)?;
    let via_alias = alias.join("tmp/demo.vault");
    let mut vault = Vault::create(&via_alias, PASS)?;
    vault.execute(json!({"op":"backup","path":alias.join("tmp/copy")}))?;
    drop(vault);
    Vault::open(&real.join("tmp/demo.vault"), PASS)?;
    Vault::restore(&alias.join("tmp/copy"), &alias.join("tmp/restored"), PASS)?;
    let link = alias.join("tmp/link");
    symlink(&via_alias, &link)?;
    assert!(Vault::open(&link, PASS).is_err());
    Ok(())
}

#[test]
fn ranking_windows_keep_all_hits_reachable_and_scoped() -> Result<()> {
    let mut v = Vault::incognito()?;
    v.execute(json!({"op":"project","name":"Tracks","aliases":["River"]}))?;
    for i in 0..5 {
        let messages = (0..601)
            .map(|j| json!({"role":"user","content":format!("meet at waypoint {i} {j}")}))
            .collect::<Vec<_>>();
        let data = json!({"title":format!("Group {i}"),"messages":messages}).to_string();
        v.execute(json!({"op":"import","format":"json","title":"Tracks","project":1,"data":data,"sensitive":i==1}))?;
    }
    for (query, shared, total) in [
        ("waypoint", false, 3005),
        ("waypoint", true, 2404),
        ("River", true, 2404),
    ] {
        let mut ids = std::collections::HashSet::new();
        for offset in (0..total + 97).step_by(97) {
            let hits=v.execute(json!({"op":"search","query":query,"limit":97,"offset":offset,"shareable_only":shared}))?;
            for hit in hits.as_array().unwrap() {
                assert!(ids.insert(hit["id"].as_i64().unwrap()));
                assert!(!shared || hit["sensitive"] == false);
            }
        }
        assert_eq!(ids.len(), total);
    }
    Ok(())
}
