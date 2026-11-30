# Signing and releasing

Pull requests and `main` build unsigned installers. Their updater is signed with a
throwaway key made inside the job, so CI can test the whole update path without
any secret, and they ask a feed that never answers, so they are never offered real releases. Only a `v*` tag builds a release, and only those jobs can read the
secrets below: they live in the protected GitHub environment `release`, which
only `v*` tags may use. `scripts/check-workflows.mjs` fails CI if any other job
reads a secret or uses that environment.

One-time setup, in this order (all scripts ask before they change anything and
print nothing secret):

1. `scripts/setup-release-env.sh`: creates the `release` environment and allows only the tag pattern `v*`.
   `scripts/setup-release-env.sh --check` reads it back.
2. `scripts/set-apple-secrets.sh`: Developer ID certificate and notarization login (see macOS below).
   Then `scripts/setup-release-env.sh --drop-repo-secrets` deletes the old repository-level `APPLE_*`
   secrets: any workflow on any branch could read those, the release jobs read only the environment's.
   `--check` fails while any repository-level signing secret is left, and `set-updater-key.sh` needs it to pass.
3. `scripts/set-updater-key.sh`: EasyLauncher's own updater key (see below). Commit `app/src-tauri/updater.pub`.
4. Release: update `CHANGELOG.md`, then push a tag `vX.Y.Z` matching `workspace.package.version`.
   CI checks the tag, signs, notarizes, verifies, and publishes the installers plus `latest.json`.

## Updater key

Installed copies check `https://github.com/S4kr0s/EasyLauncher/releases/latest/download/latest.json`
and install an update only if it is signed with the key whose public half was built in.

- `scripts/set-updater-key.sh` generates the key with a password, keeps the private key at
  `~/.tauri/easylauncher-updater.key` (outside the repo), writes the public key to
  `app/src-tauri/updater.pub` and stores `TAURI_SIGNING_PRIVATE_KEY` and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the `release` environment.
- **Back up the private key and its password** (password manager). If it is lost, installed
  copies can never be updated again; players would have to download the next version by hand.
- Never replace `updater.pub` once a release shipped with it. The script refuses to.
- Without `updater.pub` a tag build stops with "run scripts/set-updater-key.sh".
- The updater requires the signed version (`requireSignedVersion`): each signature names the
  version it was built for, and an update whose `latest.json` announces another version is
  refused. A tampered feed cannot pair a new version number with an older signed release.

Builds made without the updater overlay (`npx tauri dev`, a plain `npx tauri build`) have
no updater: Settings says "Updates are not available in this build" and nothing is fetched.

## macOS (Developer ID + notarization)

Needs a paid Apple Developer membership.

1. **Certificate.** In Xcode → Settings → Accounts → Manage Certificates, add a
   **Developer ID Application** certificate (not "Apple Development").
   Then in Keychain Access, export it with its private key as `devid.p12` and pick a password.
2. **Notarization key.** App Store Connect → Users and Access → Integrations →
   App Store Connect API → generate a key with the *Developer* role. Download
   `AuthKey_<KEYID>.p8` (it can only be downloaded once). Note the Issuer ID and the Key ID.
   An Apple ID with an app-specific password works too.
3. **Secrets.** `scripts/set-apple-secrets.sh` does this step (and the export in step 1)
   interactively. By hand, run these in the repo folder. Each one prompts for the value or
   reads it from a file, so the value never lands in shell history:

```bash
base64 -i devid.p12 | gh secret set APPLE_CERTIFICATE --env release
gh secret set APPLE_CERTIFICATE_PASSWORD --env release
gh secret set APPLE_SIGNING_IDENTITY --env release   # e.g. Developer ID Application: Your Name (TEAMID)
gh secret set APPLE_API_ISSUER --env release         # Issuer ID
gh secret set APPLE_API_KEY --env release            # Key ID
gh secret set APPLE_API_KEY_P8 --env release < AuthKey_KEYID.p8
```

`security find-identity -v -p codesigning` shows the exact identity string.
Delete `devid.p12` afterwards. A tag build signs the app, notarizes and staples the app and
the `.dmg`, and checks both with `codesign`, `spctl` and `stapler`. It stops if the identity is missing.

## Windows

Without a signature, SmartScreen says "Windows protected your PC". The player
clicks **More info → Run anyway** once. For a group of friends that is usually acceptable.

| Option | Cost | Notes |
| --- | --- | --- |
| Unsigned | free | One extra click per install. |
| Azure Trusted Signing (Artifact Signing) | ~10 $/month | Cheapest real signing; works in CI. Requires identity validation, and eligibility for individuals depends on country, so check before paying. |
| OV code-signing certificate | ~200–400 $/year | Since 2023 the key must live on a hardware token or cloud HSM, so CI needs the vendor's cloud signing. SmartScreen still warns until downloads build reputation. |

Neither paid option removes the warning on day one; SmartScreen reputation grows with downloads.

### Azure Trusted Signing (wired, off)

The release build can sign the app and the installer with
[trusted-signing-cli](https://github.com/Levminer/trusted-signing-cli). It stays **off**
until the repository variable `WINDOWS_SIGNING` is `true`. To turn it on:

1. Create a Trusted Signing account and a certificate profile in Azure, and an app
   registration (service principal) with the *Trusted Signing Certificate Profile Signer* role on it.
2. Repository variables: `AZURE_SIGNING_ENDPOINT` (e.g. `https://weu.codesigning.azure.net`),
   `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE`.
3. Secrets in the `release` environment: `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_TENANT_ID`.
4. Repository variable `WINDOWS_SIGNING` = `true`.

Any other value than `true` or `false` stops the build, as does `true` with a missing variable.
PR builds run the same signing hook with a stub (`scripts/test/stub-sign.mjs`) and check that a
failing sign command fails the build.
