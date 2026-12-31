//! Short-lived, interactive client. Secrets never go in command-line arguments.
use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand};
use mnemos_core::{Vault, default_path};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    version,
    about = "Mnemos • Encrypted, offline memory for AI conversations"
)]
struct Cli {
    /// Vault file (defaults to the local application data directory)
    #[arg(long, global = true)]
    vault: Option<PathBuf>,
    /// Read one passphrase line from a trusted pipe instead of prompting
    #[arg(long, global = true)]
    passphrase_stdin: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Page {
    #[arg(long, default_value_t = 50)]
    limit: u32,
    #[arg(long, default_value_t = 0)]
    offset: u32,
}

#[derive(Args)]
struct Scope {
    #[arg(long)]
    project: Option<i64>,
    #[arg(long)]
    source: Option<String>,
    /// Updated on or after this Unix timestamp
    #[arg(long)]
    since: Option<i64>,
    #[command(flatten)]
    page: Page,
}

#[derive(Args)]
struct Claim {
    /// UTF-8 note file, maximum 32 KiB
    path: PathBuf,
    #[arg(long,value_parser=["identity","project","episode","working","file","decision","preference","relationship"])]
    kind: String,
    #[arg(long,default_value="stated",value_parser=["stated","decided","suggested","confirmed","inferred","outdated","question"])]
    status: String,
    #[arg(long)]
    pinned: bool,
    /// Allow non-sensitive, current notes in shareable retrieval
    #[arg(long)]
    shareable: bool,
    #[arg(long, default_value_t = 100)]
    confidence: u8,
    /// UTC Unix seconds, omitted to remove expiration when editing
    #[arg(long)]
    expires: Option<i64>,
    #[arg(long = "tag")]
    tags: Vec<String>,
}

impl Claim {
    fn request(self, mut req: Value) -> Result<Value> {
        ensure!(
            !mnemos_importers::protected_path(&self.path),
            "Choose an ordinary text note"
        );
        let text = String::from_utf8(mnemos_importers::read_attachment_limited(
            &self.path, 32768,
        )?)?;
        let fields = json!({"kind":self.kind,"status":self.status,"pinned":self.pinned,"content":text,
            "sensitive":!self.shareable,"confidence":self.confidence,"expires":self.expires,"tags":self.tags});
        req.as_object_mut()
            .context("Missing request")?
            .extend(fields.as_object().context("Missing fields")?.clone());
        Ok(req)
    }
}

#[derive(Subcommand)]
enum Command {
    /// Create an encrypted vault at a new path
    Init,
    /// Count managed data and show database size
    Stats,
    /// Inspect the vault's privacy policy or choose a profile
    Privacy {
        #[arg(long,value_parser=["standard","private_cloud","local_only"])]
        mode: Option<String>,
    },
    /// Set a project permission for browser, local-ai or mcp:CLIENT
    Permit {
        #[arg(long)]
        project: i64,
        #[arg(long)]
        client: String,
        #[arg(long,value_parser=["read","write","ask","deny"])]
        access: String,
        /// Duration in minutes (1-43200). Required for MCP read and write
        #[arg(long)]
        minutes: Option<u32>,
    },
    /// Hide a conversation or category from a client. Use --remove to undo
    Exclude {
        #[arg(long)]
        project: i64,
        #[arg(long)]
        client: String,
        #[arg(long, conflicts_with = "kind", required_unless_present = "kind")]
        conversation: Option<i64>,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        remove: bool,
    },
    /// Create a project, or set its aliases by repeating --alias
    Project {
        name: String,
        #[arg(long = "alias")]
        aliases: Vec<String>,
    },
    /// List projects and their numeric IDs
    Projects,
    /// Import transcripts, a provider export, a legacy ZIP, or a managed file
    Import {
        path: PathBuf,
        #[arg(long)]
        project: i64,
        #[arg(long,value_parser=["txt","md","transcript","json","jsonl","chatgpt","claude","legacy","file"])]
        format: Option<String>,
        /// Exclude all imported content from context
        #[arg(long)]
        sensitive: bool,
    },
    Conversations(Scope),
    Messages {
        conversation: i64,
        #[command(flatten)]
        page: Page,
    },
    /// Search locally. Use --shareable-only to omit sensitive conversations
    Search {
        query: String,
        #[command(flatten)]
        scope: Scope,
        #[arg(long)]
        shareable_only: bool,
    },
    /// Preview quoted excerpts with references. Nothing is sent
    Context {
        #[arg(long)]
        project: i64,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        conversation: Option<i64>,
        #[arg(long, default_value_t = 500)]
        budget: u32,
        #[arg(long, default_value_t = 2)]
        level: u8,
        #[arg(long)]
        exclude: Vec<i64>,
        /// Local alias for a destination conversation. No network access
        #[arg(long)]
        destination: Option<String>,
        /// You verified the destination still has earlier excerpts
        #[arg(long, requires = "destination")]
        retained: bool,
        /// Remember confirmed excerpts for 1–1440 minutes, default 60
        #[arg(long, requires = "destination")]
        valid_minutes: Option<u32>,
        /// Confirm you shared the exact unchanged preview with this review code
        #[arg(long, requires = "destination")]
        confirm_shared: Option<String>,
    },
    /// Forget previous excerpt confirmations for this local alias
    ClearHandoffs {
        #[arg(long)]
        project: i64,
        #[arg(long)]
        destination: String,
    },
    Move {
        conversation: i64,
        #[arg(long)]
        project: i64,
    },
    /// Set sensitivity to true (local search only) or false
    Sensitivity {
        conversation: i64,
        #[arg(value_parser=clap::value_parser!(bool),action=clap::ArgAction::Set)]
        sensitive: bool,
    },
    /// Delete a conversation and its index entries. Copies in backups or other services remain
    Forget {
        conversation: i64,
        #[arg(long, required = true)]
        confirm: bool,
    },
    /// Change a file's sensitivity, including its indexed text
    FileSensitivity {
        file: i64,
        #[arg(value_parser=clap::value_parser!(bool),action=clap::ArgAction::Set)]
        sensitive: bool,
    },
    Files {
        #[arg(long)]
        project: Option<i64>,
        #[command(flatten)]
        page: Page,
    },
    /// Save one original to a new unencrypted file
    Extract {
        file: i64,
        path: PathBuf,
        #[arg(long, required = true)]
        plaintext: bool,
    },
    /// Delete an attachment and its derived text. Backups and external originals remain
    ForgetFile {
        file: i64,
        #[arg(long, required = true)]
        confirm: bool,
    },
    /// Write and verify a fresh encrypted snapshot
    Backup {
        path: PathBuf,
    },
    /// Restore an encrypted snapshot to the new --vault path
    Restore {
        path: PathBuf,
    },
    /// Export transcript JSON, including sensitive conversations. Excludes attachments
    Export {
        path: PathBuf,
        #[arg(long)]
        project: Option<i64>,
        #[arg(long, required = true)]
        plaintext: bool,
    },
    /// Verify database, reference, search index and attachment integrity
    Verify,
    /// Create an explicit note, private by default
    Remember {
        #[arg(long)]
        project: i64,
        #[arg(long)]
        source_conversation: Option<i64>,
        #[command(flatten)]
        claim: Claim,
    },
    /// Replace a note and its metadata at the given version. Defaults to private
    Revise {
        id: i64,
        #[arg(long)]
        version: i64,
        #[command(flatten)]
        claim: Claim,
    },
    /// List current memories including private and expired records
    Memories {
        #[arg(long)]
        project: Option<i64>,
        #[command(flatten)]
        page: Page,
    },
    /// Inspect one note, or show its last twenty previous versions
    Memory {
        id: i64,
        #[arg(long)]
        history: bool,
    },
    /// Write a plaintext incremental ZIP referencing one full portable base
    Incremental {
        path: PathBuf,
        #[arg(long)]
        base: PathBuf,
        #[arg(long)]
        project: Option<i64>,
        #[arg(long, required = true)]
        plaintext: bool,
    },
    /// Check an incremental ZIP and its full base
    VerifyIncremental {
        path: PathBuf,
        #[arg(long)]
        base: PathBuf,
    },
    /// Import the current records with missing bytes read from a full base
    ImportIncremental {
        path: PathBuf,
        #[arg(long)]
        base: PathBuf,
    },
    /// Split one portable ZIP into checksummed plaintext parts in a new directory
    SplitPortable {
        path: PathBuf,
        #[arg(long)]
        directory: PathBuf,
        #[arg(long, default_value_t = 64)]
        part_mib: u32,
        #[arg(long, required = true)]
        plaintext: bool,
    },
    /// Verify and join a part directory into a new plaintext ZIP
    JoinPortable {
        path: PathBuf,
        #[arg(long)]
        directory: PathBuf,
        #[arg(long, required = true)]
        plaintext: bool,
    },
    /// Write a readable unencrypted migration ZIP. Full and lightweight include sensitive transcripts and memory revisions
    Portable {
        path: PathBuf,
        #[arg(long)]
        project: Option<i64>,
        #[arg(long,default_value="full",value_parser=["full","lightweight","context"])]
        kind: String,
        #[arg(long, required = true)]
        plaintext: bool,
    },
    /// Validate a migration ZIP without importing it
    VerifyPortable {
        path: PathBuf,
    },
    /// Merge a verified portable package into this vault
    ImportPortable {
        path: PathBuf,
    },
    /// Match missing originals against explicitly chosen directories
    Reconstruct {
        path: PathBuf,
        #[arg(long = "directory", required = true)]
        directories: Vec<PathBuf>,
    },
}

fn password(pipe: bool, confirm: bool) -> Result<Zeroizing<String>> {
    if pipe {
        let mut buf = Zeroizing::new(String::new());
        io::stdin().lock().take(1027).read_line(&mut buf)?;
        if buf.ends_with('\n') {
            buf.pop();
            if buf.ends_with('\r') {
                buf.pop();
            }
        }
        ensure!(buf.len() <= 1024, "Passphrase too long");
        return Ok(buf);
    }
    let key = Zeroizing::new(rpassword::prompt_password("Vault passphrase: ")?);
    if confirm {
        let repeat = Zeroizing::new(rpassword::prompt_password("Confirm passphrase: ")?);
        ensure!(*key == *repeat, "Passphrases differ");
    }
    Ok(key)
}

fn run(cli: Cli) -> Result<Value> {
    use Command::*;
    let path = match cli.vault {
        Some(p) => p,
        None => default_path()?,
    };
    let password = password(cli.passphrase_stdin, matches!(cli.command, Init))?;
    let mut v = match &cli.command {
        Init => Vault::create(&path, &password)?,
        Restore { path: from } => Vault::restore(from, &path, &password)?,
        _ => Vault::open(&path, &password)?,
    };
    drop(password);
    let req = match cli.command {
        Init | Stats | Restore { .. } => json!({"op":"stats"}),
        Privacy { mode } => json!({"op":"privacy","mode":mode}),
        Permit {
            project,
            client,
            access,
            minutes,
        } => {
            json!({"op":"permit","project":project,"client":client,"access":access,"minutes":minutes})
        }
        Exclude {
            project,
            client,
            conversation,
            kind,
            remove,
        } => {
            json!({"op":"exclude","project":project,"client":client,"conversation":conversation,"kind":kind,"blocked":!remove})
        }
        Projects => json!({"op":"projects"}),
        Project { name, aliases } => {
            json!({"op":"project","name":name,"aliases":(!aliases.is_empty()).then_some(aliases)})
        }
        Import {
            path,
            project,
            format,
            sensitive,
        } => {
            let format = format
                .or_else(|| path.extension()?.to_str().map(str::to_ascii_lowercase))
                .context("Use --format to choose an importer")?;
            json!({"op":"import_file","path":path,"project":project,"format":format,"sensitive":sensitive})
        }
        Conversations(s) => {
            json!({"op":"conversations","project":s.project,"source":s.source,"since":s.since,"limit":s.page.limit,"offset":s.page.offset})
        }
        Messages { conversation, page } => {
            json!({"op":"messages","conversation":conversation,"limit":page.limit,"offset":page.offset})
        }
        Search {
            query,
            scope: s,
            shareable_only,
        } => {
            json!({"op":"search","project":s.project,"source":s.source,"since":s.since,"query":query,"shareable_only":shareable_only,"limit":s.page.limit,"offset":s.page.offset})
        }
        Context {
            project,
            query,
            conversation,
            budget,
            level,
            exclude,
            destination,
            retained,
            valid_minutes,
            confirm_shared,
        } => {
            if let Some(destination) = destination {
                json!({"op":"handoff","project":project,"query":query,"conversation":conversation,"budget":budget,"level":level,"exclude":exclude,
                    "destination":destination,"retained":retained,"valid_minutes":valid_minutes,"confirm_shared":confirm_shared})
            } else {
                json!({"op":"context","project":project,"query":query,"conversation":conversation,"budget":budget,"level":level,"exclude":exclude})
            }
        }
        ClearHandoffs {
            project,
            destination,
        } => json!({"op":"clear_handoffs","project":project,"destination":destination}),
        Move {
            conversation,
            project,
        } => json!({"op":"move","conversation":conversation,"project":project}),
        Sensitivity {
            conversation,
            sensitive,
        } => json!({"op":"sensitivity","conversation":conversation,"sensitive":sensitive}),
        Forget { conversation, .. } => json!({"op":"forget","conversation":conversation}),
        FileSensitivity { file, sensitive } => {
            json!({"op":"file_sensitivity","file":file,"sensitive":sensitive})
        }
        Files { project, page } => {
            json!({"op":"files","project":project,"limit":page.limit,"offset":page.offset})
        }
        Extract { file, path, .. } => json!({"op":"extract","file":file,"path":path}),
        ForgetFile { file, .. } => json!({"op":"forget_file","file":file}),
        Backup { path } => json!({"op":"backup","path":path}),
        Export { path, project, .. } => json!({"op":"export","path":path,"project":project}),
        Portable {
            path,
            project,
            kind,
            ..
        } => json!({"op":"portable","path":path,"project":project,"kind":kind}),
        VerifyPortable { path } => json!({"op":"verify_portable","path":path}),
        ImportPortable { path } => json!({"op":"import_portable","path":path}),
        Reconstruct { path, directories } => {
            json!({"op":"reconstruct","path":path,"directories":directories})
        }
        Incremental {
            path,
            base,
            project,
            ..
        } => json!({"op":"incremental","path":path,"base":base,"project":project}),
        VerifyIncremental { path, base } => {
            json!({"op":"verify_incremental","path":path,"base":base})
        }
        ImportIncremental { path, base } => {
            json!({"op":"import_incremental","path":path,"base":base})
        }
        SplitPortable {
            path,
            directory,
            part_mib,
            ..
        } => json!({"op":"split_portable","path":path,"directory":directory,"part_mib":part_mib}),
        JoinPortable {
            path, directory, ..
        } => json!({"op":"join_portable","path":path,"directory":directory}),
        Remember {
            project,
            source_conversation,
            claim,
        } => claim.request(
            json!({"op":"remember","project":project,"source_conversation":source_conversation}),
        )?,
        Revise { id, version, claim } => {
            claim.request(json!({"op":"revise","id":id,"version":version}))?
        }
        Memories { project, page } => {
            json!({"op":"memories","project":project,"limit":page.limit,"offset":page.offset})
        }
        Memory { id, history } => json!({"op":if history{"memory_history"}else{"memory"},"id":id}),
        Verify => json!({"op":"verify"}),
    };
    v.execute(req)
}

fn main() -> Result<()> {
    let result = run(Cli::parse())?;
    let mut out = io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, &result)?;
    writeln!(out)?;
    Ok(())
}
