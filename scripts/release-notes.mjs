#!/usr/bin/env node
// The CHANGELOG.md section for one version, matched exactly (1.0.1-beta.1 never matches 1.0.1-beta-1).
// Usage: node scripts/release-notes.mjs <version> [CHANGELOG.md]   (exits 1 when there is no section)
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The lines under "## [version]" (optionally followed by " - date") up to the next "## [" heading. */
export function notes(changelog, version) {
  const out = [];
  let on = false;
  for (const line of changelog.split(/\r?\n/)) {
    if (line.startsWith("## [")) {
      const v = line.slice(4, line.indexOf("]"));
      on = line.indexOf("]") > 4 && v === version;
      continue;
    }
    if (on) out.push(line);
  }
  return out.join("\n").trim();
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [version, file = "CHANGELOG.md"] = process.argv.slice(2);
  const text = notes(readFileSync(file, "utf8"), version ?? "");
  if (!version || !text) {
    console.error(`${file} has no section for ${version}`);
    process.exit(1);
  }
  console.log(text);
}
