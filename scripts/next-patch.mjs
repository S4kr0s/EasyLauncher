#!/usr/bin/env node
// The next patch version after a version, for the updater e2e build: 1.0.0 -> 1.0.1, and a
// prerelease moves on to the next patch too (1.0.1-beta.1 -> 1.0.2), which semver orders above it.
//   node scripts/next-patch.mjs <version>
import { fileURLToPath } from "node:url";

export function nextPatch(version) {
  const m = /^(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/.exec(version.trim());
  if (!m) throw new Error(`not a version: ${version}`);
  return `${m[1]}.${m[2]}.${Number(m[3]) + 1}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) console.log(nextPatch(process.argv[2] ?? ""));
