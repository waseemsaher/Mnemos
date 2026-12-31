# Install the Linux preview for one user

Use this guide for the **0.2.0-alpha.1 Linux x86-64 binary package**. For a source checkout, follow the [CLI build instructions](../INSTALL.md) or [desktop build instructions](../desktop/README.md). Keep an independently verified backup before trying a preview with existing data.

## Check the download

1. Get the matching archive and its SHA-256 digest from [waseemsaher/Mnemos releases](https://github.com/waseemsaher/Mnemos/releases). Check the exact owner and release. Other projects use this name.
2. Run `sha256sum -- /path/to/downloaded-archive.tar.gz`. Compare the complete digest with the published value for that exact asset **before extracting or executing anything**. Stop on a mismatch. A checksum within an archive cannot authenticate the archive or its installer.
3. Extract the verified package as your normal user into a new private directory. Open the extracted `Mnemos-0.2.0-alpha.1-linux-x86_64` directory in a terminal. The installer expects `SHA256SUMS`, `bin/`, `notices/` and the supplied resources together. Keep the archive for troubleshooting.

The scripts require Bash, GNU coreutils, GNU findutils, `cmp` and `flock`. The binaries require compatible system libraries. The Arch-based build uses OpenSSL 4 (`libcrypto.so.4`). The desktop also uses GTK 3 and WebKitGTK 4.1. Check the release notes for the build you selected. If libraries differ, build from source on that system. Never symlink incompatible library versions to force a launch.

Read `START-HERE.md` in the extracted directory for a trial without installation. The archive includes the offline guides and fictional examples. Keep those files with the extracted package. They are separate from the installed programs. For a local build the adjacent `REVISION` file identifies the Git commit, and `sha256sum --check --strict SHA256SUMS` checks the source archive, binary archive and revision together.

## Choose one installation

Run one command from the extracted directory, without `sudo`.

| Command | Installs |
| --- | --- |
| `./install.sh` | All five programs, notices, icon, unpacked browser files and the uninstaller |
| `./install.sh --desktop-entry` | The full installation plus a user application menu entry |
| `./install.sh --cli-only` | The `mnemos` CLI, notices and the uninstaller |

After a full installation, launch `"$HOME/.local/bin/mnemos-desktop"` or choose **Mnemos** from the application menu if enabled. Follow the [first conversation walkthrough](../desktop/README.md#first-conversation). For any installation, check the CLI directly.

```sh
"$HOME/.local/bin/mnemos" --version
"$HOME/.local/bin/mnemos" --help
```

The installer leaves your shell startup files unchanged. If another command already uses the same name, use the absolute path. Check `type -a mnemos` before changing your PATH.

### Files and permissions

- The private release directory is `~/.local/lib/mnemos/0.2.0-alpha.1`. Do not save personal files there.
- The installer places symlinks in [`~/.local/bin`](https://specifications.freedesktop.org/basedir/latest/). Full mode links `mnemos`, `mnemos-desktop`, `mnemos-native`, `mnemos-mcp` and `mnemos-local`.
- The optional launcher links `$XDG_DATA_HOME/applications/io.github.waseemsaher.mnemos.desktop` to the installed menu entry. Unset, empty or relative XDG data paths fall back to `~/.local/share`. The [desktop entry](https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html) contains absolute executable and icon paths. A home path containing `=` requires an installation without the menu option.
- The default encrypted vault is `$XDG_DATA_HOME/Mnemos/memory.vault` or `~/.local/share/Mnemos/memory.vault`. Installing never opens a vault, adds a service, connects a model, modifies a browser profile or grants MCP access.

The installer verifies the internal checksum list and each selected copy, then publishes a staged release using a local rename. It refuses existing targets, including broken symlinks, directories redirected through symlinks and paths other users can modify. It also refuses a second installation while this version is present. Check the named location if it stops. Keep any unrelated files.

## Optional integrations

The full package includes the [browser extension](../extension/README.md), [local provider tool](../providers/README.md) and [MCP server](../mcp/README.md). They remain inactive until you choose to use them.

For a Chromium installation with the packaged Node.js registration helper, run the following from a shell with Node.js available. Only do this when you want to connect that browser. Replace `chromium` with the browser argument from the extension guide if needed.

```sh
release="$HOME/.local/lib/mnemos/0.2.0-alpha.1"
node "$release/extension/scripts/register.mjs" chromium "$release/bin/mnemos-native"
```

Load the packaged `extension/chromium/` or `extension/firefox/` directory according to the [browser guide](../extension/README.md). The helper records an absolute path to this release, so remove that registration before changing versions.

## Remove or upgrade

1. Close the app and any sessions. Remove the browser add-on and any Native Messaging registration you explicitly enabled. For the example above, run `node "$release/extension/scripts/register.mjs" chromium --remove`. Revoke any MCP grants, remove client configurations and [clear any saved Secret Service entry](../mcp/README.md#optional-linux-keyring) you no longer want.
2. From the same login, with the same `HOME` and `XDG_DATA_HOME`, run the matching uninstaller. The original verified package also contains `./uninstall.sh` for this version.

```sh
"$HOME/.local/lib/mnemos/0.2.0-alpha.1/uninstall.sh"
```

3. Install the next verified package if upgrading, then reconnect only the integrations you need.

Removal checks the saved receipt, the complete file tree, checksums, permissions and exact symlink targets before removing managed files. A missing, changed or extra file stops removal. If that happens, inspect the reported location, move personal additions to safety and restore only verified package files before retrying. Do not delete entire parent directories. The checks can detect accidental changes. They cannot protect against a compromised login that can alter both programs and receipts.

Vaults, backups, exports, keys, browser registrations, client settings and unrelated files are preserved. Empty shared parent directories may remain. Uninstalling cannot recall data already shared with another application.

## Test the installer from source

Run `scripts/linux/test.sh` as an ordinary Linux user. It creates disposable homes, XDG paths and inert files under a private temporary directory. Scenarios include both helper layouts, CLI-only and full installations, launcher paths containing spaces and shell characters, simultaneous-operation locks, missing and damaged checksums, traversal attempts, redirected paths, conflicting commands, changed receipts and preservation of a fictional vault. It runs Bash syntax checks, uses `desktop-file-validate` when available and checks for ShellCheck warnings when ShellCheck is installed. These tests exercise installation and removal independently of binary compatibility.

## Build and check a local package

Use a clean Git checkout on x86-64 Linux with the [desktop dependencies](../desktop/README.md), Python 3.11+, Cargo About 0.9.3, Gitleaks, jq, GNU tar, gzip and OpenSSL. Run `scripts/linux/package.sh` from the repository root. Use `--offline` when the Cargo and npm dependencies are already cached. The script builds only committed files from the current revision, creates third-party notices, checks the browser identity, scans for secrets, and runs a synthetic workflow. It leaves source and Linux archives, a revision file and SHA-256 digests in a new directory under `target/packages`. The build uses the machine's system libraries. Inspect dynamic dependencies before distributing binaries.

After verifying and extracting your own trusted archive, point the following commands at the extracted directory. The first checks all files, offline guide links and shared library resolution via `ldd`. It runs the CLI, native host, provider preview and MCP tool listing, then verifies independent restoration. The second also installs real executables into a temporary home, uninstalls them, checks data preservation and reinstalls only the CLI.

```sh
python3 -I -B scripts/linux/verify.py "$package"
python3 -I -B scripts/linux/verify.py "$package" --install
```

Both commands execute binaries. Never run them on untrusted packages. Desktop launch needs the separate [native display check](../desktop/README.md#validation-and-limits). The installer intentionally stops in containers that cannot establish the ownership of parent directories. A local build does not publish a release or establish compatibility with other systems.

### Verify in a disposable Linux environment

Run `scripts/linux/isolated-check.sh "$package"` from a source checkout with Bubblewrap and unprivileged user namespaces. This Linux test uses private temporary filesystems, an isolated network namespace and a new user home. The extracted trusted program, tests, system programs, libraries and fonts are mounted read-only. The script runs the real package verifier, full and CLI-only installation, removal and the installer rejection suite.

For graphical testing add `--native` to install and launch the actual desktop on a private Sway display. Add `--extended` instead to check copying, revocation and GTK recovery dialogs as well. See [native test dependencies](../desktop/README.md#validation-and-limits). The graphical checks depend on the system file chooser, English labels and local display timing. Never run a test script from an untrusted archive.
