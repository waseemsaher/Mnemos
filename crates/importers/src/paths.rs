//! A user-selected path and an archive member have different trust boundaries.
//! Members are labels only. An explicit path is checked as written and again
//! after resolving its parent, without following a final symlink.

use anyhow::{Context, Result, ensure};
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
};

// Caller supplies an ASCII-lowercased label. Check every component, including
// copied browser databases or credentials with a backup/alternate extension.
pub(super) fn credential_path(path: &str) -> bool {
    let mut previous = "";
    for component in path.split(['/', '\\']).filter(|s| !s.is_empty()) {
        let part = component.trim_end_matches([' ', '.']);
        let secret_file = [
            ".env",
            ".netrc",
            "_netrc",
            ".npmrc",
            ".pypirc",
            ".git-credentials",
            "cookies",
            "cookies.sqlite",
            "logins.json",
            "login data",
            "key4.db",
            "credentials.json",
            "credentials.csv",
            "passwords.csv",
            "passwords.json",
            "access_tokens.db",
            "sessionstore.jsonlz4",
            "sessionstore.js",
            "id_rsa",
            "id_dsa",
            "id_ecdsa",
            "id_ed25519",
            "id_xmss",
            "id_ecdsa_sk",
            "id_ed25519_sk",
        ]
        .iter()
        .any(|stem| {
            part == *stem
                || part.strip_prefix(stem).is_some_and(|suffix| {
                    suffix.starts_with('.') || matches!(suffix, "-wal" | "-shm" | "-journal" | "~")
                })
        });
        if secret_file
            || part.ends_with(".env")
            || matches!(
                part,
                ".ssh"
                    | ".gnupg"
                    | ".aws"
                    | ".azure"
                    | ".kube"
                    | ".password-store"
                    | "sessionstore-backups"
                    | ".pgpass"
                    | ".gitcookies"
                    | ".dockercfg"
                    | ".s3cfg"
            )
            || matches!(
                (previous, part),
                (".config", "gh" | "gcloud" | "age")
                    | (".docker", "config.json")
                    | (".mozilla", "firefox")
                    | (".pki", "nssdb")
                    | ("share", "keyrings")
                    | ("library", "keychains")
                    | ("microsoft", "credentials" | "vault")
                    | (".cargo", "credentials" | "credentials.toml")
            )
        {
            return true;
        }
        previous = part;
    }
    false
}

/// Archive labels with restricted metadata, signing or encrypted file names
/// must stay opaque even if another extension suggests plain text.
pub fn is_protected(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    credential_path(&path)
        || path.split(['/', '\\']).any(|part| {
            let part = part.trim_end_matches([' ', '.']);
            part == "private"
                || part.split('.').skip(1).any(|ext| {
                    matches!(
                        ext,
                        "enc"
                            | "encrypted"
                            | "gpg"
                            | "pgp"
                            | "age"
                            | "kdbx"
                            | "jks"
                            | "key"
                            | "keystore"
                            | "p12"
                            | "pfx"
                            | "pem"
                            | "pkcs12"
                            | "p8"
                            | "pk8"
                            | "ppk"
                    )
                })
        })
}

fn resolve(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().context("Select a regular file")?;
    let parent = path
        .parent()
        .filter(|s| !s.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(parent.canonicalize()?.join(name))
}

fn protected_label(path: &Path) -> bool {
    // macOS expands standard temporary directories to /private/var/... or
    // /private/tmp/.... A nested Private folder is still an explicit restriction.
    let label = path
        .strip_prefix("/private/var")
        .or_else(|_| path.strip_prefix("/private/tmp"))
        .unwrap_or(path);
    is_protected(&label.to_string_lossy())
}

/// True when an explicitly selected file should be kept as an opaque attachment.
/// This classification is separate from the checks that can refuse a read entirely.
pub fn protected_path(path: &Path) -> bool {
    protected_label(path) || resolve(path).is_ok_and(|real| protected_label(&real))
}

/// Open a selected regular input, rejecting credential stores and bare SSH
/// identities without reading their contents. Callers must still cap reads
/// to handle a file that grows after it is opened.
pub fn open_file(path: &Path) -> Result<File> {
    open_input(path, true)
}

pub(super) fn open_transcript(path: &Path) -> Result<File> {
    open_input(path, false)
}

fn open_input(path: &Path, allow_opaque: bool) -> Result<File> {
    let check = |p: &Path| {
        ensure!(
            !credential_path(&p.to_string_lossy().to_ascii_lowercase()),
            "Credential files and directories are excluded"
        );
        ensure!(
            allow_opaque || !protected_label(p),
            "Protected inputs must remain opaque attachments"
        );
        Ok(())
    };
    check(path)?;
    let resolved = resolve(path)?;
    check(&resolved)?;
    ensure!(
        resolved.symlink_metadata()?.is_file(),
        "Select a regular file"
    );
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(resolved)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= super::MAX_TOTAL_BYTES,
        "Select a regular file up to 2 GiB"
    );
    Ok(file)
}
