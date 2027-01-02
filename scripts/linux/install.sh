#!/bin/bash
# Run from a trusted, already extracted Linux release. No package code is invoked.
set -euo pipefail
umask 077
export PATH=/usr/bin:/bin LC_ALL=C
unset CDPATH
readonly version=0.3.0-alpha.1
readonly desktop_id=io.github.waseemsaher.mnemos.desktop
readonly all_bins=(mnemos mnemos-native mnemos-mcp mnemos-local mnemos-desktop mnemos-service mnemos-service-client)

fail() { printf 'Mnemos install failed. %s\n' "$*" >&2; exit 1; }
usage() {
    printf '%s\n' 'Usage: ./install.sh [--cli-only | --desktop-entry]' \
        'Default: install all seven programs and supporting files in your home.' \
        '--cli-only       Install the CLI, notices and uninstaller only.' \
        '--desktop-entry  Also create a user-level menu entry for the desktop app.'
}
mode=full
desktop=no
(( $# <= 1 )) || { usage >&2; exit 2; }
case ${1:-} in
    '') ;;
    --cli-only) mode=cli ;;
    --desktop-entry) desktop=yes ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
esac

(( EUID != 0 && EUID == UID )) || fail 'Use your normal user account.'
[[ $(uname -sm) == 'Linux x86_64' ]] || fail 'This package requires x86-64 Linux.'
[[ -n ${HOME:-} && $HOME == /* && $HOME != / ]] || fail 'An absolute user home is required.'
home=${HOME%/}
base=$home/.local/lib/mnemos
dest=$base/$version
bin=$home/.local/bin
data=${XDG_DATA_HOME:-}
[[ $data == /* ]] || data=$home/.local/share
apps=${data%/}/applications

# Check every component before traversing it. Sticky system ancestors such as
# /tmp are fine, but final destinations must be controlled by the current user.
directory() {
    local path=$1 create=$2 part current='' owner bits
    local -a parts
    [[ $path == /* && $path != / && $path != *//* && $path != *[[:cntrl:]]* &&
       /$path/ != */../* && /$path/ != */./* ]] ||
        fail 'Invalid destination.'
    IFS=/ read -r -a parts <<< "${path#/}"
    for part in "${parts[@]}"; do
        [[ -n $part && $part != . && $part != .. ]] || fail 'Unsafe destination component.'
        current+=/$part
        [[ ! -L $current ]] || fail 'A destination directory is a symlink.'
        if [[ ! -e $current && $create == yes ]]; then
            mkdir -m 700 -- "$current"
        fi
        [[ -d $current ]] || fail 'Expected a directory.'
        read -r owner bits < <(stat -c '%u %a' -- "$current")
        (( owner == EUID || owner == 0 )) || fail 'Unexpected directory owner.'
        (( (8#$bits & 022) == 0 || (owner == 0 && (8#$bits & 01000) != 0) )) ||
            fail 'A destination directory is writable by other users.'
    done
    [[ -O $path ]] || fail 'Destination must belong to your account.'
}
hash_file() {
    local value
    value=$(sha256sum < "$1") || return 1
    printf '%s' "${value%% *}"
}
unused() { [[ ! -e $1 && ! -L $1 ]] || fail "Destination already exists at $1"; }

[[ ! -L ${BASH_SOURCE[0]} ]] || fail 'Run the installer directly.'
cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")"
root=$PWD
[[ -f SHA256SUMS && ! -L SHA256SUMS && -s SHA256SUMS ]] || fail 'Missing SHA256SUMS.'
(( $(stat -c %s SHA256SUMS) <= 8388608 )) || fail 'Oversized SHA256SUMS.'
if IFS= read -r -d '' _ < SHA256SUMS; then fail 'Binary checksum list.'; fi

# Parse the ordinary GNU sha256sum format without opening paths named by an
# untrusted manifest until their syntax and canonical location are checked.
declare -A hashes=()
line_format='^([a-fA-F0-9]{64})[ ][ *](.+)$'
safe_name='^[A-Za-z0-9_@.+ /-]+$'
notices=0
while IFS= read -r line || [[ -n $line ]]; do
    [[ $line =~ $line_format ]] || fail 'Malformed SHA256SUMS.'
    expected=${BASH_REMATCH[1],,}
    file=${BASH_REMATCH[2]#./}
    [[ $file =~ $safe_name && $file != /* && $file != */ && $file != *//* &&
       /$file/ != */../* && /$file/ != */./* && $file != SHA256SUMS ]] ||
        fail 'Unsafe checksum path.'
    [[ -z ${hashes[$file]+present} ]] || fail 'Duplicate checksum path.'
    [[ -f $file && ! -L $file && $(realpath -e -- "$file") == "$root/$file" ]] ||
        fail "Expected a regular package file at $file"
    [[ $(hash_file "$file") == "$expected" ]] || fail "Checksum mismatch for $file"
    hashes[$file]=$expected
    if [[ $file == notices/* ]]; then notices=1; fi
done < SHA256SUMS
(( notices )) || fail 'Missing license notices.'
bins=(mnemos)
required=(install.sh uninstall.sh bin/mnemos)
if [[ $mode == full ]]; then
    bins=("${all_bins[@]}")
    required+=(service.py share/icons/mnemos.png extension/chromium/manifest.json extension/firefox/manifest.json)
    for name in "${bins[@]}"; do required+=("bin/$name"); done
fi
for file in "${required[@]}"; do
    [[ -n ${hashes[$file]+present} ]] || fail "Missing checksum for $file"
done

directory "$home" no
directory "$base" yes
exec {lock_fd}< "$base"
flock -n "$lock_fd" || fail 'Another install or removal is running.'
unused "$dest"
directory "$bin" yes
links=()
targets=()
for name in "${bins[@]}"; do
    links+=("$bin/$name")
    targets+=("$dest/bin/$name")
done
if [[ $desktop == yes ]]; then
    [[ $dest != *=* ]] || fail 'The desktop entry format forbids = in the executable path.'
    [[ $apps != "$dest" && $apps != "$dest/"* ]] || fail 'The menu must live outside the release.'
    for link in "${links[@]}"; do
        [[ $apps != "$link" && $apps != "$link/"* ]] || fail 'The menu overlaps a program link.'
    done
    directory "$apps" yes
    links+=("$apps/$desktop_id")
    targets+=("$dest/share/$desktop_id")
fi
for link in "${links[@]}"; do unused "$link"; done

stage=$(mktemp -d -- "$base/.install.XXXXXXXX")
published=0
cleanup() {
    # The final same-filesystem rename makes all prepared links live together.
    if [[ -d $stage && ! -L $stage ]]; then
        local i
        for ((i=0; i<published; i++)); do
            if [[ -L ${links[i]} && $(readlink -n -- "${links[i]}"; printf .) == "${targets[i]}." ]]; then
                unlink -- "${links[i]}"
            fi
        done
        find "$stage" -xdev -depth -delete
    fi
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
for file in "${!hashes[@]}"; do
    perm=600
    case "$file" in
        uninstall.sh|bin/mnemos) perm=700 ;;
        notices/*) ;;
        bin/mnemos-native|bin/mnemos-mcp|bin/mnemos-local|bin/mnemos-desktop|bin/mnemos-service|bin/mnemos-service-client)
            [[ $mode == full ]] || continue
            perm=700 ;;
        service.py|share/icons/mnemos.png|extension/chromium/*|extension/firefox/*|extension/scripts/register.mjs|extension/identifiers.json|scripts/register.mjs|identifiers.json)
            [[ $mode == full ]] || continue ;;
        *) continue ;;
    esac
    mkdir -p -- "$(dirname -- "$stage/$file")"
    install -m "$perm" -- "$file" "$stage/$file"
    [[ $(hash_file "$stage/$file") == "${hashes[$file]}" ]] || fail 'A staged copy changed.'
    printf '%s  %s\n' "${hashes[$file]}" "$file" >> "$stage/SHA256SUMS"
done

if [[ $desktop == yes ]]; then
    # Desktop Entry Specification. Escape the Exec argument first, then escape
    # backslashes in the string value. No shell expands the command.
    program=$dest/bin/mnemos-desktop
    program=${program//\\/\\\\}
    program=${program//\"/\\\"}
    program=${program//\$/\\\$}
    program=${program//\`/\\\`}
    program=${program//%/%%}
    program=${program//\\/\\\\}
    icon=$dest/share/icons/mnemos.png
    file=share/$desktop_id
    {
        printf '%s\n' '[Desktop Entry]' 'Type=Application' 'Name=Mnemos'
        printf 'Exec="%s"\nIcon=%s\n' "$program" "${icon//\\/\\\\}"
        printf '%s\n' 'Terminal=false' 'Categories=Utility;'
    } > "$stage/$file"
    if command -v desktop-file-validate >/dev/null; then
        desktop-file-validate "$stage/$file" || fail 'Cannot encode the desktop entry safely.'
    fi
    printf '%s  %s\n' "$(hash_file "$stage/$file")" "$file" >> "$stage/SHA256SUMS"
fi
printf 'Mnemos %s %s %s %s\n' "$version" "$mode" "$desktop" "$(hash_file "$stage/SHA256SUMS")" > "$stage/.installed"
for i in "${!links[@]}"; do
    ln -sT -- "${targets[i]}" "${links[i]}"
    published=$((published + 1))
done
mv -nT -- "$stage" "$dest"
[[ ! -d $stage ]] || fail 'Destination appeared during installation.'
trap - EXIT HUP INT TERM
printf 'Installed Mnemos %s in %s\nCommands are in %s\n' "$version" "$dest" "$bin"
printf 'To remove this installation, run %q\n' "$dest/uninstall.sh"
