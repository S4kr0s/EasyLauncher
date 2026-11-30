#!/usr/bin/env bash
# Updater end-to-end on macOS: installs a old build (made with the cargo
# feature updater-e2e and the endpoint http://127.0.0.1:8765/latest.json) into a
# folder with spaces and non-ASCII characters, serves a signed newer version and checks
# that the app replaces itself. Then the same with a signature for other bytes,
# which must be refused.
#
#   scripts/e2e/updater-mac.sh <old .app> <dir with the $OLD_VERSION .app.tar.gz(.sig)> <dir with the $NEW_VERSION .app.tar.gz(.sig)> <work dir>
set -euo pipefail
old_app=$1 old_dir=$2 new_dir=$3 work=$4
here=$(cd "$(dirname "$0")/../.." && pwd)
# The old build is the workspace version, the new one the next patch (as build.yml makes them).
OLD_VERSION=${OLD_VERSION:-$(node -p "require('$here/app/package.json').version")}
NEW_VERSION=${NEW_VERSION:-$(node -p "const v='$OLD_VERSION'.split('.'); v[2] = +v[2] + 1; v.join('.')")}
apps="$work/Ez Läuncher ü"
app="$apps/EasyLauncher.app"
site="$work/site"
log="$work/e2e.log"

rm -rf "$apps" "$site" && mkdir -p "$apps" "$site"
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$site" > "$work/http.log" 2>&1 &
server=$!
trap 'kill $server 2>/dev/null || true' EXIT

version() { /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist"; }

# The app takes its home and log as arguments: an update restarts it through LaunchServices,
# which passes the arguments on but not the environment.
run_app() {
  rm -f "$log"
  "$app/Contents/MacOS/easylauncher" --e2e-env "EASYLAUNCHER_HOME=$work/home ä" --e2e-env "EASYLAUNCHER_E2E_LOG=$log" > "$work/app.log" 2>&1 &
  local pid=$! waited=0
  # Done when the last process writes its outcome: "no update" or an error, or the restart's next run did.
  until [ -f "$log" ] && { grep -q "^error " "$log" || grep -qx "no update" "$log"; }; do
    sleep 2; waited=$((waited + 2))
    if [ $waited -ge 300 ]; then echo "app did not finish in 300 s" >&2; cat "$log" 2>/dev/null; pkill -f "$app/Contents/MacOS/" || true; return 1; fi
  done
  sleep 2
  kill $pid 2>/dev/null || true
  pkill -f "$app/Contents/MacOS/" || true
  echo "--- e2e log"; cat "$log"
}

fresh_old() { rm -rf "$app"; cp -R "$old_app" "$app"; [ "$(version)" = $OLD_VERSION ]; }

# 1. A signed $NEW_VERSION installs.
fresh_old
node "$here/scripts/latest-json.mjs" --version $NEW_VERSION --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms mac
run_app
grep -qx "running $OLD_VERSION" "$log"
grep -qx "installed $NEW_VERSION" "$log"
[ "$(version)" = $NEW_VERSION ] || { echo "app is still $(version)" >&2; exit 1; }
# The restart (the same request_restart the Settings button's relaunch makes) started $NEW_VERSION.
grep -qx "restarting" "$log"
grep -qx "running $NEW_VERSION" "$log" || { echo "the app did not restart into $NEW_VERSION" >&2; exit 1; }
codesign --verify --deep --strict "$app" 2>/dev/null || echo "note: app is not code-signed (expected without Apple secrets)"
echo "ok: $OLD_VERSION updated itself to $NEW_VERSION in '$apps'"
echo "ok: the app restarted itself as $NEW_VERSION and found nothing newer"

# 2. A valid signature over other bytes (the $OLD_VERSION bundle's) is refused.
fresh_old
python3 - "$site/latest.json" "$old_dir/EasyLauncher.app.tar.gz.sig" <<'PY'
import json, sys
p, sig = sys.argv[1], open(sys.argv[2]).read().strip()
m = json.load(open(p))
for k in m["platforms"]: m["platforms"][k]["signature"] = sig
json.dump(m, open(p, "w"))
PY
run_app
# The refusal must come from verification, not from a feed that stopped answering.
grep -Eq "^error .*(signature verification failed|signed for version)" "$log"
if grep -q "^installed" "$log"; then echo "a refused update still logged an install" >&2; exit 1; fi
[ "$(version)" = $OLD_VERSION ] || { echo "tampered update was installed" >&2; exit 1; }
echo "ok: a wrong signature was refused and $OLD_VERSION stayed"

# 3. A feed announcing another version than the signature names is refused (requireSignedVersion).
fresh_old
node "$here/scripts/latest-json.mjs" --version $NEW_VERSION --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms mac
python3 - "$site/latest.json" <<'PY'
import json, sys
m = json.load(open(sys.argv[1])); m["version"] = "99.0.0"; json.dump(m, open(sys.argv[1], "w"))
PY
run_app
grep -q "^error .*signed for version $NEW_VERSION but the update endpoint announced version 99.0.0" "$log"
if grep -q "^installed" "$log"; then echo "a refused update still logged an install" >&2; exit 1; fi
[ "$(version)" = $OLD_VERSION ] || { echo "an update with a mismatched version was installed" >&2; exit 1; }
echo "ok: a version the signature does not name was refused"

# 4. Changed bytes under a signature that names the announced version: only the byte check can refuse it.
fresh_old
node "$here/scripts/latest-json.mjs" --version $NEW_VERSION --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms mac
for f in "$site"/*.app.tar.gz "$site"/*-setup.exe; do [ -f "$f" ] && printf x >> "$f"; done
run_app
grep -q "^error install: .*signature verification failed" "$log"
if grep -q "^installed" "$log"; then echo "a refused update still logged an install" >&2; exit 1; fi
[ "$(version)" = $OLD_VERSION ] || { echo "changed bytes were installed" >&2; exit 1; }
echo "ok: changed bytes under a valid signature for $NEW_VERSION were refused"
