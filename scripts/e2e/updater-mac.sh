#!/usr/bin/env bash
# Updater end-to-end on macOS: installs a 1.0.0 build (made with the cargo
# feature updater-e2e and the endpoint http://127.0.0.1:8765/latest.json) into a
# folder with spaces and non-ASCII characters, serves a signed 1.0.1 and checks
# that the app replaces itself. Then the same with a signature for other bytes,
# which must be refused.
#
#   scripts/e2e/updater-mac.sh <old .app> <dir with the 1.0.0 .app.tar.gz(.sig)> <dir with the 1.0.1 .app.tar.gz(.sig)> <work dir>
set -euo pipefail
old_app=$1 old_dir=$2 new_dir=$3 work=$4
here=$(cd "$(dirname "$0")/../.." && pwd)
apps="$work/Ez Läuncher ü"
app="$apps/EasyLauncher.app"
site="$work/site"
log="$work/e2e.log"

rm -rf "$apps" "$site" && mkdir -p "$apps" "$site"
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$site" > "$work/http.log" 2>&1 &
server=$!
trap 'kill $server 2>/dev/null || true' EXIT

version() { /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist"; }

run_app() {
  rm -f "$log"
  EASYLAUNCHER_HOME="$work/home ä" EASYLAUNCHER_E2E_LOG="$log" "$app/Contents/MacOS/easylauncher" > "$work/app.log" 2>&1 &
  local pid=$! waited=0
  while kill -0 $pid 2>/dev/null; do
    sleep 2; waited=$((waited + 2))
    if [ $waited -ge 300 ]; then kill $pid; echo "app did not finish in 300 s" >&2; return 1; fi
  done
  echo "--- e2e log"; cat "$log"
}

fresh_old() { rm -rf "$app"; cp -R "$old_app" "$app"; [ "$(version)" = 1.0.0 ]; }

# 1. A signed 1.0.1 installs.
fresh_old
node "$here/scripts/latest-json.mjs" --version 1.0.1 --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms mac
run_app
grep -qx "running 1.0.0" "$log"
grep -qx "installed 1.0.1" "$log"
[ "$(version)" = 1.0.1 ] || { echo "app is still $(version)" >&2; exit 1; }
codesign --verify --deep --strict "$app" 2>/dev/null || echo "note: app is not code-signed (expected without Apple secrets)"
echo "ok: 1.0.0 updated itself to 1.0.1 in '$apps'"

# 2. A valid signature over other bytes (the 1.0.0 bundle's) is refused.
fresh_old
python3 - "$site/latest.json" "$old_dir/EasyLauncher.app.tar.gz.sig" <<'PY'
import json, sys
p, sig = sys.argv[1], open(sys.argv[2]).read().strip()
m = json.load(open(p))
for k in m["platforms"]: m["platforms"][k]["signature"] = sig
json.dump(m, open(p, "w"))
PY
run_app
grep -q "^error " "$log"
! grep -q "^installed" "$log"
[ "$(version)" = 1.0.0 ] || { echo "tampered update was installed" >&2; exit 1; }
echo "ok: a wrong signature was refused and 1.0.0 stayed"
