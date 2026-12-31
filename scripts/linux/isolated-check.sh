#!/usr/bin/env bash
# Verify trusted Linux release files with no host home, personal desktop or
# external network. This is a test fixture, not a sandbox for untrusted code.
set -euo pipefail
if (( $# < 1 || $# > 2 )) || [[ -n ${2:-} && $2 != --native && $2 != --extended ]]; then
    echo 'Usage: scripts/linux/isolated-check.sh EXTRACTED_PACKAGE [--native | --extended]' >&2
    exit 2
fi
package=$(realpath -e -- "$1")
here=$(cd "$(dirname "$0")" && pwd -P)
[[ -f "$package/SHA256SUMS" && -f "$package/install.sh" && $EUID != 0 ]] ||
    { echo 'Use a trusted extracted Linux package as a regular user.' >&2; exit 1; }

# A new /tmp makes ownership and permissions independent of the test host.
# Read-only inputs are the package, test programs, system libraries and fonts.
bwrap --unshare-all --die-with-parent --new-session \
    --proc /proc --dev /dev --tmpfs /tmp --tmpfs /home --tmpfs /var --tmpfs /run \
    --tmpfs /etc --ro-bind /etc/fonts /etc/fonts \
    --ro-bind /usr/bin /usr/bin --ro-bind /usr/lib /usr/lib --ro-bind /usr/share /usr/share \
    --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink lib /usr/lib64 \
    --ro-bind "$package" /package --ro-bind "$here" /tests/linux \
    --ro-bind "$here/../../apps/desktop/tests" /desktop/tests \
    --clearenv --setenv LANG C.UTF-8 --setenv PATH /usr/bin:/bin --setenv HOME /home/fixture \
    --chdir /tmp -- bash -seu -- "${2:-}" <<'PRIVATE'
umask 077
mkdir "$HOME"
printf 'fixture:x:%d:%d:Fixture:%s:/bin/false\n' "$(id -u)" "$(id -g)" "$HOME" >/etc/passwd
printf 'fixture:x:%d:\n' "$(id -g)" >/etc/group
printf 'passwd: files\ngroup: files\nhosts: files\n' >/etc/nsswitch.conf
tr -d '-' </proc/sys/kernel/random/uuid >/etc/machine-id
python3 -I -B /tests/linux/verify.py /package --install
bash /tests/linux/test.sh
if [[ -n $1 ]]; then
    /package/install.sh --desktop-entry
    export MNEMOS_DESKTOP="$HOME/.local/bin/mnemos-desktop" MNEMOS_CLI="$HOME/.local/bin/mnemos"
    args=()
    if [[ $1 == --extended ]]; then args+=(--extended); fi
    bash /desktop/tests/native-wayland.sh "${args[@]}"
    /package/uninstall.sh
fi
PRIVATE
