# Automation milestone verification

Version 0.3.0-alpha.1 introduces schema 7. These checks concern a Linux development build. The implementation remains an experimental automation milestone. They do not certify current authenticated provider layouts or completion of the full roadmap.

## Paired-turn capture repair

A separate user-authorized Chromium troubleshooting session confirmed live ChatGPT capture, a matching service cursor and a visible desktop conversation after navigation. No prompts were submitted. The new explicit-note extractor and focus refresh were tested independently with fictional data. Live cross-provider delivery remains unverified.

The repair passed 134 Rust tests, 21 desktop tests and six extension tests. Chromium and Firefox exercised synthetic DOM layouts. A Chromium extension with a real native messaging client, Unix service and encrypted vault passed the synthetic automation suite, including connection to an already-open tab. The desktop focus test dispatches a window focus event after a second operation updates the test vault.

## Environment and boundaries

Linux x86-64, Rust 1.101, Node 26.15, Chromium 159 and Playwright Firefox 162.0.1. Browser tests use disposable profiles, fictional accounts, intercepted provider-shaped pages and blocked unrelated networking. Service checks use compiled executables and real SQLCipher storage. No personal vault, exported personal conversation or live cloud account was used. System service installation is checked in a temporary home, without enabling the real user's service.

## Coverage against the requested scenarios

| Scenario | Evidence and limits |
| --- | --- |
| 1. Preference capture and extraction | Rust and browser/service fixtures capture fictional English/Arabic user statements. Assistant text is never promoted by the automatic extractor. |
| 2. New-conversation retrieval | Chromium fixture starts a second conversation and checks the latest preference in the original draft, including preservation of user-written attachment-marker examples. |
| 3. Cross-provider delivery | ChatGPT-shaped to Claude-shaped and local Open WebUI-shaped fixtures, with explicit source grants. Live providers remain unverified. |
| 4. Changed facts | Browser edits a source statement and checks supersession. Core checks owner-edited claims and returning to previous facts. Broader semantic contradictions remain unfinished. |
| 5. Restart | Browser profile restart reconnects. Separate real service restart verifies persistence and starts locked. |
| 6. Disabled capture | Browser revocation followed by new rendered content leaves message count unchanged. |
| 7. Locked vault | Real service/core reject retrieval; browser stops attaching context. |
| 8. Isolation | Encrypted source/project grants, unknown-account denial, known-account renderer transition, unauthorized local port, local-only mode and restored-backup consent reset. |
| 9. Languages | Arabic, English, mixed text, code blocks and multibyte clipping in synthetic browser/core checks. |
| 10. Ollama and Open WebUI | One real installed Ollama generation with fictional data. WebUI DOM and HTTP-origin behavior are fixtures. No running Open WebUI server was available. |
| 11. Updates and interruption | Core batching, retries, stale cursor conflict, exact lost-ack replay, edits, duplicate suppression and bounded input. Browser adapters cover streaming markers. Not a live-provider large-history certification. |
| 12. Malicious stored content | Core retrieval treats source text as data, retains scoped filtering and sensitivity rules. Adapter fixtures exclude hidden content. No stored text can grant permissions or invoke a tool. This is not an independent prompt-injection audit. |

## Recorded checks

The root workspace passed formatting, strict Clippy and 132 tests. The desktop host passed default and optional local-AI checks. Its compiled renderer passed 20 Chromium workflows. The extension's six Node tests and adapter fixtures in Chromium and Firefox passed. The isolated installer passed 52 installation, rejection and preservation checks. The systemd unit passed `systemd-analyze --user verify` and refused overwriting an existing unit.

The real service integration passed scheduled encrypted backup, fresh restoration, restart, locking, revocation and 50 retrieval requests. Development measurements were approximately 18.4 MiB service RSS, 0% CPU during a two-second idle sample, 7.18 ms retrieval median and 8.26 ms p95. These are short synthetic measurements, not a sustained-load guarantee.

The installed Ollama 0.40.7 generated a fictional summary through Mnemos' preview and approval path using the existing namespaced Q4_K_M model. Generation took 10.03 seconds with a 2048-token context. Ollama reported a peak of 2,864,887,889 bytes in VRAM. The model unloaded afterward. `nvidia-smi` could not verify the GPU driver or identity. No model was downloaded. The existing model does not advertise embedding support.

Aggregate measurements are in [automation-linux.json](../benchmarks/automation-linux.json). Raw test logs remain local development files and are not distributed. See the [automation guide](README.md#reproduce-the-checks) for reproducible commands and [known issues](../KNOWN_ISSUES.md) for unfinished work.

## Selected-vault repair

The later setup repair passed 133 root Rust tests and strict Clippy. A new real Chromium extension/service fixture uses a non-default encrypted vault while a separate default vault stays empty. It checks stored vault selection after browser restart, per-vault grant isolation, separately acknowledged shared-profile capture without a visible account email, automatic retrieval, missing-acknowledgment denial and immediate revocation. Current ChatGPT UI inspection explained the missing identity marker; it did not certify live automatic capture. No private conversation or screenshot was included in test fixtures or commits.
