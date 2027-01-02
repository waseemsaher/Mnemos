#!/bin/bash
# All artifacts are inert. Run under an ordinary Linux user, outside sudo.
set -euo pipefail
umask 077
export PATH=/usr/bin:/bin LC_ALL=C
unset CDPATH
(( EUID != 0 )) || { printf '%s\n' 'Run tests without root privileges.' >&2; exit 1; }
source_dir=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
tmp=$(mktemp -d /tmp/mnemos-install-test.XXXXXXXX)
trap 'find "$tmp" -xdev -depth -delete' EXIT
trap 'exit 1' HUP INT TERM
release="$tmp/Mnemos test package"
version=0.3.0-alpha.1
desktop_id=io.github.waseemsaher.mnemos.desktop
bins=(mnemos mnemos-native mnemos-mcp mnemos-local mnemos-desktop mnemos-service mnemos-service-client)
checks=0
current='initialization'
trap 'printf "Test failed during %s at line %s\n" "$current" "$LINENO" >&2' ERR
if command -v shellcheck >/dev/null; then
    shellcheck --severity=warning "$source_dir"/{install,uninstall,test}.sh
fi
for name in install uninstall test; do bash -n "$source_dir/$name.sh"; done

prepare_home() {
    export HOME="$tmp/$1"
    export XDG_DATA_HOME="$tmp/$1-data"
    mkdir -p "$HOME/.local/share/Mnemos" "$XDG_DATA_HOME/Mnemos"
    printf 'unrelated work\n' > "$HOME/.bashrc"
    printf 'vault marker\n' > "$XDG_DATA_HOME/Mnemos/memory.vault"
    bin=$HOME/.local/bin
    dest=$HOME/.local/lib/mnemos/$version
    entry=$XDG_DATA_HOME/applications/$desktop_id
}
package_command() {
    env -i PATH="$PATH" HOME="$HOME" XDG_DATA_HOME="$XDG_DATA_HOME" "$@"
}
install_test() { package_command "$release/install.sh" "$@"; }
remove_test() { package_command "$release/uninstall.sh"; }
refuse() {
    if "$@" > "$tmp/out" 2>&1; then
        printf 'Unexpected success during %s\n' "$current" >&2
        exit 1
    fi
    checks=$((checks + 1))
}
pristine() {
    [[ $(< "$HOME/.bashrc") == 'unrelated work' ]]
    [[ $(< "$XDG_DATA_HOME/Mnemos/memory.vault") == 'vault marker' ]]
    [[ ! -e $dest && ! -L $dest ]]
    [[ ! -L $entry && ! -e $entry ]]
    checks=$((checks + 1))
}
checksums() {
    (cd "$release" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
}

mkdir -p "$release"/{bin,notices,extension/{chromium,firefox,scripts},share/icons}
cp -- "$source_dir"/{install,uninstall}.sh "$release/"
cp -- "$source_dir/service.py" "$release/service.py"
for name in "${bins[@]}"; do
    printf 'fictional binary %s\n' "$name" > "$release/bin/$name"
done
for file in 'notices/Test license.txt' extension/{chromium,firefox}/manifest.json extension/{scripts/register.mjs,identifiers.json} share/icons/mnemos.png README.md; do
    printf 'fixture %s\n' "$file" > "$release/$file"
done
checksums
prepare_home 'Home with spaces'
current='full install, XDG launcher, registration resources and collision checks'
install_test --desktop-entry
for name in "${bins[@]}"; do
    [[ -L $bin/$name && -x $bin/$name && $(readlink "$bin/$name") == "$dest/bin/$name" ]]
    cmp "$release/bin/$name" "$bin/$name"
done
[[ -f $entry && -L $entry && ! -f $dest/README.md ]]
grep -Fxq "Exec=\"$dest/bin/mnemos-desktop\"" "$entry"
grep -Fxq "Icon=$dest/share/icons/mnemos.png" "$entry"
cmp "$release/extension/scripts/register.mjs" "$dest/extension/scripts/register.mjs"
cmp "$release/extension/identifiers.json" "$dest/extension/identifiers.json"
(cd "$dest" && sha256sum --status --strict --check SHA256SUMS)
refuse install_test --desktop-entry
refuse install_test --cli-only
refuse package_command "$release/uninstall.sh" --force
package_command "$dest/uninstall.sh"
pristine

current='an active installer or remover holds the release lock'
exec {test_lock}< "$HOME/.local/lib/mnemos"
flock -n "$test_lock"
refuse install_test
flock -u "$test_lock"
install_test --cli-only
flock -n "$test_lock"
refuse remove_test
[[ -L $bin/mnemos && -f $dest/.installed ]]
flock -u "$test_lock"
exec {test_lock}<&-
remove_test
pristine

current='CLI-only install with unrelated existing optional command'
printf 'unrelated\n' > "$bin/mnemos-local"
install_test --cli-only
[[ -L $bin/mnemos && ! -e $dest/extension && ! -e $dest/share ]]
[[ -f "$dest/notices/Test license.txt" && ! -e $entry ]]
[[ ! -e $dest/bin/mnemos-native && ! -e $dest/bin/mnemos-local ]]
remove_test
[[ $(< "$bin/mnemos-local") == unrelated ]]
refuse install_test
[[ ! -L $bin/mnemos ]]
unlink "$bin/mnemos-local"
pristine

current='foreign files, broken symlinks and existing menu entry'
printf 'different program\n' > "$bin/mnemos"
refuse install_test --cli-only
[[ $(< "$bin/mnemos") == 'different program' ]]
unlink "$bin/mnemos"
ln -s -- "$tmp/missing" "$bin/mnemos"
refuse install_test
[[ -L $bin/mnemos ]]
unlink "$bin/mnemos"
printf 'existing menu\n' > "$entry"
refuse install_test --desktop-entry
[[ $(< "$entry") == 'existing menu' && ! -L $bin/mnemos ]]
unlink "$entry"
refuse install_test --cli-only --desktop-entry
refuse install_test --unrecognized
pristine

current='checksum corruption, traversal, duplicates and missing payload'
cp -- "$release/SHA256SUMS" "$tmp/original"
printf 'corrupt\n' >> "$release/bin/mnemos"
refuse install_test
printf 'fictional binary mnemos\n' > "$release/bin/mnemos"
for bad in '../outside' /etc/passwd 'bin//mnemos' 'bin/./mnemos' 'bin/../bin/mnemos' '$(touch marker)' 'extension/../bin/mnemos'; do
    printf '%064d  %s\n' 0 "$bad" >> "$release/SHA256SUMS"
    refuse install_test
    cp -- "$tmp/original" "$release/SHA256SUMS"
done
head -n 1 "$tmp/original" >> "$release/SHA256SUMS"
refuse install_test
grep -v 'bin/mnemos-native$' "$tmp/original" > "$release/SHA256SUMS"
refuse install_test
cp -- "$tmp/original" "$release/SHA256SUMS"
printf 'nul\0bytes\n' >> "$release/SHA256SUMS"
refuse install_test
cp -- "$tmp/original" "$release/SHA256SUMS"
[[ ! -e $release/marker ]]
pristine

current='regular GNU checksums and optional top-level registration helpers'
mkdir "$release/scripts"
mv "$release/extension/scripts/register.mjs" "$release/scripts/register.mjs"
mv "$release/extension/identifiers.json" "$release/identifiers.json"
checksums
sed -i 's|  \./|  |' "$release/SHA256SUMS"
install_test
cmp "$release/scripts/register.mjs" "$dest/scripts/register.mjs"
cmp "$release/identifiers.json" "$dest/identifiers.json"
remove_test
pristine
mv "$release/scripts/register.mjs" "$release/extension/scripts/register.mjs"
mv "$release/identifiers.json" "$release/extension/identifiers.json"
checksums

current='source symlink substituting checksum-identical material'
mv -- "$release/bin/mnemos" "$tmp/original-program"
ln -s -- "$tmp/original-program" "$release/bin/mnemos"
refuse install_test
unlink "$release/bin/mnemos"
mv -- "$tmp/original-program" "$release/bin/mnemos"
mv -- "$release/notices" "$tmp/notices"
ln -s -- "$tmp/notices" "$release/notices"
refuse install_test
unlink "$release/notices"
mv -- "$tmp/notices" "$release/notices"
pristine

current='uninstall preflight preserves extra, missing, replaced and modified files'
install_test
printf 'unexpected\n' > "$dest/.user-file"
refuse remove_test
[[ -L $bin/mnemos && $(< "$dest/.user-file") == unexpected ]]
unlink "$dest/.user-file"
mkdir "$dest/extra"
refuse remove_test
rmdir "$dest/extra"
printf 'changed\n' >> "$dest/bin/mnemos-mcp"
refuse remove_test
[[ -L $bin/mnemos && -f $dest/.installed ]]
cp -- "$release/bin/mnemos-mcp" "$dest/bin/mnemos-mcp"
mv -- "$dest/extension" "$tmp/replaced"
ln -s -- "$tmp/replaced" "$dest/extension"
refuse remove_test
unlink "$dest/extension"
mv -- "$tmp/replaced" "$dest/extension"
unlink "$bin/mnemos-local"
refuse remove_test
ln -s -- "$dest/bin/mnemos-local"$'\n' "$bin/mnemos-local"
refuse remove_test
[[ -L $bin/mnemos && -f $dest/bin/mnemos-local ]]
unlink "$bin/mnemos-local"
ln -s -- "$dest/bin/mnemos-local" "$bin/mnemos-local"
cp -- "$dest/SHA256SUMS" "$tmp/receipt"
printf '%064d  ../.bashrc\n' 0 >> "$dest/SHA256SUMS"
refuse remove_test
cp -- "$dest/.installed" "$tmp/installed"
# Even a matching hash cannot authorize a path outside the release directory.
changed=$(sha256sum < "$dest/SHA256SUMS")
printf 'Mnemos %s full no %s\n' "$version" "${changed%% *}" > "$dest/.installed"
refuse remove_test
[[ $(< "$HOME/.bashrc") == 'unrelated work' && -L $bin/mnemos ]]
cp -- "$tmp/installed" "$dest/.installed"
cp -- "$tmp/receipt" "$dest/SHA256SUMS"
remove_test
pristine

current='redirected or shared destination'
prepare_home 'unsafe'
mkdir -p "$tmp/elsewhere"
ln -s -- "$tmp/elsewhere" "$HOME/.local/bin"
refuse install_test
[[ ! -e $tmp/elsewhere/mnemos ]]
unlink "$HOME/.local/bin"
chmod 0777 "$HOME/.local"
refuse install_test
chmod 0700 "$HOME/.local"
ln -s -- "$tmp/elsewhere" "$XDG_DATA_HOME/applications"
refuse install_test --desktop-entry
[[ ! -e $tmp/elsewhere/$desktop_id ]]
unlink "$XDG_DATA_HOME/applications"
pristine

current='a menu path cannot overlap a managed installation'
XDG_DATA_HOME=$dest refuse install_test --desktop-entry
XDG_DATA_HOME=$bin/mnemos refuse install_test --desktop-entry
XDG_DATA_HOME="$HOME/invalid/../data" refuse install_test --desktop-entry
[[ ! -e $HOME/invalid ]]
pristine

current='relative XDG home falls back to ~/.local/share'
XDG_DATA_HOME=relative install_test --desktop-entry
[[ -L $HOME/.local/share/applications/$desktop_id && ! -e $entry ]]
XDG_DATA_HOME=relative remove_test
pristine

current='unusual names must remain data in a desktop entry'
prepare_home 'line $HOME `false` "quoted" 50% spaces'
install_test --desktop-entry
[[ -f $entry ]]
grep -Fq '50%% spaces' "$entry"
grep -Fq '\\$HOME' "$entry"
remove_test
pristine
prepare_home 'invalid=program'
refuse install_test --desktop-entry
install_test --cli-only
remove_test
pristine

printf 'Passed %d installation, rejection and preservation checks in private test homes.\n' "$checks"
