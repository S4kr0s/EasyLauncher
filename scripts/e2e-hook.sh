#!/usr/bin/env bash
# Whether the test-only updater-e2e hook (installs updates at start without a click) is in the
# built app binaries under target/. Release builds must not have it; the e2e build must.
#   scripts/e2e-hook.sh absent|present
set -euo pipefail
want=$1
bins=$(find target \( -path '*/bundle/macos/EasyLauncher.app/Contents/MacOS/easylauncher' -o -path '*/release/easylauncher.exe' \) -type f)
[ -n "$bins" ] || { echo "no app binary under target/" >&2; exit 1; }
while IFS= read -r b; do
  if grep -a -q -- '--e2e-env' "$b"; then has=present; else has=absent; fi
  [ "$has" = "$want" ] || { echo "$b: updater-e2e hook is $has, expected $want" >&2; exit 1; }
  echo "ok: updater-e2e hook $has in $b"
done <<< "$bins"
