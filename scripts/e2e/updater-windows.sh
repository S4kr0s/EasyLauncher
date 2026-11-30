#!/usr/bin/env bash
# Updater end-to-end on Windows (Git Bash): installs the $OLD_VERSION setup (built with
# the cargo feature updater-e2e and the endpoint http://127.0.0.1:8765/latest.json)
# into a folder with spaces and non-ASCII characters, serves a signed newer version and
# waits for the installed exe to become $NEW_VERSION. Then a signature over other bytes
# must be refused.
#
#   scripts/e2e/updater-windows.sh <$OLD_VERSION setup dir> <$NEW_VERSION setup dir> <work dir>
set -euo pipefail
old_dir=$1 new_dir=$2 work=$3
here=$(cd "$(dirname "$0")/../.." && pwd)
# The old build is the workspace version, the new one the next patch (as build.yml makes them).
OLD_VERSION=${OLD_VERSION:-$(node -p "require('$here/app/package.json').version")}
NEW_VERSION=${NEW_VERSION:-$(node -p "const v='$OLD_VERSION'.split('.'); v[2] = +v[2] + 1; v.join('.')")}
site="$work/site"
log="$work/e2e.log"
dir_win="$(cygpath -w "$LOCALAPPDATA")\\Ez Läuncher ü"
old_setup=$(find "$old_dir" -name '*-setup.exe' | head -1)

rm -rf "$site" && mkdir -p "$site"
python -m http.server 8765 --bind 127.0.0.1 --directory "$site" > "$work/http.log" 2>&1 &
server=$!
trap 'kill $server 2>/dev/null || true' EXIT

exe() { find "$(cygpath -u "$dir_win")" -maxdepth 1 -iname 'easylauncher.exe' | head -1; }
version() { powershell -NoProfile -Command "(Get-Item -LiteralPath '$(cygpath -w "$(exe)")').VersionInfo.ProductVersion" | tr -d '\r'; }

install_old() {
  powershell -NoProfile -Command "Start-Process -Wait -FilePath '$(cygpath -w "$old_setup")' -ArgumentList '/S','/D=$dir_win'"
  [ -n "$(exe)" ] || { echo "$OLD_VERSION did not install into $dir_win" >&2; exit 1; }
  echo "installed: $(version)"
  [[ "$(version)" == $OLD_VERSION* ]]
}

run_app() {
  rm -f "$log"
  "$(exe)" --e2e-env "EASYLAUNCHER_HOME=$work/home ä" --e2e-env "EASYLAUNCHER_E2E_LOG=$(cygpath -w "$log")" > "$work/app.log" 2>&1 || true
  echo "--- e2e log"; cat "$log" || true
}

# 1. A signed $NEW_VERSION installs (the app hands over to the installer and quits).
install_old
node "$here/scripts/latest-json.mjs" --version $NEW_VERSION --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms windows
run_app
grep -q "^running $OLD_VERSION" "$log"
for _ in $(seq 1 150); do
  [[ "$(version)" == $NEW_VERSION* ]] && break
  sleep 2
done
[[ "$(version)" == $NEW_VERSION* ]] || { echo "still $(version) after 300 s" >&2; exit 1; }
echo "ok: $OLD_VERSION updated to $NEW_VERSION in '$dir_win'"
# The installed app starts as $NEW_VERSION and finds nothing newer.
sleep 5
run_app
grep -q "^running $NEW_VERSION" "$log"
grep -q "^no update" "$log"
echo "ok: the updated app starts as $NEW_VERSION"

# 2. A valid signature over other bytes (the $OLD_VERSION setup's) is refused.
install_old
python - "$site/latest.json" "$old_setup.sig" <<'PY'
import json, sys
p, sig = sys.argv[1], open(sys.argv[2]).read().strip()
m = json.load(open(p))
for k in m["platforms"]: m["platforms"][k]["signature"] = sig
json.dump(m, open(p, "w"))
PY
run_app
# The refusal must come from verification, not from a feed that stopped answering.
grep -Eq "^error .*(signature verification failed|signed for version)" "$log"
sleep 5
[[ "$(version)" == $OLD_VERSION* ]] || { echo "tampered update was installed" >&2; exit 1; }
echo "ok: a wrong signature was refused and $OLD_VERSION stayed"

# 4. Changed bytes under a signature that names the announced version: only the byte check can refuse it.
install_old
node "$here/scripts/latest-json.mjs" --version $NEW_VERSION --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms windows
for f in "$site"/*.app.tar.gz "$site"/*-setup.exe; do [ -f "$f" ] && printf x >> "$f"; done
run_app
grep -q "^error install: .*signature verification failed" "$log"
if grep -q "^installed" "$log"; then echo "a refused update still logged an install" >&2; exit 1; fi
sleep 5
[[ "$(version)" == $OLD_VERSION* ]] || { echo "changed bytes were installed" >&2; exit 1; }
echo "ok: changed bytes under a valid signature for $NEW_VERSION were refused"
