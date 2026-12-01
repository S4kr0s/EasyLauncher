#!/usr/bin/env node
// The version is set once, in the root Cargo.toml. This checks that every other
// place that carries it agrees, and (given a tag such as v1.0.0) that the tag does.
// Usage: node scripts/check-version.mjs [--root dir] [--tag vX.Y.Z]
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

export function versions(root) {
  const cargo = readFileSync(join(root, "Cargo.toml"), "utf8");
  const ws = cargo.match(/\[workspace\.package\][^[]*?\bversion\s*=\s*"([^"]+)"/s)?.[1];
  const pkg = JSON.parse(readFileSync(join(root, "app", "package.json"), "utf8")).version;
  const lockJson = JSON.parse(readFileSync(join(root, "app", "package-lock.json"), "utf8"));
  // A Windows checkout may turn the lockfile's line endings into CRLF.
  const lock = readFileSync(join(root, "Cargo.lock"), "utf8").replace(/\r\n/g, "\n");
  const crate = (name) => lock.match(new RegExp(`\\[\\[package\\]\\]\\nname = "${name}"\\nversion = "([^"]+)"`))?.[1];
  const conf = JSON.parse(readFileSync(join(root, "app", "src-tauri", "tauri.conf.json"), "utf8"));
  return {
    "Cargo.toml workspace.package.version": ws,
    "app/package.json": pkg,
    "app/package-lock.json": lockJson.version,
    'app/package-lock.json packages[""]': lockJson.packages?.[""]?.version,
    "Cargo.lock easylauncher": crate("easylauncher"),
    "Cargo.lock easylauncher-core": crate("easylauncher-core"),
    "Cargo.lock ezl": crate("ezl"),
    // Tauri falls back to the Cargo version when the config has none.
    "tauri.conf.json version (must be absent)": conf.version === undefined ? ws : `${conf.version} (set)`,
  };
}

/** Release versions: 1.0.0, or a prerelease such as 1.1.0-beta.1 (published as a GitHub prerelease). */
export const VERSION_RE = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;

export function check(root, tag) {
  const v = versions(root);
  const want = v["Cargo.toml workspace.package.version"];
  const problems = [];
  if (!want || !VERSION_RE.test(want)) problems.push(`Cargo.toml has no valid workspace version (${want})`);
  for (const [where, got] of Object.entries(v)) if (got !== want) problems.push(`${where} is ${got}, expected ${want}`);
  if (tag !== undefined && tag !== `v${want}`) problems.push(`tag ${tag} does not match version ${want} (expected v${want})`);
  return { version: want, problems };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const opt = (n) => (args.includes(n) ? args[args.indexOf(n) + 1] : undefined);
  const root = opt("--root") ?? join(dirname(fileURLToPath(import.meta.url)), "..");
  const { version, problems } = check(root, opt("--tag"));
  if (problems.length) {
    for (const p of problems) console.error(`version: ${p}`);
    process.exit(1);
  }
  console.log(`version ${version} everywhere${opt("--tag") ? `, tag ${opt("--tag")} matches` : ""}`);
}
