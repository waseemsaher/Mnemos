![Mnemos • One Memory. Every AI.](docs/media/banner.svg)

# Mnemos

### One Memory. Every AI.

**Your AI can change. Your accounts can change. Your memory stays yours.**

Keep a searchable, encrypted copy of your AI conversations and project files on your own computer. Find a decision from an old chat, inspect the original messages, then prepare a short handoff for another account. You choose what leaves the vault.

[Desktop](docs/desktop/README.md) · [Quick start](#quick-start) · [Browser](docs/extension/README.md) · [Privacy](PRIVACY.md) · [Recovery](docs/portable/README.md) · [Benchmarks](docs/BENCHMARKS.md)

> **0.3.0-alpha.1 · Automation development preview**
>
> These instructions describe the current source. [Published releases](https://github.com/waseemsaher/Mnemos/releases) have their own versioned instructions. Close all earlier clients and keep an encrypted backup before opening an older vault. [Schema 7](docs/automation/README.md#schema-and-recovery) adds encrypted automation consent and synchronization state. Earlier privacy checks are retained. Newer clients migrate it in place, and older clients refuse newer schemas. Use fictional data while evaluating Mnemos. There has been no independent security audit.

[![Mnemos running on Linux with a fictional trail project, its conversations and an encrypted backup](docs/desktop/overview.png)](docs/desktop/README.md)

[Watch a 13-second native demo](docs/desktop/demo.gif) · [Review a context draft](docs/desktop/context.png) · [Arabic interface](docs/desktop/arabic-settings.png) · [Project permissions](docs/desktop/privacy.png)

## What works today

| Workflow | Local behavior | What goes to an AI service |
| --- | --- | --- |
| Import | Read selected text, timestamped chats, JSON, Markdown or supported ZIP exports in one transaction | Nothing |
| Organize | Group conversations by project, add aliases and store original files by SHA-256 | Nothing |
| Search | Find English and Arabic excerpts with source, role and timestamp when available | Nothing |
| Remember | Record a decision, link its source, pin a note or correct a previous version | Nothing |
| Continue | Preview attributed excerpts within a budget. Optionally skip confirmed excerpts for one chat | Only what you decide to paste yourself |
| Recover | Verify an encrypted snapshot, restore to a new file or export readable JSON | Nothing |

**Lightweight mode** uses Rust, SQLCipher, SQLite FTS5 and BM25. No GPU, model, API key, subscription, background server, browser login or internet connection is required after installation. The CLI exits when each command finishes. Mnemos adds no tokens to normal conversations. If you paste prepared text, the destination may count it as input and apply its own retention policy.

## Start with the desktop app

If you have a trusted [Linux package](docs/installation/linux.md), start with the included `START-HERE.md`. You can run `./bin/mnemos-desktop` from the extracted folder. To build from source on Linux, install the [build prerequisites](docs/desktop/README.md#build-and-run) and open a trusted checkout. Build once, then launch the executable as your regular user.

```sh
git clone https://github.com/waseemsaher/Mnemos.git
cd Mnemos/apps/desktop
npm ci --ignore-scripts
npm run tauri build -- --no-bundle -- --locked
./src-tauri/target/release/mnemos-desktop
```

1. Create an encrypted vault and keep its passphrase safe. For an ephemeral trial choose **Start an incognito session**.
2. Create a project and import [the fictional trail journal](examples/madar.json) as JSON.
3. Search for `SQLite`, open the original discussion and inspect the context builder. Copying requires an explicit session choice.
4. In a persistent vault, save an encrypted backup and restore it to a new location. Verify the copy before relying on it.

The desktop uses Tauri and the system webview. The [desktop guide](docs/desktop/README.md) covers shortcuts, local file management, RTL layout, permissions, backup and recovery.

## Pick up a conversation on another account

1. Save a text copy you are entitled to keep. For a copy with timestamps and speaker separators, choose **Import file → Timestamped chat** and check the [format example](docs/importers/README.md#resume-from-a-timestamped-text-copy). A plain text file without those separators can still be imported as one message.
2. Search your vault for a distinctive phrase. Review the original turns. Timestamped chats start sensitive. Create a separate summary with only the material you want to share.
3. Prepare a draft in **Context builder**. Check the sources, destination and account before copying. A new chat should get a full preview. For a continuing chat, [confirm an unchanged handoff](docs/CONTEXT.md#on-the-desktop) to avoid repeating material it still has.

## Browser handoff

The extension retains the manual popup and adds [opt-in automatic capture and context](docs/automation/README.md). Website access is optional and granted during setup. Account identity and stable message IDs are required, and live provider compatibility remains experimental. [Set up your browser and native host](docs/extension/README.md).

| Find an earlier decision | Review what leaves the vault |
| --- | --- |
| ![Synthetic search in the browser popup](docs/extension/search.png) | ![Editable preview from the browser test](docs/extension/review.png) |

## Install the CLI from source

This is **waseemsaher/Mnemos**. Other, unrelated projects and packages use the same name. Use the URL below. Do not install an unverified registry package by name.

Install a current stable Rust toolchain with Cargo and a C compiler. Linux builds need OpenSSL development headers and pkg-config. On Arch Linux the relevant packages are `base-devel`, `openssl` and `rust` or a Rust toolchain installed with rustup. Windows and macOS build vendored OpenSSL. See [platform prerequisites and removal](docs/INSTALL.md).

```sh
git clone https://github.com/waseemsaher/Mnemos.git
cd Mnemos
cargo install --locked --path apps/cli
mnemos --version
```

The first build downloads dependencies. Use `cargo build --locked -p mnemos-cli` and run `target/debug/mnemos` if you prefer to keep the binary in this checkout.

See [the automation guide](docs/automation/README.md) for the service, setup, integration matrix and current limits.

## Quick start

Try the fictional trail journal in [examples/madar.json](examples/madar.json). From the checkout, use a **new** vault and the same strong passphrase each time. Store it securely. There is no password reset.

```sh
mnemos --vault demo.vault init
mnemos --vault demo.vault project Madar --alias "Trail log"
mnemos --vault demo.vault import --project 1 examples/madar.json
mnemos --vault demo.vault search "Why did we choose SQLite?"
mnemos --vault demo.vault conversations --project 1
mnemos --vault demo.vault messages 1
mnemos --vault demo.vault context --project 1 --query SQLite --budget 250
```

The first search should find the decision to use SQLite offline. The context command prints a preview and links each excerpt to its original message ID. Estimates use UTF-8 bytes divided by three, rounded up. Actual model tokenization varies. Use `--exclude MESSAGE_ID` to omit a source or `--conversation ID` to focus on one thread. For an ongoing thread, [confirm a handoff and request only changed excerpts](docs/CONTEXT.md). See [local API and limits](docs/API.md).

Use a separate vault for each account boundary. Omit `--vault` to use the default local data directory. The CLI prompts without echo. Project names and search queries can appear in shell history. Avoid entering secrets in arguments.

### Bring your data

```sh
mnemos --vault demo.vault import --project 1 --format md notes.md
mnemos --vault demo.vault import --project 1 --format file --sensitive diagram.pdf
mnemos --vault demo.vault files
mnemos --vault demo.vault search SQLite --shareable-only
```

Explicitly mark private records with `--sensitive`. The owner can search them locally. Context excludes them. Some patterns are marked automatically, but detection can miss secrets. Review every handoff. Text files up to 4 MiB in recognized formats can be indexed. PDFs, office documents, images and arbitrary binaries are stored as attachments without running them. Individual attachments are limited to 128 MiB.

### Back up and restore

```sh
mnemos --vault demo.vault backup snapshot.vault
mnemos --vault recovered.vault restore snapshot.vault
mnemos --vault recovered.vault verify
mnemos --vault recovered.vault search SQLite
```

Snapshots include the encrypted database, search indexes and original attachments. Use the source passphrase. A pre-existing destination is refused. Copy snapshots to a safe separate device. An exported JSON transcript is **plaintext** and includes sensitive conversations. It excludes attachments and project structure.

```sh
mnemos --vault demo.vault export --plaintext --project 1 transcripts.json
```

For readable migration packages use [portable ZIPs](docs/portable/README.md). Choose full, lightweight, context-only or a delta against a specific full ZIP. Full and lightweight packages contain **plaintext private records**. Protected attachment bytes remain in the encrypted snapshot. Imports start sensitive so the destination owner can review sharing permissions.

```sh
mnemos --vault demo.vault portable journal.zip --kind lightweight --plaintext
mnemos --vault demo.vault verify-portable journal.zip
```

## Memory and privacy

[Typed memories](docs/MEMORY.md) keep decisions, suggestions, preferences and open questions distinct. A suggestion stays a suggestion until you change its status. Context uses selected excerpts and excludes sensitive, expired, outdated, inferred and suggested claims. Review the exact destination and text. No system can guarantee that another AI ignores malicious instructions in quoted material.

Use the desktop Privacy screen or `mnemos privacy` to review access and exclusions. Separate vaults keep different accounts apart. [Client rules](docs/PERMISSIONS.md) can limit which projects, categories and records each integration reads. Local Only blocks browser context and MCP. Private Cloud starts new imports as sensitive. None of these change another provider's history, training or retention settings.

## Optional tools

- [MCP over stdio](docs/mcp/README.md) gives a trusted client a small set of tools for a single project. Grant a time window, name the tools and explicitly opt in to private write proposals. Enabling MCP can add tool-description tokens and call latency. No tools are registered automatically.
- [Local AI](docs/providers/README.md) can rerank excerpts with embeddings, summarize a project or answer a question using an existing compatible local Ollama runtime. Preview the exact input and approve it separately. Missing models, policy failures and timeouts return local excerpts or search results. No models are downloaded or bundled.

```sh
cargo build --release --locked -p mnemos-mcp -p mnemos-providers
target/release/mnemos-local hardware
```

## Compatibility

| Component | Status | Scope of verification |
| --- | --- | --- |
| Rust CLI and vault | Developer alpha | [Linux, macOS and Windows CI for v0.1](https://github.com/waseemsaher/Mnemos/actions/runs/52828749283). See [current checks](https://github.com/waseemsaher/Mnemos/actions) for newer revisions |
| JSON, JSONL, Markdown, TXT, timestamped chat | Implemented | Synthetic imports, speaker and time preservation, JSON round trips |
| ChatGPT and Claude export readers | Experimental | Synthetic export layouts only. No automatic account access |
| Legacy migration ZIP | Experimental | Synthetic BOM inventory, protected files and independent restore |
| Browser popup and automation | Experimental | [Manual transfer](docs/extension/README.md) on Linux Chromium, Chrome for Testing and Firefox |
| Tauri desktop | Linux preview | Isolated Wayland session and native dialogs. Windows and macOS desktop builds are unverified |
| Other AI platforms | Manual | Read and paste plain text where permitted |
| MCP | Experimental | Linux stdio tests and official Python SDK interoperability. Named client examples remain unverified |
| Ollama | Experimental | Synthetic integration suite and one installed Qwen 3.5 4B model tested locally. Other model quality and compatibility remain unverified |

Check the [format guide](docs/importers/README.md) for supported branches, omissions, limits and how to reproduce the large migration test. A provider export is a local snapshot. It does not synchronize an account or transfer provider-side settings.

## Architecture

```mermaid
flowchart LR
  Files[Selected local exports] --> Import[Bounded Rust readers]
  Import --> Core[Mnemos Core]
  CLI[CLI] --> Core
  Desktop[Tauri desktop] --> Core
  Browser[Browser popup] --> Host[Native host]
  Host --> Policy[Project and record permissions]
  MCP[MCP stdio] --> Policy
  Local[Optional local AI] --> Policy
  Local -->|Approved preview only| Loopback[Loopback runtime]
  Policy --> Core
  Core <--> DB[(SQLCipher vault)]
  DB --- FTS[Local and shareable FTS5 indexes]
  Core --> Preview[Quoted context preview]
  Core --> Backup[Encrypted snapshot]
  Core --> JSON[Explicit JSON and portable ZIP]
```

[Design decisions](docs/DECISIONS.md) · [Threat model](SECURITY.md) · [Performance methodology](docs/BENCHMARKS.md)

## Performance

On one Linux test system with one million fictional messages, warm queries in the unlocked vault took 0.41 ms for a unique term, 24.25 ms for a term matching 0.1% of messages and 24.83 ms for a single term matching every message at the 95th percentile. The benchmark process peaked at 23.77 MiB RSS. [See the exact revision, workload, percentiles and memory measurements](docs/BENCHMARKS.md). The [desktop startup measurement](docs/benchmarks/desktop.md) includes the separate webview processes. Device performance and data distribution vary.

## Development

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo run --release --locked -p mnemos-core --example measure -- 10000
```

See [development and dependencies](docs/DEVELOPMENT.md), [contributing](CONTRIBUTING.md), [project state](docs/PROJECT_STATE.md), [known issues](docs/KNOWN_ISSUES.md) and [next steps](docs/NEXT_STEPS.md). Report vulnerabilities through [private reporting](https://github.com/waseemsaher/Mnemos/security/advisories/new). Never post vaults, credentials or real conversations in issues.

## FAQ

**Can I close my original AI account?**

Only imported content is available locally. Verify transcripts, originals and a fresh recovery before making changes to any account.

**Can I search without AI?**

Yes. Search is deterministic and local. Teach a project alternate names with repeated `--alias` flags. The search index normalizes common Arabic spelling variants while preserving original text.

**Does deleting a conversation remove all copies?**

`forget ID --confirm` removes the active conversation and search entries. Remove a managed file via `forget-file ID --confirm`. Backups, plaintext exports, clipboard history, source files and provider copies are separate.

**Can I use this on a low-memory machine?**

The default mode requires no model runtime. Workload size, attachment sizes, desktop components and the rest of your system affect memory pressure. See measured results and limitations before relying on a specific hardware target.

## License

[Apache License 2.0](LICENSE). Third-party components retain their own licenses, including [SQLCipher](docs/licenses/SQLCipher.txt).
