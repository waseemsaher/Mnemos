# Architecture decisions

## 001 · Single-user encrypted vault

Use a SQLCipher database per trust boundary and a fresh unlock per CLI invocation. SQLCipher handles the passphrase KDF and encryption. Use the typed key API, memory-only SQLite temporary storage, private file creation on Unix, strict tables, foreign keys, version checks and explicit transactions. Attachment blobs and FTS indexes stay in the same encrypted file. This avoids a second key hierarchy and makes a verified snapshot self-contained. Large files are capped to control memory. The OS directory and process still need protection.

## 002 · Offline retrieval and context

Use FTS5 with BM25 and normalized copies of English and Arabic tokens. Preserve the original text and role. Separate sensitive and shareable vocabularies avoid including sensitive terms in shareable ranking. Use a fixed window of 2,048 authorized matches by descending message ID and rank within each by BM25, weighting the title twice. Subsequent windows remain pageable. This favors recent imports on broad queries. An older match outside the first window can be missed by a short preview. Context excerpts are quoted, deduplicated, source-labeled and budgeted locally. A quoted instruction remains untrusted.

## 003 · Recovery without overwriting user work

SQLCipher disables SQLite's ordinary backup API for encrypted databases. Attach a new encrypted database with a bound passphrase and run sqlcipher_export within a transaction. Verify it before publication. Create temporary files beside the destination and persist without clobbering. Restore to a fresh path after validating the staged copy. Snapshot recovery retains files and IDs. Plaintext JSON is an explicit interchange format. Neither checksums nor encryption prove an archive came from a trusted sender.

## 004 · Narrow client boundaries

The trusted core exposes a versioned local request vocabulary. Privileged requests can read or write paths and must never be forwarded from arbitrary JSON clients. The optional browser host uses bounded stdio frames, browser-specific manifests, an independent unlock and an explicit operation allowlist. One process serves one popup session. No web server or credentials from the AI platform are needed. Manual paste avoids site monitoring and leaves the final send decision to the user.

## 005 · Provenance and project permissions

A typed memory has one indexed message and up to 20 previous versions. Revisions require the current version to avoid losing edits. A source must be in the same project and cannot itself be a claim. Restricting it propagates to linked memories. Deleting a source removes its dependent claims, revisions and active indexes. An explicitly proposed memory starts as a private suggestion. An import alone never authenticates authorship.

Every restricted request binds a client label from local configuration and checks authorization in the same SQLite snapshot as retrieval or mutation. One MCP server serves one project with a short-lived grant and an explicit tool allowlist. The browser uses the default vault only. Local AI receives selected excerpts after a separate approval. A malicious application with the passphrase is an owner. Use separate vaults for separate trust boundaries.

## 006 · Scoped keyword ranking

FTS5 document statistics span the entire index. A filter on rows alone could leave an excluded project's vocabulary affecting the order of visible results. Restricted clients now retrieve at most 256 permitted candidates and score an ephemeral in-memory FTS5 index built from their titles, tags and first 4,096 characters. The owner retains paginated 2,048-match ranking windows. This bounds client ranking work and keeps the authorization path separate from global owner search.

## 007 · Portable data and recovery

Encrypted snapshots retain internal identities and file bytes. MCP access must be granted again after recovery. Plaintext migration ZIPs carry records and a checksum inventory without client authorization. Imported records start sensitive. Protected originals stay out of these packages. Explicit reconstruction only checks immediate files in selected directories. An incremental package requires its exact full base. Do not treat a digest inside an untrusted archive as a signature.

## 008 · Independent desktop and local runtime

The Tauri host has a separate Cargo workspace so the core and CLI build without a graphical stack. IPC accepts typed requests and resolves file paths through native pickers. The webview has a restrictive content policy, bundled fonts and no remote application origin. The idle timer can invalidate the renderer while an authorized job finishes. The optional provider client binds its preview to the project, source records, target and exact payload, checks the selected runtime after approval and never tries a different provider on failure.

## 009 · No assumptions about provider memory

