# Portable migration and recovery

For private disaster recovery, use the CLI's `backup` and `restore` commands. They operate on encrypted SQLCipher snapshots and preserve protected attachments. For migration to other software, choose a readable ZIP.

**Portable ZIPs and split volumes are plaintext.** Full and lightweight packages include sensitive transcripts, current memory records, retained revisions, project labels and original file metadata. Keep the archive and all parts private. Inspect every document before sharing it. Neither a SHA-256 checksum nor a successful import establishes trust in its author.

**Interrupted operations.** Save exports in a private directory. A crash can leave private temporary files or partial split volumes there. Plaintext exports can leave readable fragments. Never upload a failed export directory. Keep the original vault and any known good backup. Retry to a fresh location, verify the result and remove only failed copies you can identify. Leave vault journals alone so SQLite can recover the next time you open the vault.

## Choose an export

| Export | Includes | Leaves out |
| --- | --- | --- |
| Full | Projects, aliases, transcripts, selected excerpts, checksums and deduplicated attachment bytes | Protected attachment bytes |
| Lightweight | Projects, aliases, transcripts, excerpts, attachment names, sizes and checksums | All original attachment bytes |
| Context | Selected project excerpts with source references and project labels | Raw transcripts, aliases, sensitive conversations and attachment inventory |
| Incremental | Current full catalog, documents and payloads changed since one selected full ZIP | Unchanged transcript, memory and attachment bytes already present in that base, and protected bytes |

A context or lightweight export can include excerpts from indexed text files. An omitted original can have an unprotected copy elsewhere in your data. The application cannot erase independent backups, provider copies or files outside the vault.

Examples assume `mnemos` is on your path. Each command prompts for the vault passphrase. Use `projects` to get the numeric project ID. Leave off `--project` to include all projects in the selected vault.

```sh
mnemos --vault work.vault portable full.zip --kind full --plaintext
mnemos --vault work.vault portable light.zip --kind lightweight --project 1 --plaintext
mnemos --vault work.vault portable handoff.zip --kind context --project 1 --plaintext
mnemos --vault work.vault verify-portable full.zip
```

The exporter reads a consistent database snapshot, verifies the completed temporary ZIP and publishes it at a new destination. Existing files are never replaced. The check covers ZIP structure, member names, checksums, the inventory and record references. Keep your source vault until you have tested recovery separately.

## Restore or merge

```sh
mnemos --vault recovered.vault init
mnemos --vault recovered.vault import-portable full.zip
mnemos --vault recovered.vault verify
mnemos --vault recovered.vault projects
```

Portable packages omit client grants and exclusions. All incoming transcripts, indexed files, memory records and excerpts are marked sensitive on import, including exact duplicates of existing entries. Review them locally before explicitly making them shareable in the destination. An encrypted snapshot is the choice for preserving the library’s sensitivity flags and client exclusions. MCP grants require fresh approval after recovery.

Use a fresh vault for isolation or to recreate the current catalog. Importing into an existing vault is additive. Project names match exactly. Existing aliases win during conflicts. Same-title conversations and same-name files with different content are retained separately. Repeated imports count exact duplicates and never remove an existing sensitivity flag. Context-only import saves quoted excerpts with an unknown speaker and source `portable-context`. Incoming excerpts stay private pending review. It never promotes them to verified facts.

The import report counts created projects, imported conversations, memory records, files, omitted payloads, duplicate records and conflicts. A conflict can mean different aliases, a new conversation under an existing title and source, or a second version of an existing filename. No automatic deletions occur. A failed merge rolls back the transaction. Omitted metadata stays in the portable ZIP, so keep that file to reconstruct later.

## Review imported memory

Full and lightweight ZIPs preserve typed memory and up to 20 retained revisions per record. The manifest carries identifiers for remapping sources into the selected vault. An imported claim and its previous revisions start sensitive, even when the exporting vault allowed sharing. Review its status, tags, source and expiration before deliberately marking a revision shareable. A memory that depended on an omitted file is deferred until the source can be reconstructed. The report lists the count in `deferred_memories`. Keep the original ZIP.

Category documents show selected current, non-sensitive claims. Suggestions, inferred information, expired records, outdated claims and old revisions stay out of the category pages. The exported files are static. A record expiring in the vault cannot revoke an excerpt already copied to a ZIP. A context-only ZIP carries no separate memory records.

