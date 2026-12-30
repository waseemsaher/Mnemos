# Local application API (development)

Rust callers use `mnemos_core::{Vault, default_path}`. Each vault represents one account or trust boundary. Use a different vault and password for work. Projects group data within one vault. Clients are trusted local applications after unlock. Only expose a restricted subset across each IPC boundary. Never expose paths or backup operations to remote or extension callers.

Vault::execute takes a JSON object with an `op` discriminant. It returns JSON or an error. IDs, sizes and timestamps are integers (UTC Unix seconds). Strings are plain text, including Markdown, never render as HTML. Required fields follow the operation, optional fields use ?. Arrays below are the direct result.

- stats → {projects, conversations, messages, files, bytes, last_backup: number|null} (counts, database bytes, last backup time)
- projects → [{id,name,aliases:string[],conversations,files,updated}]
- project name aliases?:string[] → {id} (create or update aliases, exact project name)
- import project:number title data:string format?:txt|md|json|jsonl|chatgpt|claude source?:string sensitive?:boolean → {imported,duplicates,files} (counts, source override for manual text only)
- import_file project path format:txt|md|json|jsonl|chatgpt|claude|legacy|file sensitive?:boolean → {imported,duplicates,files} (file stores original, indexes supported text)
- conversations project?:number limit?:number offset?:number → [{id,project,title,source,updated,messages:number,sensitive:boolean}]
- messages conversation:number offset?:number limit?:number → [{id,role,content,timestamp:number|null}] oldest first
- search project?:number query:string limit?:number offset?:number → [{id,conversation,project,title,source,role,excerpt,timestamp:number|null,sensitive:boolean}] (id = message, excerpt plain)
- context project:number budget?:number level?:number query?:string conversation?:number → {text,estimated_tokens:number,sources:[{conversation,message,title,source}]} (1–5000 estimated tokens, default 500, levels 0–4, default 2, sensitive excluded)
- files project?:number limit?:number offset?:number → [{id,project,name,sha256,size,protected:boolean,indexed:boolean}]
- extract file:number path → {bytes} (explicit plaintext save, new file only)
- move conversation:number project:number → {id}
- sensitivity conversation:number sensitive:boolean → {id}
- forget conversation:number → {id} (file indexes removed through forget_file)
- forget_file file:number → {id}
- backup path → {bytes} (new encrypted full snapshot using same passphrase)
- export path project?:number → {bytes} (new plaintext JSON, conversations only, explicit warning required)
- verify → {ok:true}

Limit defaults to 50, max 100. Results may be shorter for large records. Errors must be surfaced safely without echoing secrets. Rust `Vault::restore(from:&Path,to:&Path,passphrase:&str)->anyhow::Result<Vault>` verifies an encrypted backup and creates a new vault only. `Vault::open` never creates files. Auto-lock by dropping Vault. No network transport.
