#!/usr/bin/env bash
# Every architecture slice of a macOS binary names a deployment target, and none is newer than <max>.
#   scripts/check-minos.sh <binary> <max, e.g. 11.0>
set -euo pipefail
bin=$1 max=$2
archs=$(lipo -archs "$bin")
[ -n "$archs" ] || { echo "$bin: no architecture slices" >&2; exit 1; }
for a in $archs; do
  # LC_BUILD_VERSION names it "minos"; the older LC_VERSION_MIN_MACOSX names it "version".
  v=$(vtool -arch "$a" -show-build "$bin" | awk '$1 == "cmd" { c = $2 }
    (c == "LC_BUILD_VERSION" && $1 == "minos") || (c == "LC_VERSION_MIN_MACOSX" && $1 == "version") { print $2; exit }')
  [ -n "$v" ] || { echo "$bin ($a): no deployment target" >&2; exit 1; }
  [ "$(printf '%s\n%s\n' "$v" "$max" | sort -V | tail -1)" = "$max" ] || { echo "$bin ($a): needs macOS $v, newer than $max" >&2; exit 1; }
  echo "ok: $a needs macOS $v (at most $max)"
done
