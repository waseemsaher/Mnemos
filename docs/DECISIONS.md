# Architecture decisions

## 001 · Single-user encrypted vault

Use a SQLCipher database per trust boundary and a fresh unlock per CLI invocation. SQLCipher handles the passphrase KDF and encryption. Use the typed key API, memory-only SQLite temporary storage, private file creation on Unix, strict tables, foreign keys, version checks and explicit transactions. Attachment blobs and FTS indexes stay in the same encrypted file. This avoids a second key hierarchy and makes a verified snapshot self-contained. Large files are capped to control memory. The OS directory and process still need protection.

## 002 · Offline retrieval and context

Use FTS5 with BM25 and normalized copies of English and Arabic tokens. Preserve the original text and role. Separate sensitive and shareable vocabularies avoid including sensitive terms in shareable ranking. Use a fixed window of 2,048 authorized matches by descending message ID and rank within each by BM25, weighting the title twice. Subsequent windows remain pageable. This favors recent imports on broad queries. An older match outside the first window can be missed by a short preview. Context excerpts are quoted, deduplicated, source-labeled and budgeted locally. A quoted instruction remains untrusted.

## 003 · Recovery without overwriting user work

SQLCipher disables SQLite's ordinary backup API for encrypted databases. Attach a new encrypted database with a bound passphrase and run sqlcipher_export within a transaction. Verify it before publication. Create temporary files beside the destination and persist without clobbering. Restore to a fresh path after validating the staged copy. Snapshot recovery retains files and IDs. Plaintext JSON is an explicit interchange format. Neither checksums nor encryption prove an archive came from a trusted sender.

## 004 · Narrow client boundaries

The trusted core exposes a versioned local request vocabulary. Privileged requests can read or write paths and must never be forwarded from arbitrary JSON clients. The optional browser host uses bounded stdio frames, browser-specific manifests, an independent unlock and an explicit operation allowlist. One process serves one popup session. No web server or credentials from the AI platform are needed. Manual paste avoids site monitoring and leaves the final send decision to the user.
