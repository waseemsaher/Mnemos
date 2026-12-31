# Project state

**0.2.0-alpha.1** is the desktop developer preview in progress. The [first public alpha](https://github.com/waseemsaher/Mnemos/releases/tag/v0.1.0-alpha.1) is the earlier CLI, native host and experimental browser workflow. Check [releases](https://github.com/waseemsaher/Mnemos/releases) for packaged revisions. There is no stable release.

## Verified work

| Revision | Evidence |
| --- | --- |
| 4018228 | v0.1 encrypted storage, imports, CLI, project search and fresh recovery. [Three-platform Rust CI and browser checks](https://github.com/waseemsaher/Mnemos/actions/runs/52828749283) |
| 14a0fa1, 7af9194 | [Portable archives](portable/README.md), split volumes, incremental exports, reconstruction and versioned claims |
| 781e67a | [Typed memory](MEMORY.md) with provenance, corrections, history and expiration |
| c2c9539 | [Optional inference](providers/README.md), local policy checks, preview and fallback tests with a fictional runtime |
| 27b0498, 5f9bef5, e7143d3 | [Desktop](desktop/README.md), browser protocol 2 and [client permissions](PERMISSIONS.md). [Linux desktop and browser, all three Rust jobs and audit passed](https://github.com/waseemsaher/Mnemos/actions/runs/52830735902) |
| 282bf69 | [Opt-in stdio MCP](mcp/README.md), SDK checks, expiring grants and controlled private proposals |
| 500d9f1, b087c2b, b91276b | Protected paths, provider branches, file versions, incognito limits and restricted ranking |
| f75e040 | Native Privacy screen, revalidation before copy and timer independent of the worker. 10 Rust host tests and 12 Playwright tests on Linux |
| 8561aaa | [Measurements](BENCHMARKS.md) through one million synthetic messages with a 512 MiB address-space limit |
| 364612e, 140db1e, 5a3dd74 | [Linux installation](installation/linux.md), package builder, offline guides, executable and recovery tests |
| 7ec0f11, 9301030 | [Confirmed handoffs](CONTEXT.md) and bilingual retrieval with project aliases, exclusions and a per-chat retention choice |
| 16f8c6b, bbb64af | Bilingual [browser popup](extension/README.md), on-demand recent projects and a renderer check with the real native host |
| 9addafe, 65ecb20 | [Linux startup measurements](benchmarks/desktop.md) and the opt-in desktop local AI build |
| 6d06c03 | [Timestamped text copies](importers/README.md#resume-from-a-timestamped-text-copy) with speaker, time and default sensitivity |
| 702cfdd, c293b5e, edd34a6 | Profile-bound local approvals, edited draft checks and rejection of contradictory provider status replies |
| 7216411 | [Schema 5 benchmarks](BENCHMARKS.md) and equivalent search results with a dictionary check for longer terms |

## Local verification

The Linux development run through `edd34a6` passed formatting, strict Clippy and 106 root Rust tests. Seven additional tests stopped when the restricted environment denied their loopback listeners. The offline subset passed separately, including the new provider policy and consent tests. Both desktop configurations passed strict Clippy and their native tests, 11 by default and 15 with `local-ai`. One test entry point per configuration is reserved for the renderer harness.

All 20 desktop workflows passed with Firefox 159 on the compiled renderer and the Rust test bridge. Five extension tests passed. Both popup artifacts at `bbb64af` passed the separate Firefox renderer check with a simulated browser adapter and real native host. These local runs used an available Playwright core 1.65.2 and its matching browser. CI retains the locked frontend versions. Both Rust dependency checks used cached advisory data. The [MCP interoperability test](mcp/README.md#verification) passed with cached Python SDK 2.3.0 in both protocol modes.

The latest installed-browser checks, native Wayland session, installer, CLI system call trace and online npm advisory checks need a normal test environment. The sandbox restricted sockets, tracing, directory ownership and registry resolution. The [native demo](desktop/demo.gif) and earlier native results are historical evidence. See [remaining checks](NEXT_STEPS.md) before publishing an archive.

## Reproduce and continue

Use the [README](../README.md), [development checks](DEVELOPMENT.md), [known issues](KNOWN_ISSUES.md) and [next steps](NEXT_STEPS.md). The primary Rust workspace and Tauri use separate locks. Keep the host, browser extension, desktop and CLI at matching revisions. Current database schema is 5. Vault application ID is 0x4d4e454d. Supported older databases are migrated on unlock. Back up using the previous client before upgrading. Downgrade by restoring a pre-upgrade snapshot to a new location. Never use private data for public tests.
