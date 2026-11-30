#!/usr/bin/env node
// Fails when a packaged build log (tauri build: Vite, cargo, rustc and the Tauri bundler) has a warning
// that main's build does not have. scripts/build-warnings-allowed.txt lists main's warnings.
//   node scripts/build-warnings.mjs <build.log>...
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

/** The distinct warning messages in a build log (ANSI colours and the "generated N warnings" summaries dropped). */
export function warnings(text) {
  const found = new Set();
  for (const raw of text.replace(/\x1b\[[0-9;]*[A-Za-z]/g, "").split(/\r?\n/)) {
    const line = raw.trim();
    const m =
      /^warning(?:\[[\w-]+\])?:\s*(.+)$/.exec(line) ?? // cargo, rustc
      /^Warn\s+(.+)$/.exec(line) ?? // Tauri
      /^\(!\)\s*(.+)$/.exec(line) ?? // Vite
      /^npm warn\s+(.+)$/i.exec(line) ?? // npm ci ("npm warn deprecated ...")
      /^\(node:\d+\)\s+(?:\[[\w-]+\]\s+)?(\w*Warning:\s*.+)$/.exec(line) ?? // Node ("(node:123) [DEP0040] DeprecationWarning: ..."), pid dropped
      /^(warning \d+:\s*.+)$/.exec(line); // makensis ("warning 6000: unknown variable/constant ..."), kept with its number
    if (m && !/ generated \d+ warnings?\b/.test(m[1])) found.add(m[1].trim());
  }
  return [...found];
}

export function allowed(text) {
  return text.split(/\r?\n/).map((l) => l.trim()).filter((l) => l && !l.startsWith("#"));
}

export const unexpected = (log, allow) => warnings(log).filter((w) => !allow.includes(w));

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const log = process.argv.slice(2).map((f) => readFileSync(f, "utf8")).join("\n");
  const extra = unexpected(log, allowed(readFileSync(join(here, "build-warnings-allowed.txt"), "utf8")));
  if (extra.length) {
    console.error(`build: ${extra.length} warning(s) not in scripts/build-warnings-allowed.txt (main's warnings):\n${extra.map((w) => `  ${w}`).join("\n")}`);
    process.exit(1);
  }
  console.log("build: no warnings beyond main's");
}