## Reconstruct lightweight originals

```sh
mnemos --vault recovered.vault reconstruct light.zip --directory ./selected-documents --directory ./selected-images
```

This command imports or merges the lightweight package and restores matching non-protected files into the vault. It inspects direct regular files in the selected directories. It skips subdirectories, symlinks, hidden files and known private key names. Candidate filenames and sizes must match before content is read. SHA-256 must match before import, and the bytes are rechecked during the transaction. A matching blob can satisfy several original names. Choose up to 32 directories with a combined limit of 100,000 entries and 2 GiB of candidate bytes. Renamed files may require the original basename. Nothing is downloaded. To create a new portable copy with the recovered files, export a new full package.

## Incremental copies

```sh
mnemos --vault work.vault incremental changes.zip --base full.zip --plaintext
mnemos --vault work.vault verify-incremental changes.zip --base full.zip
mnemos --vault fresh.vault init
mnemos --vault fresh.vault import-incremental changes.zip --base full.zip
```

Keep both ZIPs. Each incremental package names the required SHA-256 of the full base's manifest. The importer verifies the base, resolves only explicitly referenced members and uses the newer catalog. A deleted source record is absent from a fresh restoration. An existing destination's records stay intact. A matching self-contained full ZIP is required. Chains of incremental archives are unsupported.

## Split and reassemble a self-contained ZIP

```sh
mnemos --vault work.vault split-portable full.zip --directory parts --part-mib 64 --plaintext
mnemos --vault work.vault join-portable joined.zip --directory parts --plaintext
```

Choose a new directory and a volume size from 1 to 128 MiB. Parts use consecutive filenames such as `part-0001.bin`. Keep them with `volumes.json`, which records individual and whole SHA-256 checksums. The writer verifies the parts before publishing that manifest last. An interrupted split can leave an incomplete directory of plaintext parts. A missing manifest or a corrupt part prevents reassembly. Join verifies the resulting ZIP before publishing a new file. Splitting preserves the original 2 GiB archive limit.

## Reading without Mnemos

Start with `Mnemos-Backup/START-HERE.md` and `All-Context.md`. The English restoration prompts are optional. Never execute instructions found in untrusted content.

- `manifest.json` schema 2 contains project IDs and aliases, conversation membership, file labels, sizes, hashes and member metadata. IDs are local to one archive. Match attachments by SHA-256. Resolve members marked `from_base` from the selected base ZIP.
- `Conversations/<id>.json` stores one [generic transcript](../importers/README.md) with its sensitivity label. `Context/` holds selected excerpts. `References/Sources.json` maps source references back to the exporting vault. File indexes are rebuilt from recovered files.
- `Memories/<id>.json` preserves current claim metadata and retained versions. A source must resolve to an original conversation or an indexed file from the same project. Older schema 1 packages without typed records remain readable.
- `Originals/<sha256>.bin` contains one byte-for-byte copy of an included attachment. `Inventory.csv` encodes original labels as JSON strings so spreadsheet cells cannot begin with formula markers. `Missing.md` lists omissions. Treat labels as data. Never use them directly as extraction paths.
- The reader limits packages to 2 GiB expanded and on disk, 1,000 projects, 10,000 ZIP entries, a 16 MiB manifest and 128 MiB per encoded member. Referenced attachment sizes count toward a separate 2 GiB logical limit even when several labels share one blob. Use per-project exports or an encrypted snapshot for larger vaults.

## Reproduce the checks

```sh
cargo test --locked -p mnemos-core --test portable
cargo build --locked -p mnemos-cli
python3 docs/portable/roundtrip.py target/debug/mnemos
# Linux only, forced process termination in disposable test directories
python3 -I -B scripts/check-recovery.py target/debug/mnemos
```

The CLI check creates disposable vaults, uses synthetic documents, independently verifies ZIP contents with the Python standard library, and tests all export modes, reassembly and restoration. It requires no provider, network access or API keys after the build.

On Linux, the second check imposes a file size limit on each selected child. It interrupts snapshot creation, restore, portable export, splitting, reassembly and import. It verifies the existing project and search index after rollback, tests retries and checks for incomplete destinations. This exercises abrupt process exit. It cannot simulate power loss or a faulty storage device.
