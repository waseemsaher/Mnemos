# Mnemos Desktop

**0.2.0-alpha.1 · Linux developer preview.** Keep a local collection of conversations, files, decisions and notes. Search it in English or Arabic, prepare excerpts and restore an encrypted backup without opening a terminal after installation.

![Mnemos overview with three fictional projects, recent conversations and local storage status](overview.png)

[Watch a short native demo of search and context preparation](demo.gif). The recording uses synthetic data in an isolated Wayland session.

## Build and run

Start from a trusted checkout of the repository. Install the [Rust and SQLCipher build prerequisites](../INSTALL.md), a current Node.js release with npm and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. On Arch Linux, check for a C toolchain, pkg-config, OpenSSL, GTK 3, WebKitGTK 4.1 and librsvg. Use the native desktop session of your ordinary user.

From the repository root, run these commands in a terminal.

```sh
cd apps/desktop
npm ci --ignore-scripts
npm run tauri build -- --no-bundle -- --locked
./src-tauri/target/release/mnemos-desktop
```

The build downloads dependencies. A finished application includes the frontend, icons and fonts, uses the system webview and runs independently of Vite, npm, the CLI and the browser extension. No AI model or API key is required. To limit concurrent Rust compilation on smaller systems, set `CARGO_BUILD_JOBS=2` before building. The desktop has its own Cargo workspace and lockfile so CLI builds can omit GTK and WebKit.

The Linux build command produces a local executable. To install it under your own account, check that the destination is free, then copy the executable to a directory on your PATH, such as `~/.local/bin`. For development, `npm run tauri dev` starts Vite on loopback port 1420. Use fictional data and an isolated account for development sessions.

## First conversation

