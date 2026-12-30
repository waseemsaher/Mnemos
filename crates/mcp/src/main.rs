//! One opt-in local MCP process binds a single client to a single project.
mod json;
mod protocol;
mod tools;
#[cfg(target_os = "linux")]
mod unlock;

use anyhow::{Result, ensure};
use clap::{Args, Parser};
use mnemos_core::Vault;
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    sync::mpsc,
    time::Instant,
};
use zeroize::Zeroizing;

const MAX_FRAME: usize = 64 * 1024;
type Frame = Zeroizing<Vec<u8>>;

#[derive(Args)]
struct Scope {
    /// Existing encrypted vault. Defaults to the local Mnemos data directory.
    #[arg(long)]
    vault: Option<PathBuf>,
    /// Local permission label, e.g. mcp:codex. Never read from RPC clientInfo.
    #[arg(long, value_parser = parse_client)]
    client: String,
    /// Authorized project ID.
    #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
    project: i64,
}

impl Scope {
    fn path(&self) -> Result<PathBuf> {
        self.vault
            .clone()
            .map_or_else(mnemos_core::default_path, Ok)
    }
}

fn parse_client(label: &str) -> Result<String, String> {
    if label.strip_prefix("mcp:").is_some_and(|s| {
        (1..=60).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    }) {
        Ok(label.to_owned())
    } else {
        Err("Expected mcp:CLIENT using letters, digits, period, underscore or hyphen".into())
    }
}

#[derive(Parser)]
#[command(
    version,
    about = "Run Mnemos over local MCP stdio with an expiring project grant"
)]
#[cfg_attr(
    target_os = "linux",
    command(
        after_help = "Use store-key --help or remove-key --help to manage a Linux Secret Service entry. See docs/mcp for available tools."
    )
)]
#[cfg_attr(
    not(target_os = "linux"),
    command(after_help = "See docs/mcp for available tools.")
)]
struct Options {
    #[command(flatten)]
    scope: Scope,
    /// Comma-separated exact tool names, repeatable. For example search_memory.
    #[arg(long, required = true, value_delimiter = ',', value_parser = tools::parse)]
    allow_tool: Vec<tools::Tool>,
    /// Permit private proposals only. Also requires a write grant and a named write tool.
    #[arg(long)]
    allow_write: bool,
    /// Read one UTF-8 passphrase from an inherited anonymous pipe, closed after writing.
    #[cfg(target_os = "linux")]
    #[arg(long, value_parser = clap::value_parser!(i32).range(3..), conflicts_with = "secret_service")]
    passphrase_fd: Option<i32>,
    /// Use an explicitly provisioned Linux Secret Service entry. Same-login apps may read it.
    #[cfg(target_os = "linux")]
    #[arg(long)]
    secret_service: bool,
}

fn terminal_passphrase() -> Result<Zeroizing<String>> {
    Ok(Zeroizing::new(rpassword::prompt_password(
        "Mnemos vault passphrase: ",
    )?))
}

impl Options {
    fn unlock(&self) -> Result<Vault> {
        let path = self.scope.path()?;
        #[cfg(target_os = "linux")]
        let password = if let Some(fd) = self.passphrase_fd {
            unlock::from_pipe(fd)?
        } else if self.secret_service {
            unlock::lookup(&self.scope)?
        } else {
            terminal_passphrase()?
        };
        #[cfg(not(target_os = "linux"))]
        let password = terminal_passphrase()?;
        Vault::open(&path, &password)
    }
}

// Bound memory before parsing. A partial frame must never be executed, including at EOF.
fn read_frame(reader: &mut impl BufRead) -> io::Result<Frame> {
    let mut line = Zeroizing::new(Vec::new());
    reader
        .take((MAX_FRAME + 1) as u64)
        .read_until(b'\n', &mut line)?;
    if line.len() > MAX_FRAME || line.last() != Some(&b'\n') {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(line)
}

// Blocking I/O stays off the vault thread. Even a stalled partial request or
// a peer that stops reading replies cannot keep an unlocked vault alive.
fn serve(mut server: protocol::Server) {
    let (requests, input) = mpsc::sync_channel(0);
    let (output, replies) = mpsc::sync_channel::<Option<Frame>>(0);
    std::thread::spawn(move || {
        let mut reader = io::stdin().lock();
        let mut writer = io::stdout().lock();
        while let Ok(frame) = read_frame(&mut reader) {
            if requests.send(frame).is_err() {
                break;
            }
            let Ok(reply) = replies.recv() else { break };
            if let Some(reply) = reply
                && writer
                    .write_all(&reply)
                    .and_then(|_| writer.flush())
                    .is_err()
            {
                break;
            }
        }
    });
    while let Some(wait) = server.remaining(Instant::now()) {
        let Ok(frame) = input.recv_timeout(wait) else {
            break;
        };
        let now = Instant::now();
        if server.remaining(now).is_none() || output.send(server.reply_at(&frame, now)).is_err() {
            break;
        }
    }
}

fn run() -> Result<()> {
    #[cfg(target_os = "linux")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "store-key" || arg == "remove-key")
    {
        return unlock::manage();
    }
    let options = Options::parse();
    ensure!(
        options.allow_write || !options.allow_tool.iter().any(|t| t.writes()),
        "Write opt-in required"
    );
    let vault = options.unlock()?;
    serve(protocol::Server::new(vault, options));
    Ok(())
}

fn main() {
    // Never reflect SQL, content, paths or unlock helper output on either stream.
    if run().is_err() {
        eprintln!(
            "Mnemos could not start. Check the vault, unlock method, tool allowlist and write opt-in."
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing_requires_a_bounded_complete_line() {
        assert_eq!(
            read_frame(&mut b"{}\r\n".as_slice()).unwrap().as_slice(),
            b"{}\r\n"
        );
        assert!(read_frame(&mut b"{} ".as_slice()).is_err());
        let mut large = vec![b'x'; MAX_FRAME];
        large.push(b'\n');
        assert!(read_frame(&mut large.as_slice()).is_err());
    }
}
