# Mnemos in your browser

The popup preserves manual capture, search and reviewed copying. Version 0.3 adds an [optional automation worker and provider adapters](../automation/README.md). The required permissions are nativeMessaging, storage and scripting. Website origins remain optional and are requested through setup. Automatic capture and attachment require separate encrypted grants. There is no network client or model in the extension. A regular popup port remains independent of page scripts. The optional service bridge keeps the vault session outside the popup's lifetime.

| Search in Arabic | Review a draft in English |
| --- | --- |
| ![Arabic search returning a synthetic storage decision](search-ar.png) | ![Editable continuation preview with a token estimate](review.png) |

Both images show the built Chromium popup page with a fictional encrypted vault. See the [English search view](search.png) for the same result. Package `0.3.0-alpha.1` uses numeric manifest version `0.3.0` in both browsers and exposes the full prerelease label in Chromium’s `version_name`.

## Automatic memory setup

Open **Automatic memory** in the popup. The setup page has its own English and Arabic switch and remembers the language locally. The vault and connections appear beside the website settings on larger screens. Open WebUI port controls appear only for local sites.

When the selected vault is already unlocked in the background service, **Continue with recent projects** lists up to three projects available in the session. Choose **Unlock another vault or show all projects** for the full list or to change files. The popup’s manual unlock uses the default vault. Use the setup page for custom files.

Selecting a different site clears the shared-account checkbox. Inspect the site again and verify the destination before saving. Review mode lets you inspect the proposed memory before attaching it. See [account scope and consent](../automation/README.md) before enabling any sharing.

## Build and install on Linux

Use a trusted checkout in a directory only you can modify. Start at the repository root with the [core prerequisites](../../README.md), Node.js 22 or newer, and npm. The installed extension needs neither Node.js nor an open desktop window.

```sh
cargo build --locked --release -p mnemos-cli -p mnemos-native-messaging
cd apps/extension
npm ci --ignore-scripts
npm run build
node scripts/register.mjs chromium ../../target/release/mnemos-native
```

Change `chromium` to **one** of `chrome`, `brave`, `edge`, or `firefox` for that browser. Registration writes one user-level manifest, refuses to overwrite an existing file, and prints its location. The manifest points to the absolute binary path. Keep both the release executable and the unpacked extension in trusted directories. A malicious replacement could steal the passphrase. For a durable installation, copy the executable to a private directory such as `~/.local/bin` and register that copy instead.

If the **default vault** is new, first create it and a project in the desktop app or run these commands from the repository root. Skip initialization for an existing vault. The popup cannot open a custom path.

```sh
target/release/mnemos init
target/release/mnemos project Orbit
```

1. In Chromium, open `chrome://extensions`, enable developer mode, select **Load unpacked**, and choose `apps/extension/dist/chromium`. Verify the extension ID is `domodghcdamfepclcnnnhfomlndmpibp`.
2. For Firefox, use `about:debugging` → **This Firefox** → **Load Temporary Add-on** and choose `apps/extension/dist/firefox/manifest.json`. The development installation ends at restart. Its ID is `{46c37ba8-f641-401c-beb3-aaf4299536fd}`.
3. Open the Mnemos toolbar popup. **Connected** means the local host answered the protocol handshake. Check the extension ID and installation before entering your vault passphrase. There is no browser sign-in.

For Windows, automatic registration is unavailable. `node scripts/register.mjs chrome PATH_TO_HOST.exe --print` prints the manifest for manual setup. Follow the browser's native messaging guide linked below for its per-user registry key. Windows and macOS registration have not been runtime-tested here. The macOS paths for Brave and Chrome share a manifest.

**Remove or move the installation.** Remove the extension from the browser and run `node scripts/register.mjs chromium --remove` from `apps/extension`, using the same browser argument as installation. This removes only the recognized hosting manifest. Delete a separately installed host executable when no browser uses it. The vault and backups remain. To move the host, unregister it and register the new executable. Disable the extension at any time in the browser's extension manager.

## Continue work

The popup starts in Arabic for an Arabic browser locale and in English otherwise. Press **العربية** or **English** to switch languages without changing the draft. The selection lasts until the popup closes. Interface direction follows the language, while searches, titles and transcripts use each field’s text direction.

