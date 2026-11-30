#!/usr/bin/env node
// Writes the Tauri config overlay a CI build passes with `tauri build --config`.
// The committed tauri.conf.json has no updater block, so local and dev builds
// never contact the update server; only builds made with --updater do.
//
//   --updater <pubkey file>   enable the updater with this public key and write updater artifacts
//   --endpoint <url>          latest.json location; required unless --release (which uses the GitHub
//                             release), so test builds signed with a throwaway key never see real releases
//   --insecure                allow an http:// endpoint (127.0.0.1 only; end-to-end test)
//   --version <x.y.z>         override the app version (end-to-end test)
//   --sign-command <cmd>      Windows signCommand (test stub); %1 is the file
//   --release                 tag builds: refuses the test-only options above
//   --out <file>              write there instead of stdout
//
// Windows signing (Azure Trusted Signing) is on only when WINDOWS_SIGNING=true,
// and then needs AZURE_SIGNING_ENDPOINT, AZURE_SIGNING_ACCOUNT and AZURE_SIGNING_PROFILE.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const ENDPOINT = "https://github.com/S4kr0s/EasyLauncher/releases/latest/download/latest.json";
/** For builds that must not be offered anything: nothing listens there, and the start-up check fails quietly. */
export const NO_FEED = "https://127.0.0.1:9/latest.json";

/** Tauri wants the minisign public key file base64-encoded; accept either form. */
export function pubkey(text) {
  const t = text.trim();
  if (t.startsWith("untrusted comment:")) return Buffer.from(t + "\n").toString("base64");
  const decoded = Buffer.from(t, "base64").toString("utf8");
  if (!decoded.startsWith("untrusted comment:")) throw new Error("not a minisign public key");
  return t;
}

export function overlay(opts, env = process.env) {
  const o = {};
  const release = !!opts.release;
  if (release) {
    for (const k of ["insecure", "version", "signCommand"]) if (opts[k]) throw new Error(`--${k.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())} is test-only and not allowed with --release`);
    if (!opts.updater) throw new Error("--release needs --updater");
  }
  if (opts.updater) {
    if (!existsSync(opts.updater)) throw new Error(`${opts.updater} is missing: run scripts/set-updater-key.sh and commit the public key`);
    if (!release && !opts.endpoint) throw new Error(`--updater needs --endpoint outside --release (${NO_FEED} for none); only release builds use the GitHub feed`);
    const endpoint = opts.endpoint ?? ENDPOINT;
    const url = new URL(endpoint);
    if (url.protocol !== "https:") {
      if (!opts.insecure) throw new Error(`endpoint ${endpoint} is not https (pass --insecure for a local test)`);
      if (url.hostname !== "127.0.0.1") throw new Error("--insecure only allows 127.0.0.1");
    }
    if (release && endpoint !== ENDPOINT) throw new Error(`release builds use ${ENDPOINT}`);
    o.plugins = {
      updater: {
        pubkey: pubkey(readFileSync(opts.updater, "utf8")),
        endpoints: [endpoint],
        windows: { installMode: "passive" },
        // The signature's trusted comment must name the version latest.json announces, so a
        // tampered feed cannot pair a new version number with an older signed release.
        requireSignedVersion: true,
        ...(opts.insecure ? { dangerousInsecureTransportProtocol: true } : {}),
      },
    };
    o.bundle = { createUpdaterArtifacts: true };
  }
  if (opts.version) o.version = opts.version;

  let signCommand = opts.signCommand;
  if (env.WINDOWS_SIGNING === "true") {
    if (signCommand) throw new Error("--sign-command and WINDOWS_SIGNING both set");
    const need = ["AZURE_SIGNING_ENDPOINT", "AZURE_SIGNING_ACCOUNT", "AZURE_SIGNING_PROFILE"];
    const missing = need.filter((k) => !env[k]);
    if (missing.length) throw new Error(`WINDOWS_SIGNING=true but ${missing.join(", ")} not set`);
    signCommand = `trusted-signing-cli -e ${env.AZURE_SIGNING_ENDPOINT} -a ${env.AZURE_SIGNING_ACCOUNT} -c ${env.AZURE_SIGNING_PROFILE} -d EasyLauncher %1`;
  } else if (env.WINDOWS_SIGNING && env.WINDOWS_SIGNING !== "false") {
    throw new Error(`WINDOWS_SIGNING must be true or false, not ${env.WINDOWS_SIGNING}`);
  }
  if (signCommand) {
    // Object form, so Tauri passes the file path as one argument even with spaces.
    const [cmd, ...args] = words(signCommand);
    if (!args.includes("%1")) throw new Error("the sign command needs %1 for the file");
    o.bundle = { ...o.bundle, windows: { signCommand: { cmd, args } } };
  }
  return o;
}

/** Splits a command line into words; "double" or 'single' quotes keep spaces (a checkout path with spaces). */
export function words(line) {
  const out = [];
  const re = /"([^"]*)"|'([^']*)'|([^\s"']+)/g;
  let word = null, last = 0, m;
  while ((m = re.exec(line))) {
    if (word !== null && m.index > last) { out.push(word); word = null; }
    word = (word ?? "") + (m[1] ?? m[2] ?? m[3]);
    last = re.lastIndex;
  }
  if (word !== null) out.push(word);
  return out;
}

export function parse(argv) {
  const opts = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const val = () => {
      const v = argv[++i];
      if (v === undefined) throw new Error(`${a} needs a value`);
      return v;
    };
    if (a === "--updater") opts.updater = val();
    else if (a === "--endpoint") opts.endpoint = val();
    else if (a === "--version") opts.version = val();
    else if (a === "--sign-command") opts.signCommand = val();
    else if (a === "--out") opts.out = val();
    else if (a === "--insecure") opts.insecure = true;
    else if (a === "--release") opts.release = true;
    else throw new Error(`unknown option ${a}`);
  }
  return opts;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const opts = parse(process.argv.slice(2));
    const json = JSON.stringify(overlay(opts), null, 2) + "\n";
    if (opts.out) writeFileSync(opts.out, json);
    else process.stdout.write(json);
  } catch (e) {
    console.error(`tauri-overlay: ${e.message}`);
    process.exit(1);
  }
}
