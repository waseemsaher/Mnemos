#!/usr/bin/env bash
# Build from a clean tracked revision, never from a developer's working files.
set -euo pipefail
umask 077
export LC_ALL=C
root=$(cd "$(dirname "$0")/../.." && pwd -P)
cd "$root"
[[ $(uname -sm) == "Linux x86_64" && $EUID != 0 ]] ||
    { echo 'Use a regular user on x86-64 Linux.' >&2; exit 1; }
if (( $# > 1 )) || [[ ${1:-} != "" && ${1:-} != --offline ]]; then
    echo 'Usage: scripts/linux/package.sh [--offline]' >&2
    exit 2
fi
if [[ ${1:-} == --offline ]]; then
    export CARGO_NET_OFFLINE=true npm_config_offline=true
fi
git diff --exit-code --quiet HEAD -- ||
    { echo 'Commit or set aside tracked changes before packaging.' >&2; exit 1; }
for tool in git cargo npm cargo-about gitleaks python3 sha256sum openssl jq; do
    command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
ref=$(git rev-parse --verify 'HEAD^{commit}')
epoch=$(git show -s --format=%ct "$ref")
version=$(git show "$ref:apps/desktop/package.json" | jq -er .version)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-z0-9.]+)?$ ]] || exit 1
base=Mnemos-$version
name=$base-linux-x86_64
output=$root/target/packages
mkdir -p "$output"
dest="$output/$base-${ref:0:12}"
[[ ! -e $dest && ! -L $dest ]] || { echo 'This revision is already packaged.' >&2; exit 1; }
work=$(mktemp -d "$output/.build.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir "$work"/{artifacts,notices}
git archive --prefix="$base/" "$ref" | gzip -n >"$work/artifacts/$base-source.tar.gz"
tar -xzf "$work/artifacts/$base-source.tar.gz" -C "$work"
cd "$work/$base"
gitleaks dir --no-banner --redact .
export SOURCE_DATE_EPOCH="$epoch" CARGO_PROFILE_RELEASE_STRIP=symbols
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$root=/src"
export CFLAGS="-ffile-prefix-map=$HOME=/build -ffile-prefix-map=$root=/src"
export CXXFLAGS="$CFLAGS"
cache="$root/target/linux-package"
export CARGO_TARGET_DIR="$cache/tools"
cargo build --workspace --locked --release
(
    cd apps/extension
    npm ci --ignore-scripts --no-audit
    npm test
)
(
    cd apps/desktop
    export CARGO_TARGET_DIR="$cache/desktop"
    npm ci --ignore-scripts --no-audit
    npm run tauri build -- --no-bundle --ci -- --locked
)
for kind in cli desktop; do
    manifest=Cargo.toml
    if [[ $kind == desktop ]]; then manifest=apps/desktop/src-tauri/Cargo.toml; fi
    cargo about generate --workspace --target x86_64-unknown-linux-gnu --frozen --fail \
        --config scripts/linux/about.toml --manifest-path "$manifest" \
        --output-file "$work/notices/$kind-notices.txt" scripts/linux/notices.hbs
done
package="$work/$name"
scripts/linux/stage.sh "$cache/tools/release" "$cache/desktop/release" "$work/notices" "$package"
python3 -I -B scripts/linux/verify.py "$package"
if grep -aFrql -- "$HOME/" "$package" || grep -aFrql -- "$root/" "$package"; then
    echo 'A local path reached the package.' >&2
    exit 1
fi
# Validate the public extension key separately. Scan everything else, including
# the rest of the manifest, without introducing a blanket rule exception.
manifest="$package/extension/chromium/manifest.json"
cmp <(jq -er .chromiumPublicIdentity apps/extension/identifiers.json) <(jq -er .key "$manifest")
jq -er .key "$manifest" | base64 -d | openssl pkey -pubin -inform DER -pubcheck -noout
cp -R "$package" "$work/scan"
jq 'del(.key)' "$manifest" > "$work/scan/extension/chromium/manifest.json"
gitleaks dir --redact --no-banner "$work/scan"
cd "$work"
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" \
    -cf - "$name" | gzip -n > "artifacts/$name.tar.gz"
cd artifacts
printf '%s\n' "$ref" > REVISION
sha256sum "$base-source.tar.gz" "$name.tar.gz" REVISION > SHA256SUMS
sha256sum --check --strict SHA256SUMS
cd "$work"
mv -nT artifacts "$dest"
[[ ! -e artifacts ]] || exit 1
echo "Local build only. Run the separate installation and release checks in $dest."
