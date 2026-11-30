#!/usr/bin/env node
// Collects the signed updater artifacts of a build and writes the release files:
// the installers under stable names plus latest.json, which the app's updater reads.
//
//   node scripts/latest-json.mjs --version 1.0.0 --artifacts dist --out release \
//     --base-url https://github.com/S4kr0s/EasyLauncher/releases/download/v1.0.0 \
//     [--notes-file notes.md] [--date 2026-01-01T00:00:00Z] [--platforms mac,windows]
import { copyFileSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

function walk(dir) {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });
}

function signature(file) {
  let sig;
  try {
    sig = readFileSync(`${file}.sig`, "utf8").trim();
  } catch {
    throw new Error(`${basename(file)} has no .sig next to it (was the build made with --updater?)`);
  }
  if (!Buffer.from(sig, "base64").toString("utf8").startsWith("untrusted comment:")) throw new Error(`${basename(file)}.sig is not a minisign signature`);
  return sig;
}

/** The version the Tauri CLI wrote into the signature's trusted comment ("version:1.0.1"), or null. */
export function signedVersion(sig) {
  const comment = Buffer.from(sig, "base64").toString("utf8").split("\n").find((l) => l.startsWith("trusted comment:")) ?? "";
  const field = comment.slice("trusted comment:".length).trim().split("\t").find((f) => f.startsWith("version:"));
  return field ? field.slice("version:".length).trim() : null;
}

const PLATFORMS = {
  mac: { match: (f) => f.endsWith(".app.tar.gz"), name: (v) => `EasyLauncher_${v}_universal.app.tar.gz`, keys: ["darwin-aarch64", "darwin-x86_64"] },
  windows: { match: (f) => /-setup\.exe$/.test(f), name: (v) => `EasyLauncher_${v}_x64-setup.exe`, keys: ["windows-x86_64"] },
};

export function build({ version, artifacts, out, baseUrl, notes = "", date = new Date().toISOString(), platforms = ["mac", "windows"] }) {
  if (!/^\d+\.\d+\.\d+/.test(version ?? "")) throw new Error(`bad --version ${version}`);
  if (!baseUrl) throw new Error("--base-url is required");
  const files = walk(artifacts);
  const manifest = { version, notes, pub_date: new Date(date).toISOString(), platforms: {} };
  mkdirSync(out, { recursive: true });
  for (const p of platforms) {
    const spec = PLATFORMS[p];
    if (!spec) throw new Error(`unknown platform ${p}`);
    const found = files.filter((f) => spec.match(f));
    if (found.length !== 1) throw new Error(`${p}: expected one updater artifact, found ${found.length}${found.length ? `: ${found.map((f) => basename(f)).join(", ")}` : ""}`);
    const src = found[0];
    const sig = signature(src);
    // The app sets requireSignedVersion: an artifact signed for another version would be refused by every client.
    const signed = signedVersion(sig);
    if (signed === null) throw new Error(`${basename(src)}.sig names no version (rebuild with Tauri CLI 2.12 or newer)`);
    if (signed.replace(/^v/, "") !== version.replace(/^v/, "")) throw new Error(`${basename(src)} is signed for ${signed}, not ${version}`);
    const name = spec.name(version);
    copyFileSync(src, join(out, name));
    copyFileSync(`${src}.sig`, join(out, `${name}.sig`));
    for (const key of spec.keys) manifest.platforms[key] = { signature: sig, url: `${baseUrl.replace(/\/$/, "")}/${name}` };
  }
  writeFileSync(join(out, "latest.json"), JSON.stringify(manifest, null, 2) + "\n");
  return manifest;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const a = process.argv.slice(2);
  const opt = (n) => (a.includes(n) ? a[a.indexOf(n) + 1] : undefined);
  try {
    const m = build({
      version: opt("--version"),
      artifacts: opt("--artifacts") ?? "dist",
      out: opt("--out") ?? "release",
      baseUrl: opt("--base-url"),
      notes: opt("--notes-file") ? readFileSync(opt("--notes-file"), "utf8").trim() : "",
      date: opt("--date"),
      platforms: (opt("--platforms") ?? "mac,windows").split(","),
    });
    console.log(`latest.json: ${m.version} for ${Object.keys(m.platforms).join(", ")}`);
  } catch (e) {
    console.error(`latest-json: ${e.message}`);
    process.exit(1);
  }
}
