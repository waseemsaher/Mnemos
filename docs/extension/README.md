# Mnemos in your browser

The experimental popup saves pasted text, searches the default local vault, and prepares editable context for another conversation. Its only browser permission is `nativeMessaging`. The extension has no page access, background worker, network client, clipboard reader running in the background, or model. Opening the popup starts a local Rust process. Closing the popup closes its port.

| Search an authorized project | Review a draft before copying |
| --- | --- |
| ![Arabic search returning a synthetic storage decision](search.png) | ![Editable continuation preview with a token estimate](review.png) |

Both images show the built Chromium popup page with a fictional encrypted vault.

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

1. Copy a short passage that you have permission to save. Open Mnemos, choose a session mode, unlock the default vault and select a project. With multiple projects you must pick one explicitly.
2. In **Save**, select **ChatGPT** or **Other**, type a title, and paste up to 128 KiB of text. The popup stores it as a manual transcript. It does not guess who wrote each message. Keep **Mark sensitive** checked to exclude this conversation from all extension searches and context. Uncheck only for text you want available for reuse. The core can still mark likely secrets sensitive.
3. In **Review & copy** mode, search for a keyword and select **Continue conversation**. Or open **Continue** directly to prepare a project-wide excerpt, optionally focused by keywords. Choose detail L0–L4 and a budget from 250 to 5,000 estimated tokens. Enter a destination app and account reminder. That label stays in the popup and cannot authenticate the destination.
4. Inspect the source list. Removing an item rebuilds the draft and can reveal other matching excerpts. Remove sources before making edits. Review the exact text, including any embedded instructions, and edit or delete unwanted lines. The estimate rounds UTF-8 byte count divided by three up to the next integer. Provider token counts can differ.
5. Press **Copy approved text**. Mnemos asks the core to recheck the original sources first. If the prepared context changed, generate a new preview. Paste manually into the intended conversation and check the receiving account before sending. If the browser blocks clipboard access, review and copy the selected text manually.

A clipboard manager or operating system can retain or synchronize copies. Closing the popup cannot clear those copies. Mnemos leaves external provider history, training, memory, and retention settings untouched. Pasting context into an AI service may incur token costs.

## Privacy boundaries

| Session mode | Search shareable text | Save pasted text | Prepare and copy context |
| --- | --- | --- | --- |
| Local only, default | Yes | Yes | No |
| Review & copy | Yes | Yes | Explicit approval |
| Incognito | Yes | No | No |

The mode applies to this popup session only. Incognito grants read-only access to existing shareable records. Browser private windows are disabled in the manifests. The popup never reads an AI account or a website. Keep personal and organizational data in separate vaults. Only projects permitted for the browser in the **default** vault appear after unlock, up to 500. The host rechecks [access](../PERMISSIONS.md) before each operation. The vault’s Local Only profile blocks browser context even in Review mode. For other vaults, use the desktop app or CLI.

The session locks on popup close, explicit **Lock**, or about two minutes after the last native operation. Typing alone does not extend the deadline. Select **Keep open** when the warning appears. Unsaved drafts are discarded on lock or project change. The host independently closes an idle port after 120 seconds. The browser can still retain data outside the extension's control, including crash reports or password manager entries. JavaScript memory cannot be reliably zeroized.

## Protocol and platform coverage

The [native host](../../crates/native-messaging/src) accepts length-prefixed UTF-8 JSON on standard input and output only. The four-byte unsigned length uses native byte order. Each frame is limited to 900 KiB. Protocol 2 returns the same save acknowledgment for new and duplicate entries. Install the host and popup from the same revision. The protocol allows a handshake, default-vault unlock with project listing, project-scoped search of at most ten hits, pasted text import, and shareable context. A conversation filter must match a hit in the last search. The host rejects arbitrary core operations, extra fields, paths, raw SQL, file access and backup commands. Browser IDs restrict browser-mediated launches. Local processes can spoof arguments, so an independent passphrase is still required. The Chromium manifest contains a public development identifier. It conveys no signing authority.

