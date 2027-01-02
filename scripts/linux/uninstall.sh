#!/bin/bash
# Remove only the intact payload and exact links from this release.
set -euo pipefail
umask 077
export PATH=/usr/bin:/bin LC_ALL=C
unset CDPATH
readonly version=0.3.0-alpha.1
readonly desktop_id=io.github.waseemsaher.mnemos.desktop

fail() { printf 'Mnemos removal stopped. %s\n' "$*" >&2; exit 1; }
if (( $# )); then
    printf '%s\n' 'Usage: ./uninstall.sh' 'Removes this release only. Vaults and user settings remain.'
    [[ $# == 1 && ( $1 == --help || $1 == -h ) ]] || exit 2
    exit 0
fi
(( EUID != 0 && EUID == UID )) || fail 'Use your normal user account.'
[[ -n ${HOME:-} && $HOME == /* && $HOME != / ]] || fail 'An absolute user home is required.'
home=${HOME%/}
base=$home/.local/lib/mnemos
dest=$base/$version
bin=$home/.local/bin
data=${XDG_DATA_HOME:-}
[[ $data == /* ]] || data=$home/.local/share
apps=${data%/}/applications

# Do not follow a replaced directory or act in a tree writable by others.
directory() {
    local path=$1 current='' owner bits part
    local -a parts
    [[ $path == /* && $path != / && $path != *//* && $path != *[[:cntrl:]]* &&
       /$path/ != */../* && /$path/ != */./* ]] ||
        fail 'Invalid installation path.'
    IFS=/ read -r -a parts <<< "${path#/}"
    for part in "${parts[@]}"; do
        current+=/$part
        [[ -n $part && $part != . && $part != .. && -d $current && ! -L $current ]] ||
            fail 'Missing or replaced directory.'
        read -r owner bits < <(stat -c '%u %a' -- "$current")
        (( owner == EUID || owner == 0 )) || fail 'Unexpected directory owner.'
        (( (8#$bits & 022) == 0 || (owner == 0 && (8#$bits & 01000) != 0) )) ||
            fail 'A directory is writable by other users.'
    done
    [[ -O $path ]] || fail 'Directory must belong to your account.'
}
regular() {
    [[ -f $1 && ! -L $1 && $(stat -c '%u:%a:%h' -- "$1") == "$EUID:$2:1" ]] ||
        fail 'A file is missing or its type, owner, mode or link count changed.'
}
hash_file() {
    local value
    value=$(sha256sum < "$1") || return 1
    printf '%s' "${value%% *}"
}
directory "$home"
directory "$base"
exec {lock_fd}< "$base"
flock -n "$lock_fd" || fail 'Another install or removal is running.'
directory "$dest"
directory "$bin"
cd -P -- "$dest"
regular .installed 600
regular SHA256SUMS 600
(( $(stat -c %s .installed) < 256 && $(stat -c %s SHA256SUMS) <= 8388608 )) ||
    fail 'Unexpected receipt size.'
read -r product release mode desktop digest < .installed
[[ $product == Mnemos && $release == "$version" &&
    ( $mode == full || $mode == cli ) && ( $desktop == yes || $desktop == no ) &&
    $digest == "$(hash_file SHA256SUMS)" ]] || fail 'Invalid or changed installation receipt.'
cmp -s .installed <(printf 'Mnemos %s %s %s %s\n' "$version" "$mode" "$desktop" "$digest") ||
    fail 'Unexpected receipt contents.'
if IFS= read -r -d '' _ < SHA256SUMS; then fail 'Binary checksum list.'; fi

# Only allow the release's known paths. The receipt is data, never shell input.
declare -A expected=([.installed]=600 [SHA256SUMS]=600)
declare -A hashes=()
pattern='^([a-f0-9]{64})[ ][ ]([A-Za-z0-9_@.+ /-]+)$'
while IFS= read -r line || [[ -n $line ]]; do
    [[ $line =~ $pattern ]] || fail 'Malformed checksum entry.'
    file=${BASH_REMATCH[2]}
    hash=${BASH_REMATCH[1]}
    [[ $file != /* && $file != */ && $file != *//* &&
       /$file/ != */../* && /$file/ != */./* && -z ${expected[$file]+present} ]] ||
        fail 'Unexpected receipt path.'
    perm=600
    case "$file" in
        uninstall.sh|bin/mnemos) perm=700 ;;
        notices/*) ;;
        "share/$desktop_id") [[ $desktop == yes && $mode == full ]] || fail 'Unexpected menu entry.' ;;
        bin/mnemos-native|bin/mnemos-mcp|bin/mnemos-local|bin/mnemos-desktop|bin/mnemos-service|bin/mnemos-service-client)
            [[ $mode == full ]] || fail 'Unexpected program.'
            perm=700 ;;
        service.py|share/icons/mnemos.png|extension/chromium/*|extension/firefox/*|extension/scripts/register.mjs|extension/identifiers.json|scripts/register.mjs|identifiers.json)
            [[ $mode == full ]] || fail 'Unexpected resource.' ;;
        *) fail 'Unknown receipt entry.' ;;
    esac
    expected[$file]=$perm
    hashes[$file]=$hash
    parent=$file
    while [[ $parent == */* ]]; do
        parent=${parent%/*}
        [[ ${expected[$parent]-dir} == dir ]] || fail 'Conflicting paths.'
        expected[$parent]=dir
    done
done < SHA256SUMS
bins=(mnemos)
if [[ $mode == full ]]; then bins+=(mnemos-native mnemos-mcp mnemos-local mnemos-desktop mnemos-service mnemos-service-client); fi
[[ -n ${hashes[uninstall.sh]+present} && -n ${expected[notices]+present} ]] || fail 'Incomplete receipt.'
links=()
targets=()
for name in "${bins[@]}"; do
    [[ -n ${hashes[bin/$name]+present} ]] || fail 'Missing program receipt.'
    links+=("$bin/$name")
    targets+=("$dest/bin/$name")
done
if [[ $desktop == yes ]]; then
    directory "$apps"
    [[ -n ${hashes[share/$desktop_id]+present} ]] || fail 'Missing desktop receipt.'
    links+=("$apps/$desktop_id")
    targets+=("$dest/share/$desktop_id")
fi

# Enumerate without following links. Stop on any new file, including hidden
# files, and finish checking every managed file before removing anything.
tree=()
complete=no
safe_name='^[A-Za-z0-9_@.+ /-]+$'
while IFS= read -r -d '' item; do
    if [[ -z $item ]]; then complete=yes; break; fi
    [[ $item =~ $safe_name && -n ${expected[$item]+present} ]] ||
        fail 'Unrecognized files in the installation. Move them aside before removal.'
    if [[ ${expected[$item]} == dir ]]; then
        [[ -d $item && ! -L $item && -O $item && $(stat -c '%a' -- "$item") == 700 ]] ||
            fail 'A managed directory changed.'
    else
        regular "$item" "${expected[$item]}"
        if [[ -n ${hashes[$item]+present} ]]; then
            [[ $(hash_file "$item") == "${hashes[$item]}" ]] || fail "Modified file at $item"
        fi
    fi
    tree+=("$item")
done < <(find . -xdev -depth -mindepth 1 -printf '%P\0' && printf '\0')
[[ $complete == yes && ${#tree[@]} -eq ${#expected[@]} ]] || fail 'Incomplete installation.'
for i in "${!links[@]}"; do
    [[ -L ${links[i]} && $(readlink -n -- "${links[i]}"; printf .) == "${targets[i]}." ]] ||
        fail "Missing or changed link at ${links[i]}"
done

for link in "${links[@]}"; do unlink -- "$link"; done
for item in "${tree[@]}"; do
    if [[ ${expected[$item]} == dir ]]; then rmdir -- "$item"; else unlink -- "$item"; fi
done
cd -P -- "$base"
rmdir -- "$dest"
printf 'Removed Mnemos %s. Vaults, backups, browser registrations and credentials were left alone.\n' "$version"
