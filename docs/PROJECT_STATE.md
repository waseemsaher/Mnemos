# Project state

**0.3.0-alpha.1** is the local automation developer preview in progress. The [automation guide](automation/README.md) describes implemented behavior, provider fixtures and unfinished work. The [first public alpha](https://github.com/waseemsaher/Mnemos/releases/tag/v0.1.0-alpha.1) is the earlier CLI, native host and experimental browser workflow. Check [releases](https://github.com/waseemsaher/Mnemos/releases) for packaged revisions. There is no stable release.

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
| 44938bc, 3c3eec8, 3dea618 | Native idle deadline during blocked output, private duplicate memory imports and [credential paths](importers/README.md) |
| 03b5ccd, 4e947af | [Six interrupted writes](../scripts/check-recovery.py) and consistent LF and CRLF fixture generation on Windows |
| 8a15b5e | [Schema 6](../PRIVACY.md#upgrading-an-older-vault), upgrade rollback, old sensitive data and [measurements](BENCHMARKS.md) |
| da13ca1 | [Isolated Linux installation](installation/linux.md#verify-in-a-disposable-linux-environment), native clipboard and GTK restore checks |

## Published Linux preview

The [v0.2.0-alpha.1 prerelease](https://github.com/waseemsaher/Mnemos/releases/tag/v0.2.0-alpha.1) supplies the verified Linux archive built from `b53cbc27360bb2a43246234475fddcca6c6b8623`, its source, checksums, full Git recovery bundle and verification evidence. All six [CI jobs for that revision](https://github.com/waseemsaher/Mnemos/actions/runs/53016475037) passed, including Windows Rust. The final Linux acceptance pass verified 97 packaged files, both native browsers, all 20 renderer workflows in each browser, installation and native recovery. Both npm audits reported zero vulnerabilities at verification time. Read the release's `REVIEW.md` and `VERIFICATION.json` for exact results and limitations.

The [project handoff](PROJECT_HANDOFF.txt) explains the source layout, run and build instructions, recovery and remaining work. Its example checkout path must be replaced with your own. The archive remains an unsigned Linux developer preview. Back up older vaults before the schema 6 upgrade.

## Local verification

The Linux development suite with schema 6 passed formatting, strict Clippy and 122 root Rust tests. The compiled renderer passed 20 Playwright workflows with Chromium 159 and the Rust test bridge. Six extension tests passed. The native host worked with Chromium 159 and Playwright Firefox 162.0.1. The separate popup test exercised both builds with a simulated browser port and actual stdio host. These checks used the locked frontend versions. The CLI trace observed no Internet socket activity in the ordinary workflow. A real schema 5 synthetic vault created with the 6168cb3 binary upgraded to schema 6. The owner retained access and context omitted newly classified material.

A rehearsal with the 6168cb3 Linux archive checked all 96 files and ran the compiled programs including local provider preview and scoped MCP access. Both the packaged and installed desktop passed the bilingual Wayland workflow. The extended test verified clipboard contents before and after revocation, native GTK file pickers, fresh restoration, an unchanged snapshot digest and retained Local Only mode. The 52 installer checks used temporary homes. A 484 MiB synthetic ZIP, portable recovery, six interrupted writes and the [official MCP SDK check](mcp/README.md#verification) also ran on this package. No live models, cloud accounts, personal archives or real keyrings were used.

The earlier [CI run](https://github.com/waseemsaher/Mnemos/actions/runs/53014625642) passed the audit, browser, Linux desktop, Linux Rust and macOS Rust jobs. Windows generated a doubled carriage return in the transcript test input during checkout. Revision 4e947af makes both line ending examples explicit. Check the [current run](https://github.com/waseemsaher/Mnemos/actions) for the exact revision before publishing. Release archives require a fresh run of the [checklist](NEXT_STEPS.md).

## Automation development validation

The schema 7 development workspace passed 132 Rust tests and strict Clippy. The desktop renderer passed 20 Chromium workflows. The Unix service passed real encrypted persistence, timer backup and restore, lock, restart and revocation checks with synthetic data. Read the [automation verification record](automation/VERIFICATION.md) for browser fixture boundaries, measured local inference and unfinished functionality. Live cloud provider accounts were not tested.

## Setup repair after the first preview

The browser can explicitly select the same custom encrypted file as the desktop. Separate-account mode still requires unique visible identity. A default-off, separately acknowledged shared-account scope is available for providers without it. The repair passed 133 root tests and the custom-vault/shared-profile browser fixture. Actual provider capture requires the owner to unlock the selected vault and explicitly choose the sharing scope.

## Reproduce and continue

Use the [README](../README.md), [development checks](DEVELOPMENT.md), [known issues](KNOWN_ISSUES.md) and [next steps](NEXT_STEPS.md). The primary Rust workspace and Tauri use separate locks. Keep the host, browser extension, desktop and CLI at matching revisions. Current database schema is 7. Vault application ID is 0x4d4e454d. Supported older databases are migrated on unlock. Back up using the previous client before upgrading. Downgrade by restoring a pre-upgrade snapshot to a new location. Never use private data for public tests.