1. Choose **Create vault** with a unique passphrase of at least 12 UTF-8 bytes. Store the passphrase separately. Losing it can make the entire vault and its encrypted backups inaccessible. The default vault is [shared with the CLI](../INSTALL.md). Use **New vault** with a different location and passphrase for a separate account.
2. Press **Ctrl+N** and name a project `Trail Atlas`. Optionally add aliases such as `أطلس` and `Offline maps`.
3. Press **Ctrl+I**. Choose the project, enter a title and paste some fictional text, such as “We chose SQLite for offline route storage.” Import it. For a file, choose the appropriate format in the import dialog. Plain text, timestamped chats, Markdown, JSON, JSONL, supported ChatGPT and Claude export shapes and migration ZIPs use the [core importers](../importers/README.md). Only select data you intend to import.
4. Press **/**, type `SQLite` and open the matching message. Refine results by project, source or update date. Open **Projects** to change aliases. Open **Files** to add a managed copy, check its version, storage date, SHA-256 and indexing status, inspect indexed text, mark it sensitive, save a copy outside the vault or forget the file. Protected files always stay sensitive. Treat every external copy as sensitive.
5. Open the conversation and choose **Save memory** to record a decision or question. Open **Memories** to inspect its source, set tags, pin it, adjust confidence, set an expiry date or review previous versions. Linked notes default to a suggestion and require an explicit status change to become a decision. New notes default to sensitive. A stale revision must be reviewed against the current version.
6. Use **Backups → Save backup** and choose a new filename. Lock the vault, choose **Restore**, select the snapshot and a new destination, then enter the original passphrase. Open **Backups → Verify** and search for `SQLite` again to test the restored copy. Verify checks the currently open vault.

### Bring in a saved chat

Press **Ctrl+I** and choose **Import file → Timestamped chat** for a [formatted text copy](../importers/README.md#resume-from-a-timestamped-text-copy). Choose the project and select the file. Check the timestamps and original messages. These imports start sensitive, so you can search them locally before deciding what belongs in a separate handoff summary. Try [field-notes.txt](../../examples/field-notes.txt) for a bilingual example.

### Prepare a continuation

Open **Context builder**, choose a project, optionally enter focus keywords and select a detail level and budget. **Prepare preview** retrieves local excerpts. Review the exact text and original sources. Exclude unwanted messages before editing. Rebuilding the preview replaces your edits. Token counts estimate one token per three UTF-8 bytes, rounded up.

![Context builder with a project, a token budget, source references and an editable local preview](context.png)

Sensitive records remain searchable by the owner. The builder omits restricted material, including expired, suggested, inferred and outdated notes. Review all excerpts for secrets and instructions from untrusted content. Restrictions on a source also affect linked memories. Forgetting the source removes its linked memories and history. Backups, previously prepared copies and provider data are separate.

The in-app copy action starts disabled. To share a reviewed draft, choose **Allow manual sharing** for this session, check the destination and use **Copy context**. Destination and account labels are reminders. They cannot verify the receiving app. The clipboard may be visible to other programs. If the operating system blocks clipboard access, copy the selected preview manually. The copy action does not submit messages, inject prompts or contact providers. Before a copy, the app rechecks the current privacy profile and regenerates the original excerpts. Changes to the profile, source text or references invalidate the preview. Desktop copy permission is separate from scoped integration permissions.

For a conversation you intend to revisit, [confirm handoffs by chat alias](../CONTEXT.md#on-the-desktop). You control which excerpts to omit next time. A new chat starts with a full preview. Incognito sessions and the Local only profile have no handoff controls.

### Backups and portable packages

Use **Backups → Manage packages** to create, verify or merge a ZIP. A desktop file or folder chooser is required for each location. Cancel a chooser to abort before the transfer runs.

| Choice | What to keep in mind |
| --- | --- |
| Encrypted snapshot | Preferred for recovery. Keep the snapshot and passphrase separately. |
| Full ZIP | Includes managed records and eligible attachments. Protected file bytes are omitted. Select a project to restrict the package. |
| Lightweight ZIP | Keeps the file inventory. Choose **Merge with local originals** and select a folder containing matching files. Reconstruction checks direct children against name, length and SHA-256. Hidden and protected locations are excluded. |
| Context only | A small set of project excerpts for review. Use a snapshot to preserve the full history. |
| Incremental | Select a full ZIP as the base and save the incremental ZIP separately. To verify or merge, select **Incremental package** and provide both ZIPs in order. |
| Split and reassemble | Split a standalone package into a new `Mnemos-Volumes` folder. Keep the parts with `volumes.json`. Reassemble to a new ZIP and verify it. |
| Export JSON | Readable conversation text without binary attachments. |

**ZIPs, their component parts, JSON and extracted files are unencrypted.** They can include sensitive text or metadata. Store them privately. Checksums can detect inconsistency. Verify the sender independently. A merge combines projects with matching names and reports duplicates, conflicts and omissions. Merged content is marked sensitive, including files and transcripts already in the vault that match incoming duplicates. Make a snapshot first or import into an empty vault. Keep originals until you have verified recovery.

## Privacy profiles and project access

![Local privacy totals, profile controls and scoped project access](privacy.png)

Open **Privacy** to inspect vault totals and choose a profile. Select **Apply profile** to save a change in the encrypted vault and clear the desktop clipboard permission.

| Profile | Effect |
| --- | --- |
| Standard | The configured integration permissions apply. Selecting a profile does not connect a provider. |
| Private cloud | New browser imports are marked sensitive. Existing records keep their classifications. Provider retention and training remain outside Mnemos. |
| Local only | Blocks MCP requests, browser context generation and the desktop copy action. Local browser search and import still require project permission. The owner can continue preparing local previews and managing data. |

Select a project and an integration. The browser defaults to eligible reads and manual imports, local AI to eligible reads, and MCP to denied access. Setting **Ask first** keeps requests blocked until you explicitly save a different permission. Grant temporary read or write access in minutes, up to 30 days. Expiry denies access. MCP read or proposal grants always expire. Enter the configured client name without its `mcp:` prefix. MCP proposals are stored as sensitive suggestions. No local AI write grant is available.

Use **Retrieval exclusions** to exclude a category, individual conversation, indexed file or memory for the chosen integration. Removing an exclusion leaves the other rules in force. Permissions restrict integration requests. The owner can still inspect and search their data. Changes affect future retrieval and cannot recall previously shared data. Use **Refresh** after editing policies with another local application.

## Optional local AI

The default build leaves the provider library out. To include the experimental Ollama tools, run the following commands from `apps/desktop` after installing the build dependencies above.

```sh
npm run tauri build -- --features local-ai --no-bundle
./src-tauri/target/release/mnemos-desktop
```

**Local AI** appears only in an unlocked persistent vault with the feature enabled. Every session starts in Lightweight mode. Locking clears the computing selection and the app's temporary results. The privacy profile and project permissions remain separate from the computing mode.

| Computing mode | Available features |
| --- | --- |
| Lightweight | Local search and context preparation. No model operations. |
| Hybrid | Adds optional local embedding search over up to 16 eligible recent or matching excerpts. Choose keyword plus vector ranking or semantic ranking. |
| Full local AI | Also supports a summary or a question about the selected project's context. |

![Optional local AI controls for a fictional hiking project](local-ai.png)

1. Optionally use **Check hardware** for local OS, CPU, memory and free space on the default application volume. GPU discovery and looking for executable names on PATH each require a separate checkbox. Reading driver information can wake a GPU. A recommendation never changes the setting or installs a model.
2. Choose a mode, project and task. Review the [local runtime requirements](../providers/README.md). Configure a trusted Ollama process with cloud features disabled. Supply the explicit `name:tag` of an installed local model appropriate for the task. Check its license, size, source and memory needs with its distributor. Mnemos cannot install or download the model.
3. Choose **Preview request**. Review the selected model, readable text, sources and destination. [See a request preview with a fictional model and synthetic project.](local-review.png) **Show JSON request** displays the compact POST body. The preview makes no model requests. Check the project's Local AI permission under **Privacy** if eligible records are unavailable.
4. To proceed, check the review box and choose **Continue to confirmation**. Match the review code and endpoint in the native dialog. Cancel if either is unexpected. Confirming authorizes one request sequence to the fixed local address `http://127.0.0.1:11434`. Mnemos checks `GET /api/status` and `GET /api/tags` before submitting the reviewed input to `POST /api/generate` or `POST /api/embed`. An expired session, changed plan or revoked permission invalidates approval.
5. Inspect the output as untrusted text and check it against its sources. If the service is unavailable or fails validation, the app can show deterministic local excerpts or matches. There is no cloud fallback. Ordinary search and file management remain independent of Ollama.

A local process may log or forward information independently. Only proceed if you trust the software listening on this port. Locking cannot recall bytes already sent.

## Controls and privacy

| Shortcut | Action |
| --- | --- |
| Ctrl+K | Command palette. Change to Ctrl+J or Ctrl+F in Settings. |
| / | Search outside text fields |
| Ctrl+N / Ctrl+I | Create a project / import |
| Ctrl+, | Settings |
| Ctrl+L | Lock and discard drafts |
| Esc | Dismiss a dialog |

**Settings** controls light, dark or system colors, English or Arabic layout, idle lock, interaction mode and the command shortcut. Assisted mode offers local suggestions on Overview. Passive hides them. The interface uses bundled Inter and Noto Sans Arabic fonts with [license notices](../../apps/desktop/public/licenses).

![Arabic settings screen in dark mode, with a right-to-left sidebar](arabic-settings.png)

- The default Linux vault lives under `$XDG_DATA_HOME/Mnemos/memory.vault` or `~/.local/share/Mnemos/memory.vault`. Choose private local directories. Use separate vaults to isolate accounts. Projects within a vault share access.
- The application saves non-content display settings in its app configuration directory, on Linux normally `~/.config/com.github.waseemsaher.mnemos/appearance.json`. Session-only permissions reset at lock. The app starts with a ten-minute idle timeout. Lock manually before leaving the device. Locking hides the workspace and blocks new requests. An already authorized write may finish while locked. Its result is discarded and the active worker releases its connection on completion.
- **Start an incognito session** opens an independent in-memory workspace. Locking, reloading or closing ends it. Native backup, export, external file extraction and the copy integration are disabled. Temporary database pages are capped at 64 MiB. Each text import or attachment is limited to 8 MiB and ZIP imports are unavailable in this mode. OS file choosers, clipboard history, swap, crash reports and other apps can operate outside these controls. See [Privacy](../../PRIVACY.md).
- To uninstall a source build, close the app and remove only the executable you installed. Preferences, user-selected vaults, snapshots and exports remain. Test restoration separately before removing any data.

## Validation and limits

The Linux preview ran on an Arch-based x86-64 host with WebKitGTK 2.54.3, isolated software-rendered Sway/Wayland, Rust 1.101.0, Node 26.15.0 and Chromium 159. Screenshots use fictional projects. The overview shows the native Tauri application. Handoff and local AI examples use the compiled renderer with a test host.

Run these checks from `apps/desktop` after installing dependencies. Playwright uses `PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH`, system Chromium at `/usr/bin/chromium` or a Playwright-installed Chromium. If needed, install its test browser explicitly with `npx playwright install chromium`. To use Playwright's Firefox instead, set `PLAYWRIGHT_FIREFOX_EXECUTABLE_PATH` to its matching executable. The test fixture serves the compiled renderer directly from the build directory, without opening a port. It rejects requests outside the bundled application.

```sh
npm run check
npm run build
(cd src-tauri && cargo fmt --package mnemos-desktop --check)
(cd src-tauri && cargo clippy --workspace --all-targets --locked -- -D warnings)
(cd src-tauri && cargo test --workspace --locked)
(cd src-tauri && cargo clippy --workspace --all-targets --locked --features local-ai -- -D warnings)
(cd src-tauri && cargo test --workspace --locked --features local-ai)
npm test
(cd src-tauri && cargo deny --all-features check)
npm audit
```

- The default host passed 11 Rust tests. The host with `local-ai` passed 15, including confirmation, revocation and lock races with a test provider. They cover operation and path restrictions, cancellation, preferences, stale sessions, expiry during active work, incognito limits, permission commands and wrong passphrases. An additional ignored Rust entry point runs only through Playwright.
- Twenty Playwright workflows passed on Linux with Firefox 159 using the compiled React renderer and real Rust core over a test-only stdio bridge. The bridge substitutes isolated paths for file pickers. Sixteen workflows use the default host. Four exercise optional local AI with synthetic hardware, native confirmation decisions and in-process provider responses. No live model is involved. Coverage includes recovery, English and Arabic search, account boundaries, memory revisions, files, incognito, portable packages, reconstruction, grants, exclusions, timestamped chat import, per-chat confirmation, private draft edits, stale clipboard reviews, keyboard navigation, RTL layout and automated axe checks. The clipboard tests capture the explicit write inside the test page without touching the system clipboard. This is partial accessibility coverage.
- An earlier run of the separate native Tauri check below created a vault, project and searchable conversation with virtual keyboard input, then independently verified the result with the CLI. An additional isolated native run exercised GTK backup and restore dialogs and verified the restored database with the CLI. A synthetic clipboard transfer succeeded on the private Wayland display. A separate trace of a native feature build from launch through a synthetic request preview recorded zero IPv4 or IPv6 connect attempts. This observation covers only that interaction. A one-minute idle setting returned the release build to its lock screen during a separate native test. Real model execution, provider-side retention, GPU detection, native package picker combinations, assistive technologies, Hyprland, Windows, macOS, signed installers and cold startup on reference hardware remain unverified. See [warm startup measurements](../benchmarks/desktop.md). System tray support and automatic capture are outside this preview.

To run the native check on Linux, build the release executable above and install Sway, D-Bus and wtype in the test environment. The script runs in a fresh temporary home with a dedicated headless compositor. It uses timed keystrokes and may require longer waits on slow machines.

```sh
(cd ../.. && cargo build --locked -p mnemos-cli)
bash tests/native-wayland.sh
```

To test installed executables, set `MNEMOS_DESKTOP` and `MNEMOS_CLI` to their absolute paths before running the script. Unset variables use the build locations above.

For the longer Linux check, install `jq`, `grim`, `wl-clipboard` and Tesseract with English language data alongside Sway, D-Bus, wtype and GNU coreutils. Run `bash tests/native-wayland.sh --extended`. The test compares an approved draft to its CLI output on a private Wayland clipboard, changes the privacy profile from another process, checks that the next copy is blocked, then uses GTK file dialogs to save and restore an encrypted backup. It verifies the restored vault and checks that the original snapshot digest is unchanged. Its screen checks run locally. For a packaged executable, the [isolated installer test](../installation/linux.md#verify-in-a-disposable-linux-environment) can invoke the same workflow.
