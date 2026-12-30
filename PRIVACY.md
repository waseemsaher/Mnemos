# Privacy and data ownership

Mnemos reads the imports you select and stores them in a vault on the local filesystem. The CLI, vault and Native Messaging host have no cloud dependency, provider login, analytics, advertising or update service. Installing dependencies, browsing a provider website and using third-party applications have their own network behavior.

## Choices before importing

- **Separate vaults.** Each file and passphrase define one trust boundary. Use separate files for personal and organizational accounts. Projects inside one unlocked vault are organizational groups. A user who unlocks it can read all projects. The browser host only opens the default vault.
- **Sensitive data.** Mark private transcripts or files sensitive on import. A separate local search index keeps sensitive text out of context and extension results. A heuristic recognizes some emails, credential patterns and private key headers. It cannot recognize every secret. Review excerpts and source labels yourself.
- **Incognito.** In-memory vaults do not use a database file. Export, backup and extraction are blocked. Closing the session drops the vault. The extension's incognito session instead provides read-only access to existing shareable data. These behaviors cannot control a website, crash reporter, OS swap or clipboard manager.
- **Local use.** The extension starts in local-only mode. Review and copy is a separate, explicit choice. Ordinary browser messages are never intercepted or modified. Text you paste into another app is subject to that app's policies. Mnemos does not change provider personalization, training, history or retention.

## Data lifecycle

| Data | Stored where | Removal |
| --- | --- | --- |
| Messages, indexes, project names and attachments | SQLCipher vault | Forget the conversation or file, or remove the entire closed vault |
| Passphrase | In the unlocking client and process while in use | Lock or exit. Memory erasure cannot be guaranteed across the OS or JavaScript |
| Backups | Destinations selected by the user | Manage each copy separately |
| Transcript JSON and extracted files | Explicit plaintext destinations | Remove separately, including synchronized copies |
| Clipboard contents | Operating system and any clipboard managers | Review and clear using OS controls |

Deleting from the active vault removes managed index entries. It cannot guarantee physical erasure, remove copies from backup media or alter a third party's records. Importing a backup can reintroduce previously deleted information. File names, sizes and filesystem timestamps can be visible outside the encrypted contents. Keep vaults, exports and source files out of shared or cloud-synced folders unless you explicitly intend to share them.

Before reporting a problem, reproduce it with [synthetic data](examples/madar.json). Never send personal material to the maintainers.
