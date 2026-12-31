# Importing conversations and migration archives

Use data you are entitled to import. Select the correct vault and project first. Keep a separate vault for work and check your organization's rules before moving any records. The importer reads a file you select. It never signs into an account, fetches links, executes an export viewer or monitors browser activity.

## Quick check

From the repository root, build the CLI and try the synthetic examples in a new vault. The CLI prompts for the passphrase on each command. Replace `1` with the project ID it returns.

```sh
cargo build --locked -p mnemos-cli
target/debug/mnemos --vault demo.vault init
target/debug/mnemos --vault demo.vault project Madar
target/debug/mnemos --vault demo.vault import crates/importers/tests/fixtures/chatgpt.json --project 1 --format chatgpt
target/debug/mnemos --vault demo.vault import crates/importers/tests/fixtures/claude.json --project 1 --format claude
target/debug/mnemos --vault demo.vault search SQLite --project 1
target/debug/mnemos --vault demo.vault verify
```

Use `--sensitive` on import to exclude all incoming text from context preparation. It remains searchable by the unlocked owner. Raw exports and files outside the vault still need your protection. Keep the original source until you verify the result. The import runs as one transaction. A late error, including a corrupt final ZIP member, rolls back changes.

## File privacy

Select **File** in the app or use `--format file` to store a protected original as an opaque attachment in an encrypted vault. The transcript readers refuse files under a `Private/` component or with recognized encrypted and signing extensions, including compound names such as `example.pem.txt`. A legacy ZIP may contain these protected entries. They remain opaque and are excluded from indexing.

The file reader checks the selected path and the resolved parent before opening a regular file. It refuses common credential directories, including `.ssh`, `.gnupg`, `.aws`, `.azure`, `.kube` and system keychain folders, as well as known credential files and bare SSH identity names. This includes browser cookie databases and copies such as `cookies.txt`, password exports, `.env` and `.env.*`, even for direct attachment reads. ZIP inspection rejects a recognized credential path in the central directory before reading any member contents. Remove these files from a separate copy of your export before importing. Protected signing attachments such as `.jks` and `.p12` can still be stored opaquely. System temporary prefixes such as macOS `/private/var/` are allowed. A nested `Private/` folder still receives protection.

File names cannot identify every secret. Do not select credentials or paste them as text. Review the package before import and keep your own originals.

## What each reader accepts

| Format | Selection | Behavior |
| --- | --- | --- |
| `txt` | UTF-8 text or a user-provided summary | One message with role `unknown`. |
| `transcript` | Timestamped chat in a text file | Keeps visible turns with their speakers and times. Marked sensitive on every import. |
| `md` | UTF-8 Markdown | `## User`, `## Assistant`, `## System`, `## Tool` or `## Unknown` on their own lines begin messages. The reader ignores heading markers inside fenced code and assigns preamble text the role `unknown`. |
| `json` | A conversation, an array of conversations or an array of messages | Keeps text, source, message roles, sensitivity and optional integer Unix timestamps. |
| `jsonl` | One conversation per line or one message per line | Bare messages form one transcript. Blank lines are ignored. |
| `chatgpt` | Conversation JSON or a downloaded ZIP | Experimental reader for the active ChatGPT branch. |
| `claude` | Conversation JSON or a downloaded ZIP | Experimental reader for Claude chat message arrays. |
| `legacy` | A ZIP with a CSV inventory | Checks recorded file hashes and keeps opaque attachments. |
| `file` | One original file | Uses the core attachment store directly. Select this when you need an exact copy of Markdown or another original document. |

All content is untrusted. An imported role or source is a label supplied by the file. It confers no authority. Mnemos does not run code, render documents as active HTML, or promote an answer to a confirmed preference.

### Resume from a timestamped text copy

Open **Import → Import file → Timestamped chat** and choose a text copy you have reviewed. You can also use **Paste text** with the same format. The CLI requires an explicit choice for a `.txt` file.

```sh
mnemos --vault demo.vault import examples/field-notes.txt --project 1 --format transcript
mnemos --vault demo.vault search contour --project 1
```

Use the [fictional bilingual example](../../examples/field-notes.txt) as a template. The header must include one fixed UTC offset such as `(UTC+02:00)`. Each speaker line starts with four box-drawing dashes, a space, a local date and time, a middle dot with spaces on both sides, the speaker and a closing rule. Text continues until the next speaker line. The reader accepts `You` or `User`, `Assistant`, `Codex` and `Codex progress`. A `Session status` entry is an unattributed note. These labels describe this copy format. No account connection or access to raw application logs is involved.