1. Copy a passage that you have permission to save. Open Mnemos, choose a session mode and unlock the default vault. With multiple projects you must pick one explicitly. Select from the list or press **Recent projects** to request up to three permitted projects ordered by recent activity. Use Tab and Enter to select a suggestion. There is no periodic refresh.
2. In **Save**, select **ChatGPT** or **Other**, type a title, and paste up to 128 KiB of text. The popup stores it as a manual transcript. It does not guess who wrote each message. Keep **Mark sensitive** checked to exclude this conversation from all extension searches and context. Uncheck only for text you want available for reuse. The core can still mark likely secrets sensitive.
3. In **Review & copy** mode, search for a keyword and select **Continue conversation**. Or open **Continue** directly to prepare a project-wide excerpt, optionally focused by keywords. Choose detail L0–L4 and a budget from 250 to 5,000 estimated tokens. Enter a destination app and account reminder. That label stays in the popup and cannot authenticate the destination.
4. Inspect the source list. Removing an item rebuilds the draft and can reveal other matching excerpts. Remove sources before making edits. Review the exact text, including any embedded instructions, and edit or delete unwanted lines. The estimate rounds UTF-8 byte count divided by three up to the next integer. Provider token counts can differ.
5. Press **Copy approved text**. Mnemos checks the current privacy profile and asks the core to rebuild the original context. Changed sources or profile require a new review. The popup also blocks oversized drafts, invisible direction controls and some email and credential patterns. Inspect all text yourself because pattern checks miss some secrets. Paste manually into the intended conversation and check the receiving account before sending. If the browser blocks clipboard access, review and copy the selected text manually.

A clipboard manager or operating system can retain or synchronize copies. Closing the popup cannot clear those copies. Mnemos leaves external provider history, training, memory, and retention settings untouched. Pasting context into an AI service may incur token costs.

## Privacy boundaries

| Session mode | Search shareable text | Save pasted text | Prepare and copy context |
| --- | --- | --- | --- |
| Local session, default | Yes | Yes | No |
| Review & copy | Yes | Yes | Explicit approval |
| Incognito | Yes | No | No |

These session choices apply **within** the vault’s [current access rules](../PERMISSIONS.md). Incognito grants read-only access to existing shareable records. Browser private windows are disabled in the manifests. The popup never reads an AI account or website. Keep personal and organizational data in separate vaults. Only the **default** vault is accessible from the popup. Use the desktop app or CLI for other vaults.

| Vault setting or project rule | Effect in the popup |
| --- | --- |
| Standard | The session mode and project rules determine available actions. |
| Private Cloud | New saves are sensitive. The checkbox stays checked. Existing records keep their settings. No cloud connection is opened. |
| Local Only | Context preparation and approved copying are blocked even in Review mode. Permitted searches and saves still work. |
| Read-only browser grant or excluded conversation category | Save is hidden. A notice explains the restriction. Searches respect exclusions. |
| Denied, pending approval, expired or unavailable project | The project is omitted at unlock. If access is lost during use, the next request for that project locks the popup. Check browser permissions before reconnecting. |

Unlock loads up to 500 permitted project names. Recent suggestions are limited to projects both in that list and still permitted when requested. Reconnect to refresh the full list. The core rechecks each search, save and context request. Changes cannot retract text that has already been displayed or copied.

Closing the popup, pressing **Lock** or leaving it idle for about two minutes clears application drafts. Unsaved drafts are also discarded on project change. Typing alone does not extend the deadline. Select **Keep open** when the warning appears to recheck the selected project and any open preview. The browser timer locks after 115 seconds and the native host independently closes an idle port after 120 seconds. The vault thread keeps its own deadline even when a browser pauses halfway through a request or stops reading a response. The browser can still retain data outside the extension’s control, including crash reports or password manager entries. JavaScript memory cannot be reliably zeroized.

## Protocol and platform coverage

The [native host](../../crates/native-messaging/src) accepts length-prefixed UTF-8 JSON on standard input and output only. The four-byte unsigned length uses native byte order. Each frame is limited to 900 KiB. Protocol 2 returns the same save acknowledgment for new and duplicate entries. Install the host and popup from the same revision. The protocol allows a handshake, default-vault unlock with project listing, recent suggestions, project policy lookup, project-scoped search of at most ten hits, pasted text import and shareable context. After unlock, `recent_projects` returns only IDs and names. `project_info` accepts one project ID and returns `id`, `privacy`, `access`, `can_import` and `can_context`. These flags include session restrictions. A conversation filter must match a hit in the last search. The host rejects arbitrary core operations, extra fields, paths, raw SQL, file access and backup commands. Browser IDs restrict browser-mediated launches. Local processes can spoof arguments, so an independent passphrase is still required. The Chromium manifest contains a public development identifier. It conveys no signing authority.

| Browser or adapter | Status | Verified scope |
| --- | --- | --- |
| Chromium 159.0.8154.58 on Linux | Experimental | Headless unpacked popup page, real host, English and Arabic, keyboard project suggestions, import, search, context editing, clipboard write and paste, live access changes, profiles, modes and simulated idle timeout |
| Firefox 159.0 Playwright build on Linux | Experimental | Temporary instrumented copy, real host, English and Arabic, recent suggestions, read-only access, import, search, context preview and lock. Clipboard workflow unverified |
| Chrome, Brave, Edge | Planned runtime validation | Chromium build, per-user Linux manifest generation tested using temporary directories |
| ChatGPT | Manual only | Pasted synthetic transcript with a source label. Continuation uses clipboard and manual paste |
| Other providers | Generic text | User-pasted text. No account detection, site integration or automatic capture |

