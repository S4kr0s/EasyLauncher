#!/usr/bin/env bash
# Updater end-to-end on Windows (Git Bash): installs the 1.0.0 setup (built with
# the cargo feature updater-e2e and the endpoint http://127.0.0.1:8765/latest.json)
# into a folder with spaces and non-ASCII characters, serves a signed 1.0.1 and
# waits for the installed exe to become 1.0.1. Then a signature over other bytes
# must be refused.
#
#   scripts/e2e/updater-windows.sh <1.0.0 setup dir> <1.0.1 setup dir> <work dir>
set -euo pipefail
old_dir=$1 new_dir=$2 work=$3
here=$(cd "$(dirname "$0")/../.." && pwd)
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
  [ -n "$(exe)" ] || { echo "1.0.0 did not install into $dir_win" >&2; exit 1; }
  echo "installed: $(version)"
  [[ "$(version)" == 1.0.0* ]]
}

run_app() {
  rm -f "$log"
  EASYLAUNCHER_HOME="$work/home ä" EASYLAUNCHER_E2E_LOG="$(cygpath -w "$log")" "$(exe)" > "$work/app.log" 2>&1 || true
  echo "--- e2e log"; cat "$log" || true
}

# 1. A signed 1.0.1 installs (the app hands over to the installer and quits).
install_old
node "$here/scripts/latest-json.mjs" --version 1.0.1 --artifacts "$new_dir" --out "$site" --base-url http://127.0.0.1:8765 --platforms windows
run_app
grep -q "^running 1.0.0" "$log"
for _ in $(seq 1 150); do
  [[ "$(version)" == 1.0.1* ]] && break
  sleep 2
done
[[ "$(version)" == 1.0.1* ]] || { echo "still $(version) after 300 s" >&2; exit 1; }
echo "ok: 1.0.0 updated to 1.0.1 in '$dir_win'"

# 2. A valid signature over other bytes (the 1.0.0 setup's) is refused.
install_old
python - "$site/latest.json" "$old_setup.sig" <<'PY'
import json, sys
p, sig = sys.argv[1], open(sys.argv[2]).read().strip()
m = json.load(open(p))
for k in m["platforms"]: m["platforms"][k]["signature"] = sig
json.dump(m, open(p, "w"))
PY
run_app
grep -q "^error " "$log"
sleep 5
[[ "$(version)" == 1.0.0* ]] || { echo "tampered update was installed" >&2; exit 1; }
echo "ok: a wrong signature was refused and 1.0.0 stayed"
