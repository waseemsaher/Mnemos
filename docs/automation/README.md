# Automatic memory developer preview

Version 0.3.0-alpha.1 adds an opt-in automation path to the existing application. The manual desktop, popup, CLI, MCP and local provider workflows remain available. This is a development milestone with synthetic browser coverage. It does not complete the proposed automatic memory roadmap.

## Setup repair: selected vault and shared-account option

The setup form now accepts an absolute path to the same custom vault open in the desktop. Blank selects the original default vault. It shows the active filename after unlocking, and browser settings are partitioned by selected path. Opening a missing path or using the wrong passphrase does not create a vault. Passphrases are never persisted in browser storage. A repaired service advertises the `vault_selection` capability; older services produce an actionable restart message.

Account separation remains the default. Some live provider layouts expose no unique account email on the normal page, so the separate-account gate cannot safely capture there. The optional **Share one memory scope across ALL accounts on this website in this browser profile** checkbox is a different, deliberately broader permission. It is unchecked by default and requires explicit acknowledgment and Save consent. A random per-origin browser-profile identifier replaces email detection only in that mode. All accounts at that origin then share the selected project and authorized memory sources. Other browser profiles, origins, vaults and projects remain separate unless independently authorized. Revoke stops capture and context. Do not enable it when accounts on the selected website must remain isolated.

## What runs

The extension can observe visible messages on an enabled origin, identify a visible account, wait for a streaming marker to clear and the DOM to settle, and synchronize messages with stable identifiers. The encrypted core preserves roles, visible timestamps, branches when exposed, edited-message revisions and source identity. Repeated snapshots and acknowledged batches are idempotent. A stale tab cannot replace a newer differing snapshot without a revision conflict. A lost acknowledgement can be retried when its messages already match. Visible transcripts are bounded to 10,000 messages and 8 MiB per scan, with at most 100 messages and roughly 300 KiB per transport batch. Use a supported historical export for larger or unloaded histories.

The offline extractor recognizes short, single-line first-person preference, hardware, operating-system and project statements in English and Arabic. Short explicit notes starting with “Remember”, “Please remember”, “تذكر”, “احفظ” or “افتكر” can span multiple lines within 1,024 UTF-8 bytes. They are private working memories with stated status. This does not change the source transcript’s sharing rules. On resync the service can pick up previously skipped explicit notes when extraction is enabled. Deleted notes remain suppressed. It ignores assistant responses. Extracted records are attributed, versioned user statements with confidence 70, not confirmed facts. Comparable preference slots can supersede older statements. Different preference categories and owner revisions are preserved. Returning to an earlier automatically managed statement reactivates its version history. Broader extraction, clustering, semantic contradiction reasoning and automatic project classification remain future work. A configured account currently has one fixed project. When an account or SPA conversation changes, capture waits for previously observed message IDs to disappear before accepting the new renderer. Sites that reuse message IDs or do not replace the old renderer may remain paused and require a reload.

Automatic retrieval uses the existing scoped lexical/BM25 engine with explicit account source filters, a small Arabic/English hardware vocabulary, stop-word filtering and a context budget. It does not fall back to the entire vault. Non-sensitive manual records require their own checkbox. Semantic embeddings are available through the existing optional provider APIs, but this automation path does not yet maintain a persistent vector index or schedule embedding jobs. No embedding model is bundled or downloaded.

In Review mode, relevant context appears in the page panel and Attach inserts it into the composer. In Automatic mode, insertion follows a pause in typing under an explicit grant. The original prompt is retained, the attachment is visible, and the user can inspect or remove it. The extension does not click Send, synthesize Enter or submit a form. A quick send can occur before retrieval finishes. Rich editors must accept normal input events. An unsupported editor needs the retained manual fallback.

Incognito tab messages are rejected by the background worker. Explicit temporary-chat URL flags and visible private-chat markers pause capture and context. Other provider-specific private modes may not expose a recognized marker. Use Pause this tab or revoke the account before entering private content. This does not delete earlier observations.

## Checking a capture

Open the same vault in the desktop and the extension. In Settings, Automatic memory reports separate counts for conversations and extracted notes. A conversation can be saved with zero notes. Return to the project to see Recent conversations. The desktop refreshes the library on window focus. After a service restart, unlock the extension session again. The extension checks already-open permitted tabs on unlock. Only rendered messages can be captured. A hidden, unloaded or unfinished response may be missing.

