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

The Linux development run through the file and ranking changes passed 90 root Rust tests, strict Clippy and the CLI network trace. Later work should rerun the locked test matrix. The [native demo](desktop/demo.gif) uses fictional data in an isolated session.

## Reproduce and continue

Use the [README](../README.md), [development checks](DEVELOPMENT.md), [known issues](KNOWN_ISSUES.md) and [next steps](NEXT_STEPS.md). The primary Rust workspace and Tauri use separate locks. Keep the host, browser extension, desktop and CLI at matching revisions. Current database schema is 5. Vault application ID is 0x4d4e454d. Supported older databases are migrated on unlock. Back up using the previous client before upgrading. Downgrade by restoring a pre-upgrade snapshot to a new location. Never use private data for public tests.
