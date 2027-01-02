# Local application API (development)

Rust callers use `mnemos_core::{Vault, default_path}`. Each vault represents one account or trust boundary. Use a different vault and password for work. Projects group data within one vault. Clients are trusted local applications after unlock. Only expose a restricted subset across each IPC boundary. Never expose paths or backup operations to remote or extension callers.

Vault::execute takes a JSON object with an `op` discriminant. It returns JSON or an error. IDs, sizes and timestamps are integers (UTC Unix seconds). Strings are plain text, including Markdown, never render as HTML. Required fields follow the operation, optional fields use ?. Arrays below are the direct result.

- stats → {projects, conversations, messages, files, bytes, privacy:string, last_backup: number|null} (counts, database bytes, last backup time)
- projects → [{id,name,aliases:string[],conversations,files,updated}]
- project name aliases?:string[] → {id} (create or update aliases, exact project name)
- import project:number title data:string format?:txt|md|json|jsonl|chatgpt|claude source?:string sensitive?:boolean → {imported,duplicates,files} (counts, source override for manual text only)
- import_file project path format:txt|md|json|jsonl|chatgpt|claude|legacy|file sensitive?:boolean → {imported,duplicates,files} (file stores original, indexes supported text)
- conversations project?:number limit?:number offset?:number → [{id,project,title,source,updated,messages:number,sensitive:boolean}]
- messages conversation:number offset?:number limit?:number → [{id,role,content,timestamp:number|null}] oldest first
- search project?:number query:string limit?:number offset?:number → [{id,conversation,project,title,source,role,excerpt,timestamp:number|null,sensitive:boolean}] (id = message, excerpt plain)
- context project:number budget?:number level?:number query?:string conversation?:number → {text,estimated_tokens:number,sources:[{conversation,message,title,source}]} (1–5000 estimated tokens, default 500, levels 0–4, default 2, sensitive excluded)
- files project?:number limit?:number offset?:number → [{id,project,name,sha256,size,protected:boolean,indexed:boolean,sensitive:boolean,version:number,stored_at:number|null,conversation:number|null}]
- file_sensitivity file:number sensitive:boolean → {id,sensitive} (protected files cannot be made shareable)
- extract file:number path → {bytes} (explicit plaintext save, new file only)
- move conversation:number project:number → {id}
- sensitivity conversation:number sensitive:boolean → {id}
- forget conversation:number → {id} (file indexes removed through forget_file)
- forget_file file:number → {id}
- backup path → {bytes} (new encrypted full snapshot using same passphrase)
- export path project?:number → {bytes} (new plaintext JSON, conversations only, explicit warning required)
- verify → {ok:true}

Limit defaults to 50, max 100. Results may be shorter for large records. Errors must be surfaced safely without echoing secrets. Rust `Vault::restore(from:&Path,to:&Path,passphrase:&str)->anyhow::Result<Vault>` verifies an encrypted backup and creates a new vault only. `Vault::open` never creates files. Auto-lock by dropping Vault. No network transport.

### Filtering and paging

`conversation` with `conversation` ID returns a single conversations item. A `file_id` field identifies file indexes. `message_position` with `conversation` and `message` returns a zero-based `offset`. Search and conversations accept `source` (exact, ASCII case-insensitive) and `since` (conversation update time). Use `shareable_only: true` in search to omit sensitive conversations before selecting results. Only owner clients should allow unrestricted search. Context accepts `exclude`, a list of message IDs to skip. A project alias alone retrieves recent records from the named project.

Query syntax is plain text, limited to 512 UTF-8 bytes and the first 24 terms. FTS terms match prefixes. Rank within descending-ID windows of 2,048 authorized hits. Keeping window boundaries independent of page size makes older matches reachable with a stable collection. Concurrent edits may change offsets between requests.

### Explicit memory records (vault schema 2)

Use `remember` with a numerical project and optional same-project `source_conversation`. Use `revise` with a numerical memory `id` and current `version` to replace its fields. Both return the ID and new version. A stale write is rejected. These fields are flat on the request.

| Field | Meaning |
| --- | --- |
| kind | identity, project, episode, working, file, decision, preference or relationship |
| status | stated, decided, suggested, confirmed, inferred, outdated or question |
| content | Required plain text up to 32 KiB |
| pinned | Prioritize in recent context |
| sensitive | Exclude from shareable retrieval. Detected secrets and private sources also force exclusion |
| confidence | Owner-supplied integer from 0 to 100 |
| expires | Optional UTC Unix second. Expired notes remain visible to the owner |
| tags | Optional array of up to 24 strings of at most 64 UTF-8 bytes each |

