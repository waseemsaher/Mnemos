//! Optional Linux-only unlock methods. RPC stdin never carries a vault credential.
use crate::{Scope, Vault, terminal_passphrase};
use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::ffi::OsStrExt,
    process::{Command, Stdio},
};
use zeroize::Zeroizing;

fn read_secret(reader: impl Read) -> Result<Zeroizing<String>> {
    // Allow one optional line ending and read one more byte to detect truncation.
    let mut secret = Zeroizing::new(String::with_capacity(1027));
    reader.take(1027).read_to_string(&mut secret)?;
    if secret.ends_with('\n') {
        secret.pop();
        if secret.ends_with('\r') {
            secret.pop();
        }
    }
    ensure!(
        (12..=1024).contains(&secret.len()) && !secret.contains(['\n', '\r', '\0']),
        "Invalid secret"
    );
    Ok(secret)
}

pub(super) fn from_pipe(fd: i32) -> Result<Zeroizing<String>> {
    // Resolve only anonymous pipes. No named FIFO, terminal, regular file or socket.
    // This runs before any worker thread can change the descriptor table.
    let path = format!("/proc/self/fd/{fd}");
    ensure!(
        fd >= 3
            && fs::read_link(&path)?
                .as_os_str()
                .as_bytes()
                .starts_with(b"pipe:["),
        "A dedicated pipe is required"
    );
    read_secret(File::open(path)?)
}

fn helper(action: &str, scope: &Scope) -> Result<Command> {
    // Match the core vault path policy. Resolve only the parent so a former
    // filename still addresses its own entry after a move or deletion.
    let original = scope.path()?;
    let parent = original
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."))
        .canonicalize()?;
    let path = parent.join(original.file_name().context("Missing vault name")?);
    if action != "clear" {
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Expected an existing vault"
        );
    }
    let digest = hex::encode(Sha256::digest(path.as_os_str().as_bytes()));
    // A fixed executable path avoids PATH-based helper substitution. Use no shell.
    let mut cmd = Command::new("/usr/bin/secret-tool");
    cmd.arg(action);
    if action == "store" {
        cmd.arg("--label=Mnemos MCP vault passphrase");
    }
    cmd.args([
        "application",
        "io.github.waseemsaher.mnemos",
        "vault",
        &digest,
        "client",
        &scope.client,
        "project",
        &scope.project.to_string(),
    ]);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

pub(super) fn lookup(scope: &Scope) -> Result<Zeroizing<String>> {
    let mut child = helper("lookup", scope)?.stdout(Stdio::piped()).spawn()?;
    let secret = read_secret(child.stdout.take().context("No helper output")?);
    if secret.is_err() {
        let _ = child.kill();
    }
    ensure!(child.wait()?.success(), "Secret Service lookup failed");
    secret
}

#[derive(Parser)]
struct Manage {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Save a verified vault passphrase to Secret Service. Same-login programs may read it.
    StoreKey(Scope),
    /// Remove the matching keyring entry. This does not revoke a running session.
    RemoveKey(Scope),
}

pub(super) fn manage() -> Result<()> {
    match Manage::parse().action {
        Action::StoreKey(scope) => {
            eprintln!(
                "Secret Service stores the full vault passphrase. Other programs under this login may access it."
            );
            let password = terminal_passphrase()?;
            let mut vault = Vault::open(&scope.path()?, &password)?;
            // Require an active owner grant before provisioning this scope.
            vault.execute_as(
                &scope.client,
                serde_json::json!({"op":"project_info","project":scope.project}),
            )?;
            drop(vault);
            let mut child = helper("store", &scope)?.stdin(Stdio::piped()).spawn()?;
            let written = child
                .stdin
                .take()
                .context("No helper input")?
                .write_all(password.as_bytes());
            drop(password);
            let status = child.wait()?;
            written?;
            ensure!(status.success(), "Secret Service store failed");
        }
        Action::RemoveKey(scope) => {
            ensure!(
                helper("clear", &scope)?.status()?.success(),
                "Secret Service removal failed"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd;

    #[test]
    fn bounded_secret_keeps_spaces_and_rejects_embedded_lines() {
        let value = "  synthetic data  ";
        assert_eq!(
            &**read_secret(format!("{value}\r\n").as_bytes()).unwrap(),
            value
        );
        assert!(read_secret(format!("{value}\nx").as_bytes()).is_err());
        assert!(read_secret(vec![b'x'; 1025].as_slice()).is_err());
        assert!(read_secret(vec![b'x'; 1024].as_slice()).is_ok());
        let file = tempfile::tempfile().unwrap();
        assert!(from_pipe(file.as_raw_fd()).is_err());
        assert!(from_pipe(0).is_err());
    }

    #[test]
    fn former_path_clears_exact_entry_after_rename_or_deletion() {
        let work = tempfile::tempdir().unwrap();
        let old = work.path().join("first.vault");
        let moved = work.path().join("second.vault");
        File::create(&old).unwrap();
        let scope = Scope {
            vault: Some(old.clone()),
            client: "mcp:test".into(),
            project: 7,
        };
        let attributes = |op| {
            helper(op, &scope)
                .unwrap()
                .get_args()
                .skip_while(|word| *word != "application")
                .map(|word| word.to_owned())
                .collect::<Vec<_>>()
        };
        let provisioned = attributes("store");
        assert_eq!(attributes("lookup"), provisioned);
        fs::rename(&old, &moved).unwrap();
        assert_eq!(attributes("clear"), provisioned);
        assert!(helper("lookup", &scope).is_err());
        fs::rename(&moved, &old).unwrap();
        fs::remove_file(old).unwrap();
        assert_eq!(attributes("clear"), provisioned);
    }

    #[test]
    fn helper_scopes_are_stable_and_do_not_disclose_paths() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut scope = Scope {
            vault: Some(file.path().into()),
            client: "mcp:demo".into(),
            project: 1,
        };
        let args = |scope: &Scope| {
            helper("lookup", scope)
                .unwrap()
                .get_args()
                .map(|arg| arg.to_owned())
                .collect::<Vec<_>>()
        };
        let first = args(&scope);
        assert_eq!(first, args(&scope));
        assert!(!first.iter().any(|a| a == file.path().as_os_str()));
        scope.project = 2;
        assert_ne!(args(&scope), first);
        scope.project = 1;
        scope.client = "mcp:another".into();
        assert_ne!(args(&scope), first);
    }
}