| Browser or adapter | Status | Verified scope |
| --- | --- | --- |
| Chromium 159.0.8154.58 on Linux | Experimental | Headless unpacked popup page, real host, unlock, import, Arabic search, context editing, clipboard write and paste, revocation, modes and lock |
| Firefox 159.0 Playwright build on Linux | Experimental | Temporary instrumented copy, real host, unlock, import, Arabic search, context preview and lock. Clipboard workflow unverified |
| Chrome, Brave, Edge | Planned runtime validation | Chromium build, per-user Linux manifest generation tested using temporary directories |
| ChatGPT | Manual only | Pasted synthetic transcript with a source label. Continuation uses clipboard and manual paste |
| Other providers | Generic text | User-pasted text. No account detection, site integration or automatic capture |

The [adapter declarations](../../apps/extension/src/adapters.ts) describe only manual capabilities. OpenAI's [terms](https://openai.com/policies/row-terms-of-use/) restrict automated extraction. The [Conversations API](https://developers.openai.com/api/reference/resources/conversations) describes developer-managed API conversations. For larger transfers, use the provider's [official export](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data) and the [core importer](../importers/). Availability depends on account and workspace policy. No live provider account was accessed in testing.

For registration details see [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging), [Firefox messaging](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging), [Mozilla native manifests](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests), [Edge native messaging](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging), and [Brave's browser paths](https://github.com/brave/bravebot/blob/main/docs/website/docs/customize/mcp/brave.md). Sandboxed browser distributions or nonstandard profile roots may require additional packaging. The script targets standard per-user locations.

## Verification and resource use

Run from the repository root after the build above. Set `CHROMIUM` and `FIREFOX` to browser executables on your system. The integration tests create temporary profiles, isolated homes, and a synthetic vault. Firefox uses a test-only install handler and driver in a temporary copy to open and exercise the popup. The distributed build contains neither script. These tests use popup pages, without automating toolbar placement or store installation.

```sh
cargo test --locked -p mnemos-native-messaging
cd apps/extension
npm test
export MNEMOS_BIN_DIR=../../target/release
CHROMIUM=/usr/lib/chromium/chromium npm run test:browser
FIREFOX=/usr/bin/firefox npm run test:firefox
CHROMIUM=/usr/lib/chromium/chromium npm run bench:browser
```

The [benchmark](../../apps/extension/scripts/benchmark.mjs) alternates the order of six pairs of fresh headless Chromium profiles with and without the unpacked extension. It sums Linux proportional set size (PSS) for browser-reported processes one second after warming up a synthetic text field, **before opening the popup**. A separate process bench launches the optimized host over stdio, unlocks an encrypted one-message fixture, repeats an Arabic search and context request 100 times, then measures idle CPU and resident set size (RSS).

Measured on Linux 7.3.6-17-omarchy, Ryzen 5 5625U, 15,324 MiB RAM, Chromium 159.0.8154.58 with GPU disabled, Node.js 26.15.0 and Rust 1.101.0. These results are one development run on a shared machine.

| Measurement | Observed |
| --- | --- |
| Paired whole-browser PSS differences, KiB | −545, +1,776, −401, +1,203, +11,011, +1,128 |
| Mean PSS difference, popup closed | +2,362 KiB |
| Keydown to input p50 / p95 / p99, 1,200 events each | Baseline 0.1 / 0.3 / 0.3 ms. Installed 0.1 / 0.2 / 0.3 ms |
| Native host RSS, idle / peak | 12,856 / 12,856 KiB |
| Native host quiet CPU interval | 0 recorded ticks at 100 Hz in 5.39 s |
| Host spawn to handshake, one sample | 15.58 ms |
| Warm search round trip p50 / p95 / p99 | 0.195 / 0.285 / 0.338 ms |
| Warm context round trip p50 / p95 / p99 | 0.181 / 0.267 / 0.312 ms |

Whole-browser variance can move the paired difference in either direction. Keyboard event timing excludes rendering and real provider pages. Zero reported CPU ticks means usage was below measurement resolution. The tiny fixture measures local IPC and warm queries. Run larger [core benchmarks](../BENCHMARKS.md) before drawing conclusions about large collections. Popup-open browser memory, real-world site latency and non-Linux performance remain unmeasured.
