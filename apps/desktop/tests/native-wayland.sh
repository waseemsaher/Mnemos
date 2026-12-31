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
for command in dbus-run-session sway wtype; do
  command -v "$command" >/dev/null || { echo "Missing $command" >&2; exit 1; }
done

work=$(mktemp -d)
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
  dbus-run-session --config-file="$work/bus.conf" -- bash -seu -- "$desktop" "$cli" <<'ISOLATED'
set -o pipefail
cd "$HOME"
mkdir -m 700 "$XDG_RUNTIME_DIR"
sway -c "$HOME/sway.conf" 2>sway.log &
wm=$!
cleanup() {
  [[ -z "${keyboard:-}" ]] || kill "$keyboard" 2>/dev/null || true
  [[ -z "${app:-}" ]] || kill "$app" 2>/dev/null || true
  kill "$wm" 2>/dev/null || true
  wait || true
}
trap cleanup EXIT
for i in {1..100}; do
  WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -type s -name 'wayland-*' -printf '%f' -quit)
  if [[ -n "$WAYLAND_DISPLAY" ]]; then break; fi
  sleep .1
done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]] || { cat sway.log >&2; exit 1; }
export WAYLAND_DISPLAY
"$1" &
app=$!
wtype -k Shift_L -s 45000 &
keyboard=$!
sleep 5
kill -0 "$app"

phrase="synthetic integration $RANDOM"
wtype -s 150 -d 20 "$phrase" -k Tab -s 180 "$phrase" -s 180 -k Return
sleep 3
wtype -s 150 -M ctrl -k n -m ctrl -s 400 Atlas -s 150 -k Return
sleep 2
wtype -s 150 -M ctrl -k i -m ctrl -s 450 -d 40 -k Tab 'Architecture notes' -k Tab Lab \
  -k Tab 'SQLite works offline.' -k Tab -k Tab -k Tab -s 150 -k Return
sleep 2
wtype -s 150 '/' -s 250 'SQLite' -s 800 -M ctrl -k l -m ctrl
sleep .5
kill -0 "$app"
# Verify the UI really committed encrypted data to the selected XDG workspace.
printf '%s\n' "$phrase" | "$2" --passphrase-stdin verify >/dev/null
result=$(printf '%s\n' "$phrase" | "$2" --passphrase-stdin search SQLite)
grep -Fq 'Architecture notes' <<< "$result"
grep -Fq 'SQLite works offline' <<< "$result"
echo "Native desktop created a vault and imported searchable content."
ISOLATED
