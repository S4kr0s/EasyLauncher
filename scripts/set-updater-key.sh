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

# The password never goes on a command line (other local processes can read those): Tauri asks
# for it itself when it makes the key, and the probe below gets it through its environment.
mkdir -p "$(dirname "$key")"
if [ ! -e "$key" ]; then
  echo "Tauri now asks for a new password for the updater key (it must not be empty)."
  (cd app && npx tauri signer generate -w "$key")
  chmod 600 "$key"
  read -rsp "The same password once more, to check it and upload it: " pw; echo
else
  echo "Using the existing key $key"
  read -rsp "Its password: " pw; echo
fi
[ -n "$pw" ] || { echo "The password is empty." >&2; exit 1; }

# The password must open the key: a typo here would upload a password the tag build cannot use.
probe=$(mktemp -d); trap 'rm -rf "$probe"' EXIT
echo probe > "$probe/f"
(cd app && TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$pw" npx tauri signer sign -f "$key" "$probe/f" > /dev/null 2>&1) || { echo "That password does not open $key." >&2; exit 1; }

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
