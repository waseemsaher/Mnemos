# Development and dependency policy

Follow [AGENTS.md](../AGENTS.md) and the source-build [prerequisites](INSTALL.md). The workspace separates trusted storage and retrieval in `crates/core`, format readers in `crates/importers`, and process boundaries in `apps/cli`, `crates/native-messaging`, `crates/mcp` and `crates/providers`. The [Tauri host](desktop/README.md) is a separate Rust workspace. Add crates only for independently useful behavior. Use `cargo tree -p mnemos-cli` to see runtime dependencies.

## Local checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked -p mnemos-cli -p mnemos-native-messaging
scripts/check-offline.sh
cargo deny check
gitleaks git --staged --redact
(cd apps/extension && npm ci --ignore-scripts && npm test && npm audit)
(cd apps/desktop && npm ci --ignore-scripts && npm run build && npm audit)
(cd apps/desktop/src-tauri && cargo fmt --package mnemos-desktop --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
(cd apps/desktop/src-tauri && cargo clippy --locked --all-targets --features local-ai -- -D warnings && cargo test --locked --features local-ai && cargo deny --all-features check advisories licenses sources)
(cd apps/desktop && npm test)
scripts/linux/test.sh
```

Install the [Playwright test browser](desktop/README.md#validation-and-limits) before the desktop renderer tests. The offline trace needs Linux and strace. It checks a real CLI workflow for IP socket calls. It does not cover third-party programs, every build target or future plugins. Browser protocol, synthetic profile and resource tests are in the [extension guide](extension/README.md). Use [benchmark instructions](BENCHMARKS.md) to measure performance changes.

## Dependencies and release checks

Use the [Linux package build and verification procedure](installation/linux.md#build-and-check-a-local-package) to prepare a local archive from committed source. The CI debug fixture checks installation mechanics. Test the exact release archive independently before publication.

Use committed Cargo and npm locks. Update deliberately, examine upstream changelogs, licenses, transitive build tools, install scripts and platform-specific dependencies. Check cargo-deny advisories, origins, bans and licenses plus npm audit. Review all warnings. The Rust workspace permits multiple versions for platform support and path-only private workspace packages. The bundled SQLCipher source includes additional licensing metadata. Linux links OpenSSL. Windows and macOS build vendored OpenSSL. Preserve required third-party notices and verify actual binaries before redistribution. Do not bundle models. The extension has no runtime JavaScript packages.

Run tests from a clean checkout and verify fresh recovery. Record platform and limitations. Scan Git history and release contents. Use a tagged SemVer prerelease until release gates are met. Include SHA-256 checksums for each distributable artifact. A checksum is useful only if the expected value comes from a trusted source. Never publish private fixtures or signing material.

## Adapter and plugin development

Declare exactly what an adapter can do, as in [adapters.ts](../apps/extension/src/adapters.ts). Treat new site access, filesystem access or network calls as explicit permissions requiring their own review. Review the provider's official methods and terms. Bound all messages and files, keep tests synthetic and include failure and revocation paths. New clients must define a narrow typed interface, filter before retrieval, reject unknown fields and keep all untrusted content inert. Do not forward the privileged core dispatcher. There is no automatic plugin discovery or arbitrary code-loading API.

See [implementing a provider](providers/README.md#development-and-verification) and [MCP tool boundaries](mcp/README.md#tool-boundaries) before adding an integration. An adapter should expose a pure preview, a capability check, explicit consent bound to the exact data, and a deterministic fallback. Document data recipients, failures and version compatibility.
