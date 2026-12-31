#!/usr/bin/env bash
# Optional native integration check. Only virtual input on a private Wayland socket.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
desktop="${MNEMOS_DESKTOP:-$here/src-tauri/target/release/mnemos-desktop}"
cli="${MNEMOS_CLI:-$here/../../target/debug/mnemos}"
for binary in "$desktop" "$cli"; do
  [[ "$binary" = /* ]] || { echo "Pass absolute paths for MNEMOS_DESKTOP and MNEMOS_CLI" >&2; exit 1; }
  [[ -x "$binary" ]] || { echo "Build $binary before this check" >&2; exit 1; }
done
programs=(dbus-run-session sway wtype)
if [[ ${1:-} == --extended && $# == 1 ]]; then
  programs+=(swaymsg jq wl-copy wl-paste grim tesseract timeout sha256sum)
elif (( $# != 0 )); then
  echo 'Usage: native-wayland.sh [--extended]' >&2
  exit 2
fi
for command in "${programs[@]}"; do
  command -v "$command" >/dev/null || { echo "Missing $command" >&2; exit 1; }
done

work=$(mktemp -d /tmp/mnemos-wayland.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
cat > "$work/bus.conf" <<'BUS'
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
    <allow own="*"/>
  </policy>
</busconfig>
BUS
cat > "$work/sway.conf" <<'SWAY'
default_border none
default_floating_border none
xwayland disable
output HEADLESS-1 mode 1270x842
SWAY
# No inherited display, D-Bus, user settings, browser profile or compositor.
env -i PATH=/usr/bin:/bin USER="$(id -un)" HOME="$work" LANG=C.UTF-8 \
  XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" \
  XDG_CACHE_HOME="$work/cache" XDG_RUNTIME_DIR="$work/run" \
  GIO_USE_VFS=local GSETTINGS_BACKEND=memory GTK_USE_PORTAL=0 NO_AT_BRIDGE=1 \
  WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDERER=pixman \
  GDK_BACKEND=wayland LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  dbus-run-session --config-file="$work/bus.conf" -- bash -seu -- "$desktop" "$cli" "${1:-}" <<'ISOLATED'
set -o pipefail
cd "$HOME" || exit
mkdir -m 700 "$XDG_RUNTIME_DIR"
sway -c "$HOME/sway.conf" 2>sway.log &
wm=$!
cleanup() {
  [[ -z "${clipboard:-}" ]] || kill "$clipboard" 2>/dev/null || true
  [[ -z "${keyboard:-}" ]] || kill "$keyboard" 2>/dev/null || true
  [[ -z "${app:-}" ]] || kill "$app" 2>/dev/null || true
  kill "$wm" 2>/dev/null || true
  wait || true
}
trap cleanup EXIT
for _ in {1..100}; do
  WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -type s -name 'wayland-*' -printf '%f' -quit)
  if [[ -n "$WAYLAND_DISPLAY" ]]; then break; fi
  sleep .1
done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]] || { cat sway.log >&2; exit 1; }
export WAYLAND_DISPLAY
"$1" &
app=$!
wtype -k Shift_L -s 180000 &
keyboard=$!
sleep 5
kill -0 "$app"

phrase="synthetic integration $RANDOM"
cli=$2
mnemos() { printf '%s\n' "$phrase" | "$cli" --passphrase-stdin "$@"; }
body="SQLite works offline. مدار التقنية"
wtype -s 150 -d 20 "$phrase" -k Tab -s 180 "$phrase" -s 180 -k Return
sleep 3
wtype -s 150 -M ctrl -k n -m ctrl -s 400 Atlas -s 150 -k Return
sleep 2
wtype -s 150 -M ctrl -k i -m ctrl -s 450 -d 40 -k Tab 'Architecture notes' -k Tab Lab \
  -k Tab "$body" -k Tab -k Tab -k Tab -s 150 -k Return
sleep 2
wtype -s 150 '/' -s 250 'مدار' -s 800
kill -0 "$app"
# Check the XDG vault independently, including the exact mixed-script text.
mnemos verify >/dev/null
result=$(mnemos search مدار)
grep -Fq 'Architecture notes' <<< "$result"
grep -Fq "$body" <<< "$result"
echo "Native desktop created a vault and imported searchable Arabic and English content."
if [[ $3 != --extended ]]; then
  wtype -s 150 -M ctrl -k l -m ctrl
  exit 0
fi

# Additional optional checks on a real WebKitGTK and the GTK 3 file chooser.
# Only this compositor has a clipboard. OCR never leaves the private test session.
export OMP_THREAD_LIMIT=1
SWAYSOCK=$(find "$XDG_RUNTIME_DIR" -type s -name 'sway-ipc*' -print -quit)
[[ -S "$SWAYSOCK" ]]
export SWAYSOCK

wait_screen() {
  local seen
  for _ in {1..15}; do
    kill -0 "$app"
    seen=$(grim - | tesseract stdin stdout -l eng --psm 11 2>/dev/null)
    if grep -Fiq -- "$1" <<< "$seen"; then return; fi
    sleep .16
  done
  echo "Missing screen text '$1'." >&2
  return 1
}
focused() {
  swaymsg -r -t get_tree | jq -er '..|objects|select(.focused? == true)|.name'
}
wait_window() {
  for _ in {1..65}; do
    if [[ $(focused) == "$1" ]]; then
      # A newly mapped GTK dialog can still be setting its initial focus.
      sleep .4
      return
    fi
    sleep .12
  done
  echo "Expected a window called '$1'." >&2
  return 1
}
palette() {
  # The first result searches the vault. The second runs the command.
  wtype -s 150 -M ctrl -k k -m ctrl -s 400 -d 18 "$1" -s 180 -k Down -s 120 -k Return -s 450
}
preview() {
  palette 'Build context'
  # Submit from the optional focus input. The preview title receives focus.
  wtype -s 150 -k Tab -k Tab -s 110 -k Return -s 350
}
check_clipboard() {
  local check
  for _ in {1..15}; do
    check=$(timeout 2 wl-paste -n 2>/dev/null || true)
    if [[ $check == "$1" ]]; then return; fi
    sleep .1
  done
  echo 'Unexpected private clipboard contents.' >&2
  return 1
}

wait_screen 'Architecture notes'
expected=$(mnemos context --project 1 | jq -er '.text')
[[ $expected == *"$body"* ]]
preview
wait_screen 'Allow manual sharing'
# Allow manual sharing, skip both optional account fields and copy the draft.
wtype -s 150 -k Tab -k Tab -s 100 -k Return -s 450 -k Tab -k Tab -k Tab -s 130 -k Return
check_clipboard "$expected"
echo 'Reviewed context reached the isolated Wayland clipboard.'
palette Overview
preview
wait_screen 'Destination'
wtype -s 140 -k Tab -k Tab -k Tab -k Tab
# Revoke sharing in another process while Copy still has keyboard focus.
mnemos privacy --mode local_only | jq -e '.mode == "local_only"' >/dev/null
wl-copy --foreground 'sentinel' &
clipboard=$!
check_clipboard sentinel
wtype -s 150 -k Return
wait_screen 'could not be revalidated'
[[ $(timeout 2 wl-paste -n) == sentinel ]]
echo 'Live revocation rejected a stale copy without touching the clipboard.'

# GTK file buttons can require a separate activation after the virtual keyboard
# changes layout. Only activate while the intended dialog still owns focus.
confirm_picker() {
  if [[ $(focused) == "$1" ]]; then
    wtype -s 180 -P space -s 120 -p space -s 250 -P Return -s 100 -p Return -s 600
  fi
}
save_as() {
  wait_window "$1"
  wtype -s 150 -M ctrl -k l -m ctrl -s 250 -M ctrl -k a -m ctrl -s 200 -d 15 "$2" \
    -s 300 -k Tab -s 100 -k Tab -s 180 -k Return -s 500
  confirm_picker "$1"
  wait_window Mnemos
}
palette Backups
wtype -s 120 -k Tab -s 150 -k Return
save_as 'Save new encrypted backup' backup.vault
wait_screen 'Encrypted backup saved'
[[ -s backup.vault && ! -e recovered.vault ]]
snapshot=$(sha256sum backup.vault)
echo 'Saved an encrypted snapshot through the native GTK dialog.'

# Lock and choose Restore. Recent files in this fresh HOME contain just our
# backup. Select it explicitly and choose a second filename for the vault.
wtype -s 160 -M ctrl -k l -m ctrl
wait_screen 'Unlock your vault'
wtype -s 140 -k Tab -k Tab -k Tab -k Tab -s 140 -k Return
wait_window 'Choose encrypted backup'
wait_screen 'backup.vault'
wtype -s 160 -k Home -s 140 -k Down -s 200
confirm_picker 'Choose encrypted backup'
save_as 'Restore to a new vault' recovered.vault
wait_screen 'Restore a backup'
wtype -s 150 -d 20 "$phrase" -s 180 -k Return
wait_screen 'Recent conversations'
wtype -s 140 -M ctrl -k l -m ctrl
wait_screen 'Unlock your vault'
[[ $snapshot == "$(sha256sum backup.vault)" ]]
[[ -s recovered.vault && ! recovered.vault -ef backup.vault ]]
mnemos --vault "$HOME/recovered.vault" verify | jq -e '.ok == true' >/dev/null
mnemos --vault "$HOME/recovered.vault" privacy | jq -e '.mode == "local_only"' >/dev/null
[[ $(mnemos --vault "$HOME/recovered.vault" search مدار) == "$result" ]]
echo 'Fresh restore retained the original bilingual text and privacy profile. Backup digest unchanged.'
ISOLATED
