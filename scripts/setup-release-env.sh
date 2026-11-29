#!/usr/bin/env bash
# Creates the protected `release` environment that holds the signing secrets,
# and lets only v* tags deploy to it. Run once, by the repository owner.
#   scripts/setup-release-env.sh           create or update it
#   scripts/setup-release-env.sh --check   read it back; exits 1 unless only v* tags may use it
set -euo pipefail
repo=$(gh repo view --json nameWithOwner -q .nameWithOwner)
env=release

check() {
  local policy names
  policy=$(gh api "repos/$repo/environments/$env" -q '.deployment_branch_policy | "\(.protected_branches) \(.custom_branch_policies)"' 2>/dev/null) \
    || { echo "no '$env' environment in $repo" >&2; return 1; }
  [ "$policy" = "false true" ] || { echo "'$env' allows more than selected refs (policy: $policy)" >&2; return 1; }
  names=$(gh api "repos/$repo/environments/$env/deployment-branch-policies" -q '.branch_policies[] | "\(.type):\(.name)"' | sort)
  [ "$names" = "tag:v*" ] || { echo "'$env' must allow exactly the tag pattern v*, found: ${names:-nothing}" >&2; return 1; }
  echo "ok: only v* tags can use the '$env' environment of $repo"
}

if [ "${1:-}" = "--check" ]; then check; exit; fi

echo "Repo: $repo"
gh api -X PUT "repos/$repo/environments/$env" --input - > /dev/null <<'JSON'
{"deployment_branch_policy": {"protected_branches": false, "custom_branch_policies": true}}
JSON
existing=$(gh api "repos/$repo/environments/$env/deployment-branch-policies" -q '.branch_policies[] | "\(.id) \(.type):\(.name)"')
while read -r id what; do
  [ -n "$id" ] && [ "$what" != "tag:v*" ] && gh api -X DELETE "repos/$repo/environments/$env/deployment-branch-policies/$id"
done <<< "$existing"
grep -q ' tag:v\*$' <<< "$existing" || gh api -X POST "repos/$repo/environments/$env/deployment-branch-policies" -f name='v*' -f type=tag > /dev/null
check
echo
echo "Next: scripts/set-apple-secrets.sh and scripts/set-updater-key.sh (docs/SIGNING.md)."
