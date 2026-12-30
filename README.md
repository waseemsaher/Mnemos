![Mnemos • One Memory. Every AI.](docs/media/banner.svg)

# Mnemos

### One Memory. Every AI.

**Your AI can change. Your accounts can change. Your memory stays yours.**

Keep a searchable, encrypted copy of your AI conversations and project files on your own computer. Find a decision from an old chat, inspect the original messages, then prepare a short handoff for another account. You choose what leaves the vault.

[Try it](#quick-start) · [Import formats](docs/importers/README.md) · [Privacy](PRIVACY.md) · [Benchmarks](docs/BENCHMARKS.md) · [Roadmap](ROADMAP.md)

> **Developer alpha · v0.1.0-alpha.1**  
> The CLI and local storage engine are available from source. Use synthetic data while evaluating this release. Keep your original export and test recovery before relying on a backup. Mnemos has not had an independent security audit.

## What works today

| Workflow | Local behavior | What goes to an AI service |
| --- | --- | --- |
| Import | Read selected text, JSON, Markdown or supported ZIP exports in one transaction | Nothing |
| Organize | Group conversations by project, add aliases and store original files by SHA-256 | Nothing |
| Search | Find English and Arabic excerpts with source, role and timestamp when available | Nothing |
| Continue | Preview quoted, deduplicated excerpts within an estimated token budget | Only what you decide to paste yourself |
| Recover | Verify an encrypted snapshot, restore to a new file or export readable JSON | Nothing |

**Lightweight mode** uses Rust, SQLCipher, SQLite FTS5 and BM25. No GPU, model, API key, subscription, background server, browser login or internet connection is required after installation. The CLI exits when each command finishes. Mnemos adds no tokens to normal conversations. If you paste prepared text, the destination may count it as input and apply its own retention policy.

## Browser handoff

The optional extension opens only when you use it. Paste a passage, search one project, review the draft and copy approved text. It has no website permissions. [Set up your browser and native host](docs/extension/README.md).

| Find an earlier decision | Review what leaves the vault |
| --- | --- |
| ![Synthetic search in the browser popup](docs/extension/search.png) | ![Editable preview from the browser test](docs/extension/review.png) |

## Install from source

This is **waseemsaher/Mnemos**. Other, unrelated projects and packages use the same name. Use the URL below. Do not install an unverified registry package by name.

Install a current stable Rust toolchain with Cargo and a C compiler. Linux builds need OpenSSL development headers and pkg-config. On Arch Linux the relevant packages are `base-devel`, `openssl` and `rust` or a Rust toolchain installed with rustup. Windows and macOS build vendored OpenSSL. See [platform prerequisites and removal](docs/INSTALL.md).

```sh
git clone https://github.com/waseemsaher/Mnemos.git
cd Mnemos
cargo install --locked --path apps/cli
mnemos --version
```

The first build downloads dependencies. Use `cargo build --locked -p mnemos-cli` and run `target/debug/mnemos` if you prefer to keep the binary in this checkout.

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

The first search should find the decision to use SQLite offline. The context command prints a preview and links each excerpt to its original message ID. Estimates use UTF-8 bytes divided by three, rounded up. Actual model tokenization varies. Use `--exclude MESSAGE_ID` to omit a source or `--conversation ID` to focus on one thread. See [local API and limits](docs/API.md).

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

## Compatibility

| Component | Status | Scope of verification |
| --- | --- | --- |
| Rust CLI and vault | Developer alpha | [Linux, macOS and Windows CI](https://github.com/waseemsaher/Mnemos/actions/runs/52776217246) |
| JSON, JSONL, Markdown, TXT | Implemented | Synthetic imports and JSON round trips |
| ChatGPT and Claude export readers | Experimental | Synthetic export layouts only. No automatic account access |
| Legacy migration ZIP | Experimental | Synthetic BOM inventory, protected files and independent restore |
| Browser popup | Experimental | [Manual transfer](docs/extension/README.md) on Linux Chromium, Chrome for Testing and Firefox |
| Desktop | In development | Native application testing in progress |
| Other AI platforms | Manual | Read and paste plain text where permitted |
| MCP and local AI | Planned | No tools registered, model downloads or provider setup in this build |

Check the [format guide](docs/importers/README.md) for supported branches, omissions, limits and how to reproduce the large migration test. A provider export is a local snapshot. It does not synchronize an account or transfer provider-side settings.

## Architecture

```mermaid
flowchart LR
  Files[Selected local exports] --> Import[Bounded Rust readers]
  Import --> Core[Mnemos Core]
  CLI[CLI] --> Core
  Host[Optional native host] -->|Scoped requests| Core
  Core <--> DB[(SQLCipher vault)]
  DB --- FTS[Local and shareable FTS5 indexes]
  Core --> Preview[Quoted context preview]
  Core --> Backup[Encrypted snapshot]
  Core --> JSON[Explicit plaintext export]
```

[Design decisions](docs/DECISIONS.md) · [Threat model](SECURITY.md) · [Performance methodology](docs/BENCHMARKS.md)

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
There is no model runtime. Workload size, attachment sizes, desktop components and the rest of your system affect memory pressure. See measured results and limitations before relying on a specific hardware target.

## License

[Apache License 2.0](LICENSE). Third-party components retain their own licenses, including [SQLCipher](docs/licenses/SQLCipher.txt).
