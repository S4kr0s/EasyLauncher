#!/usr/bin/env bash
# Creates the protected `release` environment that holds the signing secrets,
# and lets only v* tags deploy to it. Run once, by the repository owner.
#   scripts/setup-release-env.sh           create or update it
#   scripts/setup-release-env.sh --check   read it back; exits 1 unless only v* tags may use it
#                                          and no signing secret is left at repository level
#   scripts/setup-release-env.sh --check-env
#                                          only the environment part (set-apple-secrets.sh, which runs
#                                          before the old repository-level secrets are dropped)
#   scripts/setup-release-env.sh --drop-repo-secrets
#                                          delete repository-level APPLE_*, TAURI_SIGNING_* and AZURE_*
#                                          secrets (any workflow on any branch could read those); asks first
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

# Signing secrets belong only in the environment: repository-level ones reach every workflow on every branch.
# Fails (no output, exit 1) when GitHub cannot be asked, so a failed request never reads as "none left".
repo_secrets() {
  local all; all=$(gh secret list --repo "$repo" --json name -q '.[].name') || { echo "cannot list the repository's secrets" >&2; return 1; }
  grep -E '^(APPLE_|TAURI_SIGNING_|AZURE_)' <<< "$all" || true
}

check_repo_secrets() {
  local left; left=$(repo_secrets) || return 1
  [ -z "$left" ] || { echo "repository-level signing secrets remain (run scripts/setup-release-env.sh --drop-repo-secrets):" $left >&2; return 1; }
  echo "ok: no signing secrets at repository level"
}

if [ "${1:-}" = "--check" ]; then check && check_repo_secrets; exit; fi
if [ "${1:-}" = "--check-env" ]; then check; exit; fi

if [ "${1:-}" = "--drop-repo-secrets" ]; then
  left=$(repo_secrets) || exit 1
  [ -n "$left" ] || { echo "no repository-level signing secrets"; exit 0; }
  echo "Repository-level secrets to delete from $repo:" $left
  read -r -p "Delete them? Set the environment's first (scripts/set-apple-secrets.sh). [y/N] " yes
  [ "$yes" = y ] || exit 1
  for n in $left; do gh secret delete "$n" --repo "$repo"; done
  check_repo_secrets; exit
fi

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
