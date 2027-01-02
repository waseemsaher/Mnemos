# Continuation checklist

## Automation continuation

Validate real provider layouts and reliable account identity before broad compatibility claims. Extend beyond the conservative user-statement extractor and fixed project routing. Add persistent semantic indexing only with an explicitly selected embedding model. Complete inference scheduling, system tray support and platform-specific service transports. Preserve manual workflows, source grants, deletion tombstones and fresh consent after recovery. See [the automation guide](automation/README.md) for the working implementation and precise gaps.

## Current setup repair

Validate the selected-vault flow and the optional shared-profile warning with real users. Preserve separate-account mode as the default. Do not infer consent to cross-account sharing from a generic request to fix setup. Never copy an existing user vault into a build or replace it while updating extension binaries.

## For each Linux preview

Check out the intended source revision, inspect [the verification record](PROJECT_STATE.md) and keep release data synthetic. Run the entire locked Rust suite with loopback available, rerun both npm audits and the native browser tests, and repeat the offline trace with tracing permitted. Confirm that the full Chromium and Firefox workflows pass with the matching popup and host.

Run `scripts/linux/isolated-check.sh "$package" --extended` using the [archive verifier with installation](installation/linux.md#build-and-check-a-local-package) in an isolated regular account. Run `python3 -I -B scripts/check-recovery.py "$package/bin/mnemos"` on Linux with synthetic test fixtures. Exercise the exact unpacked and installed builds on WebKitGTK, including clipboard revocation, Arabic input, the backup picker and a fresh restore. Run the [MCP SDK check](mcp/README.md#verification) and portable round trip on the packaged binaries. Keep unverified platforms out of the published artifacts.

## Ongoing validation

1. Check the current [state](PROJECT_STATE.md), [issues](https://github.com/waseemsaher/Mnemos/issues) and [CI](https://github.com/waseemsaher/Mnemos/actions). Reproduce any failures on synthetic fixtures. Keep root Rust, Tauri, both browser targets and audits in the release gate.
2. Test exact handoff contents with multilingual terms, alternate project names, code identifiers, quoted instructions and changed permissions. Treat provider retention as unknown. Require an explicit assertion before suppressing previous excerpts.
3. Exercise both desktop configurations, real WebKitGTK under isolated Wayland and a clean Linux package installation. Verify checksum failures, removal, preserved user files and a fresh independent restore. Publish only tested build targets.
4. Measure startup, memory and typing on reference machines, including physical low-memory hardware. Validate Windows and macOS desktop builds and distribution separately. Test browser compatibility before broadening the matrix.
5. Check any external integration against current official documentation. Verify opt-in and offline fallback with synthetic inputs first. Live model quality, GUI clients and keyrings require isolated test environments. Never install model weights or provision a user's credential store as a test.

Keep [known limitations](KNOWN_ISSUES.md) and [benchmark evidence](BENCHMARKS.md) in sync with release notes. A clean working tree, conventional commits and independently reproducible recovery matter more than a version label.
