#!/usr/bin/env bash
# Assemble a trusted local build. This never runs the installer.
set -euo pipefail
umask 077
export LC_ALL=C
if (( $# != 4 )); then
    echo 'Usage: stage.sh CLI_BIN_DIR DESKTOP_BIN_DIR NOTICES_DIR NEW_PACKAGE_DIR' >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
cli=$(realpath -e -- "$1")
desktop=$(realpath -e -- "$2")
notices=$(realpath -e -- "$3")
mkdir -m 700 -- "$4"
dest=$(realpath -e -- "$4")
cd "$root"
mkdir -p "$dest"/{bin,extension/scripts,notices/ui,share/icons,examples}
install -m 700 scripts/linux/{install,uninstall}.sh "$dest/"
for name in mnemos mnemos-native mnemos-mcp mnemos-local; do
    install -m 700 "$cli/$name" "$dest/bin/"
done
install -m 700 "$desktop/mnemos-desktop" "$dest/bin/"
install -m 600 apps/desktop/src-tauri/icons/icon.png "$dest/share/icons/mnemos.png"
install -m 600 apps/desktop/public/licenses/*.txt "$dest/notices/ui/"
install -m 600 LICENSE docs/licenses/SQLCipher.txt "$notices"/{cli,desktop}-notices.txt "$dest/notices/"
install -m 600 apps/extension/identifiers.json "$dest/extension/"
install -m 600 apps/extension/scripts/register.mjs "$dest/extension/scripts/"
cp -R apps/extension/dist/{chromium,firefox} "$dest/extension/"
install -m 600 examples/{madar.json,field-notes.txt} "$dest/examples/"
install -m 600 PRIVACY.md SECURITY.md "$dest/"
install -m 600 scripts/linux/START-HERE.md "$dest/"
install -m 600 docs/installation/linux.md "$dest/INSTALL.md"
cd "$dest"
if [[ -n $(find . ! -type d ! -type f -print -quit) ]]; then
    echo 'Unexpected package entry' >&2
    exit 1
fi
find . -type f ! -path ./SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS
sha256sum --check --strict --quiet SHA256SUMS