The reader discards the header, converts times to Unix seconds, normalizes CRLF and removes blank lines at the boundaries of each turn. The default title for a file is its filename without the last extension. Header notes and identifiers are omitted. The filename and message bodies can still contain personal information. An invalid speaker line or timestamp, an empty turn or a missing offset stops the import. Lines beginning with `──── ` are reserved, including inside code blocks. For sessions spanning a clock change or quoting another transcript, use JSON with explicit timestamps instead.

Only the unlocked owner can search this sensitive import. Review the messages locally. For a handoff, create a separate, redacted summary and [review a draft](../CONTEXT.md) before copying. Reimporting a matching copy also marks an existing duplicate sensitive. Use **Store file** separately if you need the exact original bytes.

### Generic JSON and JSONL

```json
{
  "title": "Storage review",
  "source": "meeting notes",
  "sensitive": true,
  "messages": [
    {"role": "user", "content": "Why SQLite?", "timestamp": 1704067200},
    {"role": "assistant", "content": "We can search locally."}
  ]
}
```

Choose one layout per file. Do not mix independent conversations and standalone messages. Use `user`, `assistant`, `tool`, `system` or `unknown` for the role. Timestamp units are UTC seconds. Null or omitted timestamps stay unknown. The reader falls back to the filename stem or supplied title and uses `manual` as the default source. An optional UTF-8 byte order mark is accepted. Plaintext transcript JSON omits project and file data. Use an encrypted snapshot for full recovery.

### Provider exports