## Provider integration matrix

| Provider | Adapter | Evidence | Important gate |
| --- | --- | --- | --- |
| ChatGPT | Legacy message IDs or turn keys paired with speaker, visible prompts and final responses | Chromium/Firefox fixtures and a live Chromium capture check | Use a visible account email or explicitly opt into sharing a browser profile across accounts |
| Claude | User/assistant elements, code, chat route, rich composer | Chromium/Firefox DOM fixtures and authorized cross-provider fixture delivery | Stable element IDs and visible account email required |
| Gemini | User queries, model responses, code and app route | Chromium/Firefox DOM fixtures | Visible Google account label and stable element IDs required |
| DeepSeek | Modular role/markdown/streaming selectors | Chromium/Firefox DOM fixtures | Actual deployed selectors and account controls require live validation |
| Open WebUI | Local origins, message IDs, code, chat route and composer | Chromium/Firefox DOM fixtures | Explicit local port and visible account email required. No live Open WebUI server was available at ports 3000 or 8080 |
| Other sites | Adapter registry in capture-dom.ts | No compatibility claim | Implement and validate a bounded adapter before adding origin permission |
| Ollama | Existing scoped local client, including namespace/name:tag | Real installed model with a synthetic vault | Local cloud-disabled status, installed model metadata and explicit approval |
| MCP | Existing scoped stdio interface | Prior SDK suite and core regression tests | No automatic registration or named-client compatibility claim |

The automated suite uses synthetic pages. Separately, live ChatGPT troubleshooting verified capture into a desktop vault. Live note extraction and delivery have not been verified. Synthetic fixture origins were pregranted in a temporary extension copy to test the rest of the pipeline. The production browser permission prompt is separate. Page markup changes, virtualized messages and missing identifiers can pause capture. Provider adapters are experimental.

Account identification reads a unique email from a visible account-specific control and hashes it locally. It does not read cookies, local storage, authentication tokens, hidden application state or unrelated pages. It pauses when identity is absent or ambiguous. Some account menus close while typing, so this conservative gate can interrupt the intended configure-once experience. A display name alone is not treated as proof of account identity. The page itself supplies this visible identity. This is not cryptographic provider authentication.

## Build and start

Follow the normal Linux prerequisites in ../INSTALL.md. From a trusted checkout, build the tools and extension.

```sh
cargo build --workspace --locked
(cd apps/extension && npm ci --ignore-scripts && npm run build)
```

Start the optional service from a regular desktop login with a private XDG_RUNTIME_DIR.

```sh
./target/debug/mnemos-service
```

It listens on an owner-only Unix socket at $XDG_RUNTIME_DIR/mnemos/service.sock. It starts locked. It does not require a visible desktop window. The explicit Lock control drops the vault, and inactivity locks it after 900 seconds by default. Capture activity extends that interval. Status polling and automatic retrieval do not. The --idle-seconds option accepts 30 through 86400 seconds. An unlock after a service restart or expiry is required. Automatic OS keyring provisioning is not implemented.

Register the service bridge instead of the per-popup native host. Remove an existing registration with the matching helper before selecting a different host. The helper refuses to overwrite another file.

```sh
(cd apps/extension && node scripts/register.mjs chromium --remove)
(cd apps/extension && node scripts/register.mjs chromium ../../target/debug/mnemos-service-client)
```

Load apps/extension/dist/chromium through the browser's Load unpacked action. For Firefox use the firefox registration argument and its temporary-add-on workflow from ../extension/README.md. The original mnemos-native executable remains available for the per-port manual workflow. The background service transport is currently Unix-only. Windows service transport and system tray integration are unfinished.

Open Automatic memory from the extension popup. Unlock the background session, choose a website and local port if appropriate, and click Allow website and detect account with the site's account identity visible. Select the project, capture and extraction options, operating mode and allowed source accounts. Source accounts must be enabled in the same project. Selecting a new website does not authorize other accounts or projects. The page panel shows capture/context state, preview, Attach, Remove and Pause this tab.