`memories` accepts an optional project and normal paging. `memory` with `id` returns a single record. `memory_history` with `id` returns up to 20 previous records, newest first. Memory IDs are the conversation IDs of the single-message rows that back them. `forget` with the conversation ID deletes the note and its previous versions. Restricting a source restricts its derived memories. Forgetting a source also removes those memories. Moving a linked source across projects is blocked. Removing a restriction does not automatically publish linked notes. Suggested, inferred and outdated notes never qualify for shareable retrieval. Generic JSON conservatively marks exported notes private.

`search` accepts a missing query only if a project is supplied. It returns recent records, preferring pinned notes and confirmed claims. For developer integrations, always enforce a project boundary and explicit authorization independently.

### Permissions and client behavior

`privacy` reads the owner policy. Include optional `mode` to switch profiles. `permit` accepts `project`, `client`, `access` and optional `minutes`. `exclude` takes a project, client, boolean `blocked` and exactly one of `conversation` or `kind`. See the [policy guide](PERMISSIONS.md) for vocabulary and limits.

`Vault::execute_as(&mut self, client: &str, request: Value)` serves a configured client. Use a fixed label outside untrusted requests. A new client cannot request paths or invoke owner operations. `project_info`, `search` and `context` require one permitted project. The browser may also list visible projects and submit text. A named MCP label with expiring write access may propose unconfirmed private claims. Search uses a maximum of 20 excerpts of 300 characters. For each restricted keyword query, the service ranks up to 256 already eligible candidates with an in-memory FTS5 index. It scores the first 4,096 characters of each eligible message and its normalized title and tags. A late match remains eligible with a fallback score. Priority goes to exact text, pinned notes, BM25 relevance, confirmed or decided claims and recent IDs. Owner searches use a pin as a tiebreaker between equal scores. Exclusions apply before collecting this candidate set.

### Files and migration

IDs identify stored versions. A change to a file’s contents under the same project and exact name creates a new version. Importing an identical copy reuses its existing version. Moving an indexed file to a new project assigns a version in that project. A stored time of null means the file predates schema 4. The byte checksum is SHA-256. Opaque files are stored independently of the text index. Explicit extraction requires a new plaintext destination.

Use `portable`, `verify_portable`, `import_portable`, `incremental`, `verify_incremental`, `import_incremental`, `reconstruct`, `split_portable` and `join_portable` only from trusted callers with explicit path choices. See [portable recovery](portable/README.md) and the [typed request definitions](../crates/core/src/api.rs).

### Manual continuation receipts

The owner-only `handoff` operation accepts context fields plus `destination` (local thread alias), optional `retained`, `valid_minutes` and `confirm_shared`. Without confirmation it returns the exact context, references, count of omitted excerpts and a review digest if nonempty. With a matching digest it records the owner’s statement and returns an expiry. `clear_handoffs` takes a project and destination. `privacy` includes `confirmed_handoffs` and `confirmed_tokens`. See the [workflow and limits](CONTEXT.md).

### Automation, schema 7

Trusted owners can read automation_status and pause_automation with an id. configure_automation accepts the typed Grant in crates/core/src/automation.rs. It is a separate owner control plane. Restricted automation_request accepts only status, cursor, capture and context with a validated Scope. Native Messaging exposes automation_configure only to its unlocked Review session. The extension worker accepts configuration only from its own setup page. Content-script origin is bound from the browser sender. See automation/README.md for fields, limits, source filtering and recovery. No paths, generic dispatcher or executable tools are exposed to page content.

## Browser custom vault selection

The strict Native Messaging `unlock` request accepts an optional absolute `vault` path, bounded to 4096 platform path units. Omit it for the existing default. It opens an existing encrypted vault only. Failed unlock clears the session and never creates a file. `hello` advertises `capabilities: ["vault_selection"]` and a basename-only `vault` label while unlocked. This owner-controlled setup field is not exposed through content-script operations. Browser automation settings are partitioned by selected vault path. A shared-profile identity, when explicitly selected, is an opaque random scope identifier; its native grant retains the normal encrypted project/source and sensitivity checks.