A full local preview never records a transmission. Only an explicit owner confirmation of the exact preview records short-lived per-source metadata. Later requests must explicitly assert that the destination retains the earlier handoff. Expiry, source changes and fresh recovery make the excerpt eligible again. The feature cannot establish actual provider token usage or guarantee savings. See [manual continuation](CONTEXT.md).

## 010 · Selected chat copies

The [timestamped chat reader](importers/README.md#resume-from-a-timestamped-text-copy) has a distinct format selector. It uses a fixed offset in a user-selected text file and discards preamble metadata. Ordinary text imports keep their existing behavior. These transcripts start sensitive because previous discussions can include personal details that a pattern check would miss. The owner can find and review them without exposing them to integration clients.

## 011 · Review the profile as well as the text

A local model approval binds the privacy profile alongside the task, project, ordered sources and exact transfer. The provider client checks the live scope and profile before preflight, after preflight and after running the model. The desktop separately checks the session, mode and native confirmation. A change can invalidate a pending request even when the words are identical. No check can recall an already transmitted payload.

## 012 · Avoid unnecessary prefix expansion

A single ASCII term of at least three characters can use exact FTS5 matching once a range check shows there are no longer matching tokens. The connection uses temporary vocabulary views inside the same snapshot. A restricted client only checks the shareable index. The owner also checks private terms when requested. No vocabulary is copied into the main database. Unicode, short and multi-term inputs keep prefix matching. The regression test compares returned IDs and order to the original query through changes of sensitivity.

## 013 · Linux archives and recovery

The archive builder reads a committed Git revision, pins both Rust and npm dependency graphs, and packages the default desktop separately from the optional local AI client. Offline guides and notices travel with the archive. Verification compares the full inventory, resolves shared libraries and exercises the compiled tools in a disposable home. Installation and real desktop interaction have separate checks to keep their requirements explicit.

## 014 · Privacy rules for old and new records

A new detector alone cannot update existing FTS5 membership or remove an older file from portable exports. [Schema 6](../crates/core/src/migrations/006_privacy.rs) runs under the same write transaction as the version change. It examines one record at a time. Newly protected attachment hashes cover all aliases across projects. Only an encrypted original and, when needed for linked memories, a message-free source reference remain. A failed upgrade rolls back both data and version. The cost of this one-time scan depends on the amount of previously shareable text.

A shared set of [fictional test strings](../tests/fixtures/assignment-patterns.json) exercises the Rust and TypeScript detectors. The core checks unshortened text before preparing excerpts and checks again before an owner removes sensitivity. Identical portable claims require fresh review because destination permissions cannot be inferred from a content match.

## 015 · Idle lock during browser I/O

The native process hands one request and response at a time between its I/O thread and vault owner. Neither a partially delivered request nor a browser blocked on its output pipe can keep the vault thread waiting indefinitely. An authorized database operation can still finish. The popup also clears its draft on its own timer.

## 014 · Explicit automation scopes

The owner authorized automatic capture and composer insertion after initial consent. Schema 7 separates that consent from manual browser permissions. Account/origin grants have one fixed project and explicit source edges. Retrieval filters source provenance before ranking. Missing visible identity or unstable message identifiers pause capture. The service has no TCP listener and starts locked. A browser extension cannot configure grants from a content script. Automatic extraction records conservative user statements, never confirmed facts or assistant suggestions. Source deletions have tombstones, owner edits survive supersession and restored backups require new grants. The current milestone does not implement general semantic memory or claim live provider compatibility.

## 015 — Explicit custom vaults and shared browser-profile identities

Browser setup must name the same vault as the desktop rather than silently routing to the default. Keep native unlock backward compatible, reject relative paths, never create missing files, advertise capability support and isolate browser configuration by selected path.

When a provider has no reliable visible account identity, keep per-account automation paused. Offer an optional random per-origin browser-profile scope only behind explicit acknowledgment that all accounts at that origin will share memory. This is a deliberate broadening of scope, not proof of account identity. The checkbox is off by default. Native encrypted consent, destination/project/source filtering, sensitivity rules, revocation and the prohibition on independent submission remain in force.
