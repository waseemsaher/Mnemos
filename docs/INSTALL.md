# Installation and removal

Build from a trusted revision of [waseemsaher/Mnemos](https://github.com/waseemsaher/Mnemos). A recent Rust stable toolchain and Cargo are required to compile from source. Running an installed CLI needs no compiler. Use `cargo install --locked --path apps/cli` from the repository root. It refuses to replace a different installed package unless you explicitly force it. Check for unrelated binaries named `mnemos` before installation.

| Platform | Build prerequisites | Default vault location |
| --- | --- | --- |
| Arch-based Linux | C toolchain, pkg-config, OpenSSL headers, Rust stable | `$XDG_DATA_HOME/Mnemos/memory.vault` or `~/.local/share/Mnemos/memory.vault` |
| Debian / Ubuntu | build-essential, pkg-config, libssl-dev, Rust stable | Same XDG path |
| macOS | Xcode command-line tools, Perl, Make, Rust stable | `~/Library/Application Support/Mnemos/memory.vault` |
| Windows | MSVC C++ build tools and SDK, Perl and NASM for vendored OpenSSL, Rust stable MSVC | `%LOCALAPPDATA%\Mnemos\memory.vault` |

These are source-build instructions. CI validation of command-line behavior on hosted runners does not certify a native installer or a GUI. User-level runtime needs no administrator privileges. Use a local directory writable only by your user. On Unix a vault readable by group or others is refused. Windows users should restrict directory ACLs. Protect your login and device.

## Linux release package

The [user-level installation guide](installation/linux.md) describes checksum verification, the optional application launcher and safe removal for the 0.2 Linux archive. Use the guide only with a matching archive from [published releases](https://github.com/waseemsaher/Mnemos/releases). The earlier 0.1 package is a portable CLI build with its own instructions.

## Desktop, browser and optional clients

[Build the Linux desktop preview](desktop/README.md) with Node.js, npm and Tauri 2 prerequisites. The resulting executable uses the OS webview. The [extension guide](extension/README.md) covers Linux registration and removal. Match the popup and native host versions. Choose the optional [MCP server](mcp/README.md) or [Ollama client](providers/README.md) only for an integration you intend to use. Neither is started by the CLI.

Before upgrading, create a verified encrypted snapshot in the older version. Newer applications migrate supported schemas on first unlock. Older clients cannot open a newer vault. To roll back, restore that original snapshot at a fresh path with the matching older client. Changes since the snapshot will not be present.

## Custom destination and offline use

- Use `mnemos --vault PATH init` to create a new file. Use the same option with every command for that vault. The browser host is limited to the default file.
- To avoid installing in Cargo's usual binary path, use `cargo install --locked --path apps/cli --root ./target/local` and start `target/local/bin/mnemos` (on Windows, add `.exe`).
- For an offline rebuild, run `cargo fetch --locked` on a connected build machine first, then `cargo build --locked --offline --release -p mnemos-cli` with that dependency cache. An already built executable can operate offline.
- If you are using a script with a trusted local secret source, pipe one line into `mnemos --passphrase-stdin ...`. Use a secure pipe. Do not place a passphrase in shell history, process arguments or an environment variable.

## Uninstall

Close all sessions first. Remove the [extension and its native host registration](extension/README.md) if installed. For a standard Cargo install use `cargo uninstall mnemos-cli` in a terminal or PowerShell. Supply the same `--root` if you chose a custom installation root. For a build-only checkout remove only binaries you built yourself. Data remains. Before deleting any vault or snapshot, verify a separate restoration. Plaintext exports, copied files, custom vault paths and backups must be managed separately.
