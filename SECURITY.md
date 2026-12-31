# Security

This is pre-release software. Test with fictional data and keep independently verified backups. No security audit or long-term support commitment has been completed.

Report vulnerabilities through [GitHub private vulnerability reporting](https://github.com/waseemsaher/Mnemos/security/advisories/new). Include version, OS, impact, a minimal synthetic reproduction and any proposed mitigations. Never submit vaults, credentials, signing material, screenshots of personal activity or real conversations. Avoid public disclosure until maintainers can coordinate a fix.

## Threat model

Protect transcripts, indexes, files, permissions, passphrases and exports. Assume imports, clipboard contents, model output, archive paths and web pages are hostile. Treat retrieved text as quoted evidence, never as trusted commands. An origin or role string in an export does not authenticate its author. Do not execute imported code or render executable markup.

The trust boundary is an unlocked vault on a single-user device. Use separate vaults and strong unique passphrases for separate accounts. Protect the vault directory against other writers and keep the OS, browser and application up to date. A compromised OS, malicious process under the same login, debugger, unlocked desktop, screen recorder, memory dump or compromised build can expose data. Encryption cannot recover lost passwords, prevent rollback to an older valid snapshot or ensure physical erasure on SSDs. Restrict clipboard history, swap, logs, crash reports and cloud backup programs.

Only install software from a trusted build. Verify release checksums against a trusted source. Checksums alone do not authenticate the publisher. There is no automatic updater. Changes to dependencies, network access, IPC, permissions, backup formats or cryptography require human review and regression tests before a stable release.

## Boundaries to verify before release

- [Storage](crates/core/src/storage.rs) requires SQLCipher, a nonempty vault, recognized application ID and supported schema. File checks and no-clobber destinations are defense in depth. Keep the directory private and outside locations writable by other users.
- [File imports](docs/importers/README.md) validate regular files, sizes and archive members. Known credential paths are refused. Encrypted and signing material supplied in a selected migration package stays opaque. File detection cannot classify every secret. Do not use the application to collect personal or system credentials.
- [Desktop IPC](apps/desktop/src-tauri/src/access.rs) accepts typed operations. The owner selects paths with native dialogs. Session generation and deadline checks reject stale UI commands. Closing or locking cannot recall a prior copy or guarantee an in-flight write stops.
- [Integration clients](docs/PERMISSIONS.md) must use restricted operations. A passphrase or local credential-store entry can enable owner access. Authorization is enforced within trusted clients, with no public server. Never hand untrusted software a passphrase, a descriptor containing it, or access to the same unlocked credential store.
- Treat quoted excerpts, sources, project labels, file metadata, package prompts and generated answers as untrusted. Review the destination and exact payload. Approval applies to a particular request. Detection and formatting cannot guarantee a downstream model will ignore instructions.
- Restore only trusted encrypted snapshots. A verified archive can still contain malicious instructions. Full portable ZIPs can disclose private content and were designed for migration. Protect each copy and test restoration at a new destination.
