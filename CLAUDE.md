# EasyLauncher

Game launcher for friends: hubs of projects, update-without-losing-settings sync, Minecraft first.
Design: `docs/DESIGN.md`. Wire format: `docs/MANIFEST.md`.

Parts: `packages/core` (lib), `cli` (`ezl`), `app` (Tauri + Svelte). Cargo workspace at the root.

- Rust comes from Homebrew rustup, which is keg-only: start cargo commands with
  `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Tests: `cargo test -p easylauncher-core`. The sync acceptance test is `packages/core/tests/sync_policies.rs`;
  any change to sync policies must keep it green and extend it.
- Never log full java command lines or classpaths (huge). Never read other launchers' account files.
- The pack format is a public contract (schema 1). Additive changes only; bump `SCHEMA` otherwise.
- Version: only the root `Cargo.toml` (`workspace.package.version`) and `app/package.json`;
  `node scripts/check-version.mjs` keeps them, `package-lock.json` and `Cargo.lock` equal. Releases are `v*` tags.
- UI checks: `cd app && npm test && npx svelte-check`. UI text goes through `src/lib/i18n.ts` (en, de);
  network hosts through `src/lib/contacts.ts` and the README Privacy section. Both are tested.
- Workflow scripts: `node --test 'scripts/test/*.test.mjs'` (latest.json, Tauri overlay, workflow guard).
- After dependency changes run `scripts/notices.sh` (needs cargo-about) and commit `THIRD_PARTY_NOTICES.md`.
- Release and updater setup: `docs/SIGNING.md`. Never commit a private key or generate the real updater key.

<!-- tix:agents:begin -->
tix holds this repo's tickets. Use it only when Philipp mentions tix or a ticket, or in a tix run (`TIX_RUN` or `TIX_BATCH` set, or a folder under `~/Projects/.tix-wt`); otherwise work on a branch with a PR to main. In a tix run, run `tix claim <id>`; it prints your steps. Coordinators: `tix procedure coordinator --project ELAU`.
<!-- tix:agents:end -->
