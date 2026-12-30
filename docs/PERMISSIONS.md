# Controlling client access

Each vault represents one account boundary. Keep personal and work data in separate vaults with distinct passphrases. Open a vault as the owner in the desktop app or CLI. An owner can see and change its contents. A client is a separately configured browser host, optional local inference process or named MCP integration. These labels restrict operations inside Mnemos. They do not authenticate other applications on your computer. Protect your OS login and never pass an untrusted program your vault key.

## Review before sharing

Run `mnemos privacy` to see the active profile, number of sensitive records, number of typed memories, client rules and exclusions. Each command prompts for a passphrase. To choose a different vault, put `--vault PATH` before the command.

| Client | Starting access | What the client can do |
| --- | --- | --- |
| `browser` | Write after an explicit unlock in the extension | Discover allowed projects, search, save pasted text. Context requires the separate Review mode. An incognito popup can only read. |
| `local-ai` | Read for the explicitly launched local tool | Retrieve eligible excerpts in the selected project. Inference also requires a separate preview and approval. |
| `mcp:NAME` | Denied | A specific expiring grant and tool allowlist are required. Write enables proposals only. |

MCP labels use 1 to 60 ASCII letters, digits, dots, underscores or hyphens after `mcp:`. Choose one label for each trusted client configuration. The server binds its label and project at launch. A model cannot choose them through tool arguments.

```sh
mnemos projects
mnemos permit --client browser --project 1 --access read
mnemos permit --client local-ai --project 1 --access deny
mnemos permit --client mcp:editor --project 1 --access read --minutes 30
mnemos exclude --client mcp:editor --project 1 --conversation 3
mnemos exclude --client mcp:editor --project 1 --kind preference
mnemos privacy
```

Read permits retrieval, write also permits the client's limited input operation, and deny prevents access. Ask blocks requests until the owner sets a fresh grant. There is no background approval dialog. The optional duration runs from 1 to 43,200 minutes. An expired grant denies access, including for a normally allowed client. MCP read and write always require a duration. To revoke access immediately for subsequent requests, use `--access deny`. Use `exclude` with `--remove` to clear a specific exclusion. Exclusions also apply to claims linked to an excluded source. They survive granting access again.

The categories are `conversation`, `attachment` (indexed files), `memory` (all typed claims), `identity`, `project`, `episode`, `working`, `file` (file-related claims), `decision`, `preference` and `relationship`. A conversation ID can also identify an individual memory or indexed file. Changes are checked on each new request. Previously disclosed data, clipboard entries, active operations and external copies cannot be recalled.

## Profiles

- `mnemos privacy --mode standard` enables owner-controlled local workflows with the rules above.
- `mnemos privacy --mode private_cloud` marks newly imported transcripts and indexed files sensitive, including browser saves. Existing records retain their classifications. Review what you select and where you paste it. No provider setting is changed.
- `mnemos privacy --mode local_only` blocks MCP and browser context requests. Local owner tools and explicitly enabled loopback inference remain available. Mnemos cannot block network traffic from other software or prevent an owner from exporting data.
- Incognito is a separate session choice. The desktop uses an in-memory library. The browser option opens an existing library for restricted search without import or context.

Sensitive conversations, expired claims, suggestions, inferred and outdated information are excluded from client results. A proposal is saved privately as a suggestion with zero confidence and never overrides an existing claim. The browser and MCP return the same acknowledgment for duplicate and new submissions. The owner can inspect the saved records and revise them.

Encrypted snapshots retain sensitivity flags and exclusions. They disable MCP grants. Review browser and local AI rules after restoration. [Portable imports](portable/README.md) are sensitive by default and cannot install client grants. Keep the original vault and verify recovery independently before relying on a backup.
