# Changelog

Versions follow SemVer. Pre-release builds are for evaluation. Keep original data and test a fresh restore.

## 0.3.0-alpha.1 · Automation developer preview

- Updated ChatGPT capture for paired turns and final answer bodies. Reconnect authorized open tabs, refresh desktop counts on focus and recognize explicit private notes in English and Arabic.
- Repaired setup for desktop-created custom vaults, with active-vault labeling, per-vault browser settings, capability negotiation and actionable connection errors. Added a separately acknowledged, default-off shared-account fallback for sites without a visible unique account email.

- Added encrypted per-origin/account/project consent, explicit source grants, incremental visible-message capture, edited-message revisions and deletion tombstones in schema 7.
- Preserve user-written context-marker examples in the composer. Only the exact attachment inserted by the active script is removed.
- Added a conservative offline user-statement extractor and scoped automatic lexical retrieval. Owner revisions remain protected. Broader extraction and vector automation remain unfinished.
- Added optional Chromium and Firefox background workers, setup, modular DOM adapters, reviewed/automatic composer attachment and a visible context panel. Live provider compatibility is unverified.
- Added a locked-at-start Unix service, native bridge, timed encrypted snapshots and optional systemd user setup. No service or model is installed automatically.
- Added desktop account status and pause controls, browser/service fixtures and migration/recovery checks. Local Ollama namespaces now support the existing installed model with bounded context and thinking disabled.

## 0.2.0-alpha.1 · Linux preview

- Schema 6 rechecks existing shareable records and removes newly protected file text from search. Close all older clients and make a verified encrypted snapshot with the previous version first.
- Added checks for common credential export paths, quoted assignments, environment variables and escaped JSON fields. Previously marked sensitive records stay private. Edited text still needs manual review.
- Kept a blocked browser output pipe from holding the vault open past its idle deadline. Identical portable memory imports also require review before sharing.
- Tested six interrupted Linux write operations, automatic rollback and safe retries using disposable data.

- Added [per-chat handoffs](docs/CONTEXT.md) on the desktop and CLI. A fresh preview includes earlier excerpts unless the owner confirms both an unchanged paste and continued retention in that chat.
- Added [timestamped text import](docs/importers/README.md#resume-from-a-timestamped-text-copy). Speaker changes and times survive import. These chats start sensitive and owner-searchable.
- Added Arabic popup navigation and on-demand recent projects. The popup and desktop check edited drafts for invisible direction controls and common private text patterns.
- Added an optional local AI desktop build with session modes and a native confirmation dialog. CLI and desktop approvals now include the privacy profile and recheck it after runtime preflight.
- Added user-level Linux installation and removal, a source-based packaging command, offline guides and recovery checks with compiled programs.
- Reduced broad keyword search work when the current index has no longer matching tokens. Recorded before and after [measurements](docs/BENCHMARKS.md) with schema 5.
- Added a Tauri desktop library with English and Arabic layouts, keyboard navigation, memory corrections, managed files, project search, explicit copy review and native backup dialogs.
- Added client permissions, expiring MCP grants, source and category exclusions, file revisions and restricted ranking. Install matching protocol 2 browser and native components together.
- Added plaintext portable full, lightweight, context-only, incremental and split packages. Imports stay private pending review. Protected originals require encrypted recovery.
- Added an optional stdio MCP server and opt-in loopback AI client with deterministic fallback. No provider is enabled automatically.
- Tightened protected-path handling, idle lock and in-memory session limits. Tested migration from earlier schemas. Back up with the earlier client before upgrading.
- Measured cold unlock, first search, repeated queries and client ranking with up to one million synthetic messages.

## 0.1.0-alpha.1

- Added encrypted vaults, in-memory sessions, projects, aliases and a short-lived CLI.
- Added bounded JSON, JSONL, text, Markdown, experimental provider and legacy ZIP readers, file deduplication and protected attachment handling.
- Added Arabic normalization, BM25 search over sensitivity-separated indexes, source-linked context previews, estimated budgets and deletion.
- Added encrypted snapshots, independent restoration, integrity verification and explicit plaintext transcript export.
- Added an experimental native messaging host and a manual Chromium and Firefox popup. No site or account access.
- Added Linux, Windows and macOS Rust CI, dependency checks, synthetic fixtures and reproducible benchmarks.
