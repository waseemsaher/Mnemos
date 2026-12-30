# Known limits

- No independent security audit, stable binary installer, key recovery, automatic updates or keychain integration. Use a trusted local directory. Protect clipboard contents, passphrases, source exports and device access.
- Projects organize data within one unlocked vault. They are not separate authentication domains. The default browser vault can expose all its project names to the unlocked popup.
- Export formats vary. ChatGPT and Claude fixtures cover subsets of text exports. A label does not prove authorship. ZIP64, password-locked outer archives and arbitrary embedded documents are unsupported. See [import limits](importers/README.md).
- Context uses quoted excerpts and a byte heuristic. It may omit older decisions or truncate a sentence. There is no general prompt injection defense for a model reading untrusted text. Always review what you paste.
- Results favor newer imports for queries with more than 2,048 hits. Older results remain pageable. Searching rare terms within a narrow project in a very large mixed collection can require additional work. A warm query timing excludes the CLI passphrase derivation and startup.
- Explicit JSON export is plaintext, including sensitive transcripts. It preserves sensitivity labels on re-import but omits projects and originals. Encrypted snapshots are the complete recovery path.
- No automatic website capture, remote synchronization, account detection or provider retention controls. Browser storage outside the extension, pastes and external copies cannot be revoked.
- Large imports can allocate the entire largest supported member or conversation. No claim is made about every 4 GB system, attached filesystem, browser or GPU. See [measurements](BENCHMARKS.md).
