# Contributing

Thanks for helping. Bug reports and small pull requests are welcome.

## Reporting a bug

Use the bug report template. It asks for your OS, the EasyLauncher version (Settings or About) and the
game and pack you were playing. The **Log** tab of a project has the launcher output; paste the part
around the error.

## Building

You need Rust (stable) and Node 22.

```bash
cargo test -p easylauncher-core -p ezl -p easylauncher
cd app && npm ci && npm test && npx svelte-check && npx tauri dev
```

Set `EASYLAUNCHER_HOME` to a scratch folder while testing so your real projects stay untouched.

## Rules

- The pack format (`docs/MANIFEST.md`, schema 1) is a public contract: only additive changes.
- Any change to sync policies keeps `packages/core/tests/sync_policies.rs` green and extends it.
- UI text goes through `app/src/lib/i18n.ts` in English and German; `npm test` fails on text that doesn't.
- A new network host goes into `app/src/lib/contacts.ts` and the README's Privacy section; `npm test` checks both.
- After changing dependencies, run `scripts/notices.sh` and commit `THIRD_PARTY_NOTICES.md`.
- The version lives only in the root `Cargo.toml` (and `app/package.json`, kept equal by `node scripts/check-version.mjs`).

By contributing you agree that your contribution is released under the MIT license.