The [adapter declarations](../../apps/extension/src/adapters.ts) describe only manual capabilities. OpenAI's [terms](https://openai.com/policies/row-terms-of-use/) restrict automated extraction. The [Conversations API](https://developers.openai.com/api/reference/resources/conversations) describes developer-managed API conversations. For larger transfers, use the provider's [official export](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data) and the [core importer](../importers/). Availability depends on account and workspace policy. No live provider account was accessed in testing.

For registration details see [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging), [Firefox messaging](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging), [Mozilla native manifests](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests), [Edge native messaging](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging), and [Brave's browser paths](https://github.com/brave/bravebot/blob/main/docs/website/docs/customize/mcp/brave.md). Sandboxed browser distributions or nonstandard profile roots may require additional packaging. The script targets standard per-user locations.

## Verification and resource use

For an offline popup check, build the CLI and native host, install the extension's development dependencies and make the matching Playwright Firefox build available. Run `npm run test:popup` from `apps/extension`. This exercises both compiled popups in Firefox. A test adapter connects the popup to a real native host over framed standard input and output. The test checks bilingual text, denied and read-only projects, import, retrieval, draft warnings and lock. It uses a disposable home and rejects external resource requests. It does not test add-on registration or access to the OS clipboard. Keep the installed-browser checks below as separate gates.

To check a trusted extracted archive, set `MNEMOS_BIN_DIR` to its absolute `bin/` directory and `MNEMOS_EXTENSION_DIR` to its absolute `extension/` directory. Run `node tests/popup.mjs` from the extension source directory. The test driver and test adapter are excluded from the distributed extension.

Run from the repository root after the build above. Set `CHROMIUM` and `FIREFOX` to browser executables on your system. The integration tests create temporary profiles, isolated homes, and a synthetic vault. Firefox uses a test-only install handler and driver in a temporary copy to open and exercise the popup. The distributed build contains neither script. These tests use popup pages, without automating toolbar placement or store installation. Chromium advances the page clock to test the lock warning and expiration. Set `MNEMOS_SCREENSHOTS` to an empty output directory for the Chromium test to capture the synthetic popup views.

```sh
cargo test --locked -p mnemos-native-messaging
cd apps/extension
npm test
export MNEMOS_BIN_DIR=../../target/release
CHROMIUM=/usr/lib/chromium/chromium npm run test:browser
FIREFOX=/usr/bin/firefox npm run test:firefox
CHROMIUM=/usr/lib/chromium/chromium npm run bench:browser
```

The [benchmark](../../apps/extension/scripts/benchmark.mjs) alternates the order of six pairs of fresh headless Chromium profiles with and without the unpacked extension. It sums Linux proportional set size (PSS) for browser-reported processes one second after warming up a synthetic text field, **before opening the popup**. A separate test launches the optimized host over stdio and unlocks an encrypted one-message fixture. Each of 100 iterations requests recent projects, runs an Arabic search and prepares context. Search and context each include one additional policy check over stdio as performed by the popup. The test then measures idle CPU and resident set size (RSS).

Measured on Linux 7.3.6-17-omarchy, Ryzen 5 5625U, 15,324 MiB RAM, Chromium 159.0.8154.58 with GPU disabled, Node.js 26.15.0 and Rust 1.101.0. These results are one development run on a shared machine.

| Measurement | Observed |
| --- | --- |
| Paired whole-browser PSS differences, KiB | +8,330, +1,001, −386, +1,432, +625, +306 |
| Mean PSS difference, popup closed | +1,885 KiB |
| Keydown to input p50 / p95 / p99, 1,200 events each | Baseline 0.4 / 0.7 / 1.1 ms. Installed 0.4 / 0.8 / 2.0 ms |
| Native host RSS, idle / peak | 12,644 / 12,644 KiB |
| Native host quiet CPU interval | 0 recorded ticks at 100 Hz in 5.00 s |
| Host spawn to handshake, one sample | 11.75 ms |
| Warm recent projects p50 / p95 / p99 | 0.321 / 0.609 / 1.702 ms |
| Warm policy check and search p50 / p95 / p99 | 2.365 / 3.370 / 3.852 ms |
| Warm policy check and context p50 / p95 / p99 | 1.333 / 2.026 / 3.657 ms |

Whole-browser variance can move the paired difference in either direction. The installed browser had a higher p99 in this run. Keyboard event timing excludes rendering and real provider pages. This sample cannot establish the cause of the difference or rule out a typing delay. Zero reported CPU ticks means usage was below measurement resolution. The tiny fixture measures local IPC and warm queries. Run larger [core benchmarks](../BENCHMARKS.md) before drawing conclusions about large collections. Popup-open browser memory, real-world site latency and non-Linux performance remain unmeasured.