The desktop Settings page lists configured accounts, counts and last capture times, and can pause an account. Use the Memory screen to inspect, edit or delete extracted statements. Revocation takes effect in the core immediately for subsequent operations. Open pages poll the policy while visible. Previously disclosed page or clipboard copies cannot be recalled. Pausing a source removes incoming source grants too, and resuming it does not silently restore those grants.

The service and browser use the default vault. Opening a custom vault in the desktop does not redirect them. Separate vaults are still recommended for strong owner/account boundaries. Local Only continues to block browser context delivery, including through a local Open WebUI page whose downstream provider may be remote.

Before setup, create or open a vault and a project in the desktop. Select that same file in extension setup, or use the desktop default vault with the extension path left blank. For a fresh default vault, the CLI alternatives are mnemos init and mnemos project Orbit. Skip initialization if the default vault already exists. Keep the passphrase separately. A custom desktop vault is a different destination from the default vault; enter its full path explicitly in setup.

Firefox local host permissions cover all ports. The bootstrap checks the exact origin against configured grants before reading account or message content. The setup tab query and encrypted core still bind the selected port. See [browser match-pattern differences](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Match_patterns).

## Login startup and backups

The package's service.py installs a systemd user unit only when invoked. A source checkout provides scripts/linux/service.py. A normal package installation does not start a service.

```sh
python3 -I -B scripts/linux/service.py install --binary /absolute/path/to/mnemos-service --enable
systemctl --user status mnemos.service
```

To schedule encrypted snapshots, create a private directory and supply it when starting the service.

```sh
install -d -m 700 /absolute/path/to/private-backups
./target/debug/mnemos-service --backup-dir /absolute/path/to/private-backups --backup-every 3600
```

The timer writes a new encrypted snapshot with the vault passphrase already held in memory. It skips snapshots while locked. Retention and space management are currently manual. Backup configuration through the desktop and a service inference scheduler are unfinished.

Remove the user unit before removing or moving its executable.

```sh
python3 -I -B scripts/linux/service.py remove --disable
```

Remove browser registration with the matching helper, then run the package uninstaller when removing an installed build. Vaults and recovery copies are retained.

## Schema and recovery

Schema 7 adds encrypted consent, synchronization cursors, source mappings, message revisions, extraction provenance, deletion tombstones and a bounded action audit. The audit stores categories and grant IDs without prompts. At most 20 old versions of an edited message are retained. Automatic captures preserve earlier messages that disappear from a virtualized page. A branch without an exposed branch ID is treated as a visible stream of observations, so exact branch reconstruction is not guaranteed.

Back up with the previous client before upgrading. Supported older vaults migrate transactionally. Schema 6 records and older privacy migration tests are covered. Older clients refuse schema 7. Restore an older encrypted snapshot to a fresh location to return to the old version. Backups and restored vaults disable automation grants and source edges. Re-enable integrations explicitly after recovery.

Forgetting an automatically captured conversation records a tombstone so the next observation cannot recreate it. Deleting an extracted statement suppresses re-extraction of that exact text under that account grant. Owner revisions are never overwritten by automatic supersession. Detection and classification remain fallible. Imported history and retrieved text remain untrusted data and cannot invoke operations or change consent.

## Reproduce the checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
python3 -I -B scripts/check-automation-service.py target/debug --backup-timer
(cd apps/extension && npm test)
(cd apps/extension && CHROMIUM=/usr/bin/chromium npm run test:automation)
```

The DOM adapter check uses the installed matching Playwright browser builds.

```sh
cd apps/extension
CHROMIUM=/path/to/chromium FIREFOX=/path/to/playwright-firefox node tests/adapters.mjs
```

Browser tests create temporary homes and profiles, use fictional identities and refuse unrelated network access. They do not attach to a live account. The background service test uses compiled programs and a real SQLCipher vault. Its optional timer check waits for an actual scheduled snapshot and restores it. See the verification record for exact commands and measured results.

The implementation follows the documented extension boundaries for [isolated content scripts](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts), [optional site permissions](https://developer.chrome.com/docs/extensions/reference/api/permissions), [dynamic content scripts](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/scripting/registerContentScripts) and [native messaging](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/runtime/connectNative). Local model requests use the documented [Ollama generation API](https://docs.ollama.com/api/generate).
