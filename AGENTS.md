# Working on Mnemos

Read docs/PROJECT_STATE.md and docs/NEXT_STEPS.md before changes. Build the root workspace and apps/desktop/src-tauri separately. Work inside this checkout. Preserve unrelated changes. Use conventional commits and small testable patches. Never assume permission to publish a release, invite a collaborator, install a model, use a personal archive or connect to a provider.

- Core has no network, web server, browser access, provider dependency or telemetry. Use Vault::execute_as with a client label bound by the host for integration traffic. Never expose the privileged Vault::execute directly across IPC. Never auto-insert or transmit context. Preserve per-vault isolation, sensitivity filters, source attribution and budgets.
- All examples, test data and screenshots must be synthetic. Never put credentials, real conversation content, keys, backups, paths from someone's home directory, generated application data or logs in commits. Use temporary directories and isolated browser profiles.
- Require backward migration tests for schema changes, bounded untrusted input, rollback on failure and restore to a fresh destination. Verify offline behavior and document platform limitations honestly.
- Run cargo fmt --all --check, cargo clippy --workspace --all-targets --locked -- -D warnings and cargo test --workspace --locked. Check each affected frontend separately. Run a staged secret scan before publishing.
- Update CHANGELOG.md, ROADMAP.md and docs/{PROJECT_STATE,DECISIONS,NEXT_STEPS,KNOWN_ISSUES,BENCHMARKS}.md at milestones. State what actually ran and what remains unverified. Keep a clean build possible with locked dependency versions.

Use [Linux package checks](docs/installation/linux.md) on an isolated HOME. Audit licenses and vulnerabilities for both Rust locks and both npm locks. No desktop or extension test should touch a live account, an existing vault or a real AI runtime.
