# Project state

**0.1.0-alpha.1** is a developer preview. The first useful workflow spans the Rust CLI, SQLCipher, importers, bilingual search and verified recovery. The optional browser client is experimental. See [roadmap](../ROADMAP.md) and [next steps](NEXT_STEPS.md).

| Revision | Evidence |
| --- | --- |
| 22adfe0 | Bounded import readers and synthetic provider and legacy fixtures |
| 1bd8195 | Encrypted storage, recovery, CLI, Native Messaging and CI |
| 33bfe80 | macOS parent-directory fix, private file handling, [all Rust CI jobs passed](https://github.com/waseemsaher/Mnemos/actions/runs/52776217246) |
| 0cd11b0 | Bounded ranking, efficient recent context, paging regression, 29 Rust tests on Linux and [benchmarks](BENCHMARKS.md) |
| d57104d | [Manual extension workflow](extension/README.md), tested on Linux with isolated profiles |

Reproduce with `cargo test --workspace --locked` and [development checks](DEVELOPMENT.md). Use the [README](../README.md) for source installation and a complete fictional workflow. The CLI and host use the local data directory unless the owner specifies a vault path in the CLI. Schema 1 uses application ID 0x4d4e454d. The host protocol is version 1. Never use real backups for public tests.
