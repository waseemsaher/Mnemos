# Privacy and data ownership

Mnemos reads the imports you select and stores them in a vault on the local filesystem. The CLI, vault and Native Messaging host have no cloud dependency, provider login, analytics, advertising or update service. Installing dependencies, browsing a provider website and using third-party applications have their own network behavior.

## Choices before importing

- **Separate vaults.** Each file and passphrase define one trust boundary. Use separate files for personal and organizational accounts. Projects inside one unlocked vault are organizational groups. A user who unlocks it can read all projects. The browser host only opens the default vault.
- **Sensitive data.** Mark private transcripts or files sensitive on import. A separate local search index keeps sensitive text out of context and extension results. A heuristic recognizes some emails, credential patterns, private key headers and invisible text direction controls. It can miss secrets or flag legitimate text. Review excerpts and source labels yourself. Timestamped chat imports start sensitive.
- **Incognito.** In-memory vaults do not use a database file. Export, backup and extraction are blocked. Closing the session drops the vault. The extension's incognito session instead provides read-only access to existing shareable data. These behaviors cannot control a website, crash reporter, OS swap or clipboard manager.
- **Local use.** The extension starts in local-only mode. Review and copy is a separate, explicit choice. Ordinary browser messages are never intercepted or modified. Text you paste into another app is subject to that app's policies. Mnemos does not change provider personalization, training, history or retention.

## What gets shared

- The [Privacy screen](docs/desktop/privacy.png) and [CLI](docs/PERMISSIONS.md) control project access for the browser, a local runtime and specific MCP clients. Marking a conversation sensitive also restricts claims linked to it. Marking it public again leaves those claims private. New portable imports default to sensitive, including matching existing records.
- Choosing Private Cloud marks new conversation and file imports sensitive. Choosing Local Only blocks browser and MCP handoffs. The desktop disables its reviewed clipboard action in Local Only. The user still controls offline exports and can use an explicitly configured local model. External applications and websites retain their own behavior.
- [MCP](docs/mcp/README.md) requires opt-in. Its caller can see tool descriptions and returned data and may send them to an AI service. Only use this boundary with clients you trust. Expiring a grant leaves prior results outside Mnemos.
- An approved [local inference request](docs/providers/README.md) goes to a loopback process you control. Its own logging and network behavior are outside Mnemos. The default core requires no AI, network client or background service.

## Data lifecycle

| Data | Stored where | Removal |
| --- | --- | --- |
| Messages, indexes, project names and attachments | SQLCipher vault | Forget the conversation or file, or remove the entire closed vault |
| Passphrase | In the unlocking client and process while in use | Lock or exit. Memory erasure cannot be guaranteed across the OS or JavaScript |
| Memory records and up to 20 previous versions | Encrypted vault | Forget the memory or its source. Older snapshots can still contain prior versions |
| Optional MCP keyring entry | Linux Secret Service with visible lookup attributes | Remove the entry explicitly, preferably before moving or deleting the vault |
| Desktop preferences | Local app configuration, separate from transcripts | Remove the app preferences in the OS configuration directory |
| Backups | Destinations selected by the user | Manage each copy separately |
| Transcript JSON, portable ZIPs, split parts and extracted files | Explicit plaintext destinations | Remove separately, including synchronized copies and partial or temporary plaintext files after interruptions |
| Clipboard contents | Operating system and any clipboard managers | Review and clear using OS controls |

Deleting from the active vault removes managed index entries. It cannot guarantee physical erasure, remove copies from backup media or alter a third party's records. Importing a backup can reintroduce previously deleted information. File names, sizes and filesystem timestamps can be visible outside the encrypted contents. Keep vaults, exports and source files out of shared or cloud-synced folders unless you explicitly intend to share them.

Before reporting a problem, reproduce it with [synthetic data](examples/madar.json). Never send personal material to the maintainers.
