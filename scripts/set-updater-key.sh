#!/usr/bin/env bash
# Makes EasyLauncher's own updater key, once, by the repository owner.
# - the private key goes to ~/.tauri/easylauncher-updater.key (outside the repo;
#   back it up in your password manager: without it no installed copy can be updated)
# - the public key goes to app/src-tauri/updater.pub (commit it)
# - key and password go straight into the `release` environment's secrets
# Usage: scripts/set-updater-key.sh            (refuses to replace an existing key)
set -euo pipefail
cd "$(dirname "$0")/.."
key=${EASYLAUNCHER_UPDATER_KEY:-$HOME/.tauri/easylauncher-updater.key}
pub=app/src-tauri/updater.pub

if [ -e "$pub" ]; then
  echo "$pub exists. Installed copies trust that key; replacing it means they never update again." >&2
  echo "To only re-upload the secrets from $key, delete nothing and run: gh secret set --env release ..." >&2
  exit 1
fi
scripts/setup-release-env.sh --check > /dev/null || { echo "Run scripts/setup-release-env.sh first." >&2; exit 1; }

mkdir -p "$(dirname "$key")"
if [ ! -e "$key" ]; then
  read -rsp "New password for the updater key: " pw; echo
  read -rsp "Again: " pw2; echo
  [ "$pw" = "$pw2" ] && [ -n "$pw" ] || { echo "Passwords differ or are empty." >&2; exit 1; }
  (cd app && npx tauri signer generate --ci -p "$pw" -w "$key")
  chmod 600 "$key"
else
  echo "Using the existing key $key"
  read -rsp "Its password: " pw; echo
fi

# The password must open the key: a typo here would upload a password the tag build cannot use.
probe=$(mktemp -d); trap 'rm -rf "$probe"' EXIT
echo probe > "$probe/f"
(cd app && npx tauri signer sign -f "$key" -p "$pw" "$probe/f" > /dev/null 2>&1) || { echo "That password does not open $key." >&2; exit 1; }

# The public key must belong to that private key: verify the probe's signature with it.
base64 --decode < "$key.pub" > "$probe/updater.pub"
node scripts/verify-minisign.mjs --pubkey "$probe/updater.pub" "$probe/f" > /dev/null \
  || { echo "$key.pub does not belong to $key." >&2; exit 1; }

# Upload first: updater.pub blocks a rerun, so it is written only once both secrets are set.
gh secret set TAURI_SIGNING_PRIVATE_KEY --env release < "$key"
printf '%s' "$pw" | gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release

# Tauri's .pub file is base64 of the minisign public key; updater.pub keeps the plain minisign text.
cp "$probe/updater.pub" "$pub.tmp" && mv "$pub.tmp" "$pub"
head -2 "$pub"
echo
echo "Done. Now: back up $key and its password, then commit $pub."
