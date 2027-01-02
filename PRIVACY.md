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

## Automatic memory consent

The [automation preview](docs/automation/README.md) stores per-origin, hashed-account and project consent in the encrypted vault. Capture does not imply sharing. Sources require an explicit grant and sensitive records stay excluded. Automated user statements remain unconfirmed. Visible account identity is supplied by the provider page and is not independent authentication. A background service holds an unlocked vault in memory until lock, expiry or exit. It does not persist the passphrase. Backups disable automation consent, and deleted captured conversations have synchronization tombstones. Earlier disclosed page and clipboard copies cannot be recalled.

## Upgrading an older vault

Close all older clients first. Make and verify a separate encrypted backup before opening the vault with the new version. Schema 7 adds automation state, while the schema 6 migration rechecks previously shareable conversations and memories locally. Recognized assignments and some personal details cause the whole record to become sensitive. Review blocked records locally and create a redacted copy to share. The detector is a heuristic. It can miss private details and flag harmless text.

Recognized credential files, including common cookie exports and environment files, are refused on import. If already managed in an older vault, the original and its identical attachment copies remain in encrypted storage. Their extracted file text is removed from search and protected bytes are omitted from portable ZIPs. Explicit extraction to a plaintext file remains an owner action. A dependent memory retains a private reference to the source. Use an encrypted snapshot for complete recovery.

A full plaintext export still includes sensitive transcripts and memory revisions. The upgrade does not modify files you previously exported or text you already copied.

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

### Optional shared-account scope

Separate-account browser capture remains the default and pauses when it cannot verify visible account identity. The optional shared-profile checkbox explicitly authorizes one shared memory scope for all accounts on the selected website in that browser profile. It is off by default, requires acknowledgment and saved consent, and uses a random local identifier instead of an email fingerprint. It deliberately removes account isolation on that one origin. Leave it off if those accounts must remain separate. It does not authorize other origins, projects or vaults. The selected custom vault path is local configuration metadata; the passphrase is never stored in browser settings.
