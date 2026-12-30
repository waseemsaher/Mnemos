#!/usr/bin/env bash
# Linux acceptance test. Trace only networking syscalls, using fictional input.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cli=${1:-target/debug/mnemos}
trace() {
  printf '%s\n' 'synthetic offline test only' |
    strace -qq -f -e trace=network -o "$tmp/log" "$cli" --passphrase-stdin --vault "$tmp/vault" "$@" >/dev/null
  if grep -Eq 'AF_INET|AF_PACKET|AF_VSOCK' "$tmp/log"; then
    echo 'Unexpected network syscall' >&2
    exit 1
  fi
}
trace init
trace project Trail
trace import --project 1 examples/madar.json
trace search SQLite
trace context --project 1
trace backup "$tmp/snapshot"
trace verify
echo 'No Internet socket activity observed during CLI workflow'