**ChatGPT.** Follow [OpenAI's export instructions](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data). Select the downloaded ZIP or one of the [conversation JSON files](https://help.openai.com/en/articles/9106926-transfer-exported-conversations-between-chatgpt-accounts). The adapter walks `mapping` backwards from `current_node` or from a single unambiguous leaf, then restores chronological order. It takes visible user and assistant strings from text and multimodal text parts, drops fractional seconds and skips alternatives, hidden messages, tool calls, image pointers and account metadata. Cycles and dangling references on the selected path fail the import. If the export has no selection, all nodes must form one chain.

**Claude.** Follow [Anthropic's export instructions](https://support.claude.com/en/articles/9450526-export-your-claude-data). Download each ZIP manually if your export contains multiple parts. Import each separately. The reader looks for `chat_messages`, maps human senders to `user`, reads text blocks or the older `text` field, and accepts RFC 3339 message timestamps. Tool and other non-text blocks are skipped. Flat message arrays keep their given order. The experimental linked variant uses `uuid`, `parent_message_uuid` and an optional `current_leaf_message_uuid` to select a single chain. Several alternate replies without a selected branch make the import fail. This compatibility path is covered by synthetic examples. Links in a provider manifest are never followed.

Both ZIP adapters read `conversations.json` and numeric variants such as `conversations-000.json` in the archive root or a single wrapper directory. The unnumbered file comes first, followed by numbered files in numeric order. Each shard must be a complete JSON document. Conflicting wrapper directories and repeated shard numbers fail the import. Missing shard numbers cannot establish whether an export is complete. Choose the provider explicitly. A transcript with no supported visible text is skipped. The operation fails when no readable conversations remain. Neither adapter imports binary uploads or assumes that an export contains a complete account history. The tested schemas use synthetic files. A change in a provider's format may require a reader update.

This is local file import only. There is no automated service access, scraping or account-to-account provider write. Review the applicable [OpenAI terms](https://openai.com/policies/terms-of-use/) and [Anthropic terms](https://www.anthropic.com/legal/consumer-terms) when choosing what to export and share.

## Existing migration ZIPs

The following layout can sit directly at ZIP root or inside a single wrapper folder.

```text
START-HERE.md
All-Context.md
Inventory.csv
Context/topic-01.md
Originals/outline.pdf
Originals/source/main.rs
Originals/archive.zip
Private/signing-a.enc
```

1. The importer locates the three marker files and parses UTF-8 CSV with or without a BOM. It recognizes normalized header names such as `Relative Path`, `Backup Path`, `Path`, `SHA-256`, `Size (Bytes)` and `Protected`. Size is optional. Use a 64-digit hex checksum of the exact stored bytes. Use relative paths. Windows separators in CSV are converted to slashes.
2. Every `Originals/` and `Private/` file needs a row. The importer checks every row, including those covering optional documentation. Missing files, ambiguous mappings, duplicate rows, invalid sizes and checksum mismatches fail the import. A shared relative filename can omit its directory only when it resolves to one file.
3. Unprotected UTF-8 `.md` and `.txt` files below `Context/` up to the message limit become transcripts with source `legacy` and role `unknown`. Other members are managed copies. The vault may index supported text attachments. Nested ZIPs, PDFs and application packages remain binary attachments.
4. The inventory, paths under `Private/`, files flagged protected in the CSV, and common key or encrypted extensions stay opaque. Copies of the same protected bytes within the package are also excluded from indexing. No decryption of protected attachments is attempted.
5. The importer never extracts member paths to the filesystem. All file contents are read inside the vault transaction. ZIP-level password protection is unsupported. Keep sensitive material in individually encrypted files inside a regular ZIP and retain the original protected archive.

A matching inventory proves only that the bytes agree with that inventory. It cannot establish who created the archive or whether a file is safe. Keep the whole migration sensitive when its documentation could describe confidential material.

```sh
target/debug/mnemos --vault demo.vault import package.zip --format legacy --project 1 --sensitive
target/debug/mnemos --vault demo.vault files --project 1
target/debug/mnemos --vault demo.vault verify
```

## Resource limits

| Resource | Maximum |
| --- | --- |
| File or total expanded ZIP | 2 GiB |
| ZIP members and central directory | 10,000 members and 16 MiB |
| Legacy inventory | 8 MiB, 128 columns |
| Managed attachment | 128 MiB or a smaller caller-supplied budget, checked before allocation |
| Single encoded JSON record | 160 MiB including metadata |
| Records in one JSON or JSONL input | 100,000 |
| Conversation | 100,000 messages and 128 MiB of message text |
| Message or plain text input | 4 MiB |
| Title, source and archive path | 1,024, 128 and 4,096 UTF-8 bytes respectively |

The reader accepts conventional single-disk ZIPs with stored or deflated files. It rejects ZIP64 end records, links, traversal paths, ambiguous names, overlaps and inconsistent headers. Oversized provider archives may contain individually importable JSON parts. Large identifiers or unusual formats can require manual conversion. Content is streamed per file or conversation with explicit caps. The current reader can hold a full individual attachment or encoded conversation in memory.

## Reproduce the synthetic migration check

The Python standard library is only needed for this additional development test. All input is generated locally. The script never searches for existing backups. It creates 305 original files, including two inert opaque samples, and 58 summaries. The APK-shaped fixture is a ZIP of plain text. It contains no executable code.

```sh
cargo test --locked -p mnemos-importers
cargo build --locked --release -p mnemos-cli
python3 docs/importers/synthetic_migration.py --test target/release/mnemos
```

For a larger trial, reserve at least 3 GiB of free disk space and choose a disk-backed temporary directory. The following command adds 484 MiB of reproducible binary payload. The test checks checksum rollback, counts, duplicate import, Arabic lookup, opaque attachments, backup, fresh restoration and extraction. It prints wall times including unlock and, on Linux, peak child RSS. Disposable data is removed when the test exits normally.

```sh
mkdir -p target/migration-check
python3 docs/importers/synthetic_migration.py --test target/release/mnemos --work-dir target/migration-check --size-mib 484
```

To create a small reusable sample instead, run `python3 docs/importers/synthetic_migration.py --write sample.zip`. It refuses to replace an existing file.

### Recorded trial

One release-mode run on x86-64 Linux (Omarchy 4.6.1, Ryzen 5 5625U, 14 GiB reported RAM, Rust 1.101.0, SQLCipher 4.21.0) used 484 MiB of binary payload. The synthetic ZIP was 507,600,069 bytes. The resulting vault and encrypted snapshot were each 519,032,832 bytes. The script verified 308 managed files, including the three package metadata files, and 62 indexed messages. The opaque bytes survived restoration unchanged.

| Operation | Wall time including CLI startup and unlock |
| --- | ---: |
| Legacy import | 5.379 s |
| Repeat import | 1.362 s |
| Verify | 4.662 s |
| Encrypted snapshot | 10.517 s |
| Restore | 7.152 s |

Peak child-process RSS was 29,812 KiB across these checks. This single trial included concurrent development activity and the operating system's file cache. The synthetic binary files averaged about 1.6 MiB each. A package with a single 128 MiB attachment can require substantially more memory. These figures describe the tested workload only.
