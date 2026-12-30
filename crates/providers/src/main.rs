//! A short-lived, explicitly invoked client. Never pass a vault passphrase in argv.
#![forbid(unsafe_code)]
use anyhow::{Context as _, Result, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use mnemos_core::{Vault, default_path};
use mnemos_providers::{Context, Ollama, Plan, Ranking, Task, hardware};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    version,
    about = "Preview selected project data for a trusted local Ollama runtime"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Scope {
    /// Select one project by ID
    #[arg(long)]
    project: i64,
    /// Explicit installed local model in name:tag form
    #[arg(long)]
    model: String,
    /// Override the default vault location
    #[arg(long)]
    vault: Option<PathBuf>,
    /// Read the passphrase as the first line of trusted stdin
    #[arg(long)]
    passphrase_stdin: bool,
    /// Approve the exact preview SHA-256. Omitting this performs no network I/O
    #[arg(long)]
    approve: Option<String>,
    /// Ollama port on 127.0.0.1 only
    #[arg(long, default_value_t=11434, value_parser=clap::value_parser!(u16).range(1024..))]
    port: u16,
    /// Timeout for a single model call, in milliseconds
    #[arg(long, default_value_t=30000, value_parser=clap::value_parser!(u64).range(50..=120000))]
    timeout_ms: u64,
}

#[derive(Args)]
struct Focus {
    /// Optional source conversation ID in this project
    #[arg(long)]
    conversation: Option<i64>,
    /// Optional lexical filter. Use - to consume the next input line
    #[arg(long)]
    focus: Option<String>,
    /// Estimated context tokens, excluding the instructions and question
    #[arg(long, default_value_t=500, value_parser=clap::value_parser!(u16).range(1..=5000))]
    budget: u16,
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Semantic,
    Hybrid,
}

#[derive(Subcommand)]
enum Command {
    /// Report resources without opening a vault or connecting to a runtime
    Hardware {
        /// Query GPU drivers. This can wake a sleeping device
        #[arg(long)]
        gpu: bool,
        /// Check known runtime executable names on PATH without running them
        #[arg(long)]
        runtimes: bool,
    },
    /// Summarize selected excerpts, with extractive fallback
    Summarize {
        #[command(flatten)]
        scope: Scope,
        #[command(flatten)]
        focus: Focus,
    },
    /// Answer from selected excerpts, with source-only fallback
    Ask {
        #[command(flatten)]
        scope: Scope,
        #[command(flatten)]
        focus: Focus,
        /// Question or - for a line on stdin, before an optional focus line
        question: String,
    },
    /// Rerank bounded keyword and recent excerpts using ephemeral embeddings
    Search {
        #[command(flatten)]
        scope: Scope,
        /// Query or - for a line on stdin
        query: String,
        #[arg(long, value_enum, default_value_t=Kind::Hybrid)]
        ranking: Kind,
        #[arg(long, default_value_t=5, value_parser=clap::value_parser!(u8).range(1..=8))]
        limit: u8,
    },
}

fn stdin_line(max: usize) -> Result<Zeroizing<String>> {
    let mut value = Zeroizing::new(String::new());
    io::stdin()
        .lock()
        .take(max as u64 + 3)
        .read_line(&mut value)
        .context("Could not read trusted input")?;
    if value.ends_with('\n') {
        value.pop();
        if value.ends_with('\r') {
            value.pop();
        }
    }
    ensure!(
        !value.is_empty() && value.len() <= max,
        "Invalid input length"
    );
    Ok(value)
}

fn argument(value: String) -> Result<String> {
    if value == "-" {
        Ok(stdin_line(512)?.to_string())
    } else {
        Ok(value)
    }
}

impl Focus {
    fn read(self) -> Result<Context> {
        Ok(Context {
            query: self.focus.map(argument).transpose()?,
            conversation: self.conversation,
            budget: self.budget,
        })
    }
}

fn run(command: Command) -> Result<Value> {
    let scope = match &command {
        Command::Hardware { gpu, runtimes } => {
            let path = default_path().context("Local data directory unavailable")?;
            return Ok(json!(hardware::detect(&path, *gpu, *runtimes)));
        }
        Command::Ask { scope, .. }
        | Command::Summarize { scope, .. }
        | Command::Search { scope, .. } => scope,
    };
    let provider = Ollama::new(
        scope.model.clone(),
        scope.port,
        Duration::from_millis(scope.timeout_ms),
    )?;
    let path = match &scope.vault {
        Some(path) => path.clone(),
        None => default_path().context("Local data directory unavailable")?,
    };
    let passphrase = if scope.passphrase_stdin {
        stdin_line(1024)?
    } else {
        Zeroizing::new(
            rpassword::prompt_password("Vault passphrase: ")
                .context("Could not prompt for passphrase")?,
        )
    };
    let mut vault = Vault::open(&path, &passphrase).context("Could not open the selected vault")?;
    drop(passphrase);
    let project = scope.project;
    let approval = scope.approve.clone();
    let task = match command {
        Command::Summarize { focus, .. } => Task::Summarize(focus.read()?),
        Command::Ask {
            question, focus, ..
        } => Task::Ask {
            question: argument(question)?,
            context: focus.read()?,
        },
        Command::Search {
            query,
            ranking,
            limit,
            ..
        } => Task::Search {
            query: argument(query)?,
            ranking: match ranking {
                Kind::Semantic => Ranking::Semantic,
                Kind::Hybrid => Ranking::Hybrid,
            },
            limit: usize::from(limit),
        },
        Command::Hardware { .. } => unreachable!("already handled"),
    };
    let plan = Plan::prepare(&mut vault, project, task, &provider)
        .context("Check the project, search terms and available non-sensitive excerpts")?;
    match approval {
        Some(digest) => plan
            .run_approved(&mut vault, &digest)
            .context("Input or approval changed. Review a fresh preview"),
        None => Ok(plan.preview()),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(report) => {
            let mut stdout = io::stdout().lock();
            if serde_json::to_writer_pretty(&mut stdout, &report).is_err()
                || writeln!(stdout).is_err()
            {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            // Only the public top-level message. No input or nested errors.
            eprintln!("mnemos-local: {error}");
            ExitCode::FAILURE
        }
    }
}
