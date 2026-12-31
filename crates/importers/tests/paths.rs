//! All paths are temporary fixtures or inert labels. No user folders are read.
use mnemos_importers::{
    import_export, import_legacy, is_protected, open_file, protected_path, read_attachment,
    read_attachment_limited,
};
use std::{fs, path::Path};
use tempfile::tempdir;

#[test]
fn signing_and_private_inputs_stay_opaque_for_every_parser() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let data = b"Fictional text";
    for name in [
        "draft.ENC",
        "signing.key.txt",
        "sample.P12",
        "Private/topic.md",
        "private/folder/test.json",
    ] {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, data)?;
        assert!(protected_path(&path));
        assert_eq!(read_attachment(&path)?, data);
        for format in ["txt", "md", "json", "jsonl", "chatgpt", "claude", "legacy"] {
            let err = import_export(&path, format, |_| panic!("must stay opaque")).unwrap_err();
            assert!(err.to_string().contains("opaque"));
        }
        assert!(import_legacy(&path, |_| panic!("must stay opaque")).is_err());
    }
    let normal = dir.path().join("private-project.md");
    fs::write(&normal, data)?;
    assert!(!protected_path(&normal));
    import_export(&normal, "md", |_| Ok(()))
}

#[test]
fn macos_system_prefix_does_not_mask_the_actual_directory_name() {
    for prefix in ["/private/var/folders/aa/T", "/private/tmp"] {
        assert!(!protected_path(Path::new(&format!(
            "{prefix}/fictional.json"
        ))));
        assert!(protected_path(Path::new(&format!(
            "{prefix}/Private/fictional.json"
        ))));
        assert!(protected_path(Path::new(&format!(
            "{prefix}/fictional.jks"
        ))));
    }
    assert!(is_protected("Private/var/fixture.json"));
}

#[test]
fn credential_directories_and_bare_identity_names_cannot_be_read() -> anyhow::Result<()> {
    let dir = tempdir()?;
    for name in [
        ".ssh/notes.md",
        ".gnupg/store.bin",
        ".aws/credentials",
        ".azure/notes.txt",
        ".config/gh/demo",
        ".config/gcloud/demo",
        ".kube/config",
        ".docker/config.json",
        "Library/Keychains/example",
        "Microsoft/Credentials/demo",
        "share/keyrings/demo",
        "Network/Cookies",
        "profile/logins.json",
        "id_dsa",
        "id_ecdsa",
        "id_rsa",
        "id_ed25519",
        "ID_ED25519_SK",
        ".netrc",
        ".git-credentials",
        ".env",
        "fixture/.ENV.local",
        "backend.env",
        "credentials.json",
        "PASSWORDS.csv",
        "cookies.txt",
        "Cookies.bak",
        "CooKies.sqlite-wal",
        "Login Data-journal",
        ".cargo/credentials.toml",
        "sessionstore-backups/recovery.jsonlz4",
        "id_ed25519.old",
    ] {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, b"inert sample")?;
        assert!(protected_path(&path));
        assert!(open_file(&path).is_err());
        assert!(read_attachment(&path).is_err());
        assert!(import_export(&path, "txt", |_| panic!("no transcript expected")).is_err());
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn resolved_parent_receives_the_same_checks_as_the_selected_path() -> anyhow::Result<()> {
    use std::os::unix::fs::symlink;
    let dir = tempdir()?;
    for (folder, alias) in [("Private", "first"), (".ssh", "second")] {
        let root = dir.path().join(folder);
        fs::create_dir(&root)?;
        fs::write(root.join("text.txt"), b"synthetic")?;
        symlink(root, dir.path().join(alias))?;
        let path = dir.path().join(alias).join("text.txt");
        assert!(protected_path(&path));
        assert!(import_export(&path, "txt", |_| panic!("no transcript expected")).is_err());
        assert_eq!(read_attachment(&path).is_err(), folder == ".ssh");
    }
    Ok(())
}

#[test]
fn attachment_budget_enforces_the_smaller_limit_before_allocation() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("example.bin");
    fs::write(&path, b"")?;
    assert!(read_attachment_limited(&path, 0)?.is_empty());
    fs::write(&path, b"Sample")?;
    assert_eq!(read_attachment_limited(&path, 6)?, b"Sample");
    assert!(read_attachment_limited(&path, 5).is_err());
    fs::File::create(&path)?.set_len((128 << 20) + 1)?;
    assert!(read_attachment_limited(&path, u64::MAX).is_err());
    assert!(read_attachment(&path).is_err());
    Ok(())
}

#[test]
fn similar_but_unrelated_labels_are_still_available() {
    for name in [
        "environment.md",
        "cookies-recipe.md",
        "config.envoy",
        "passwords-guide.pdf",
        "identity.txt",
    ] {
        assert!(!is_protected(name));
    }
}
