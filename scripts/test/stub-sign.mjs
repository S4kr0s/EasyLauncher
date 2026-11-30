#!/usr/bin/env node
// Stand-in for the Windows sign command in CI: records each file Tauri asks to
// sign in $STUB_SIGN_LOG, or fails with --fail so CI can show a failed signing
// stops the build.
import { appendFileSync, existsSync } from "node:fs";
const args = process.argv.slice(2);
if (args[0] === "--fail") {
  console.error(`stub-sign: refusing to sign ${args[1]}`);
  process.exit(3);
}
const file = args[0];
if (!file || !existsSync(file)) {
  console.error(`stub-sign: no such file ${file}`);
  process.exit(2);
}
appendFileSync(process.env.STUB_SIGN_LOG ?? "stub-sign.log", `${file}\n`);
