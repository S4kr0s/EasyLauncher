// node --test 'scripts/test/*.test.mjs'
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, copyFileSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { check, VERSION_RE } from "../check-version.mjs";
import { overlay, parse, ENDPOINT, NO_FEED } from "../tauri-overlay.mjs";
import { build } from "../latest-json.mjs";
import { verifyData } from "../verify-minisign.mjs";
import { notes } from "../release-notes.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");
const fx = (n) => join(here, "fixtures", n);
const tmp = () => mkdtempSync(join(tmpdir(), "ezl test ä "));
const pub = fx("throwaway.key.pub");

// ---- check-version ----

function versionTree() {
  const dir = tmp();
  for (const f of ["Cargo.toml", "Cargo.lock", "app/package.json", "app/package-lock.json", "app/src-tauri/tauri.conf.json"]) {
    mkdirSync(dirname(join(dir, f)), { recursive: true });
    copyFileSync(join(root, f), join(dir, f));
  }
  const edit = (f, fn) => writeFileSync(join(dir, f), fn(readFileSync(join(dir, f), "utf8")));
  return { dir, edit };
}

test("check-version: the repository agrees with itself", () => {
  const { version, problems } = check(root);
  assert.deepEqual(problems, []);
  assert.match(version, VERSION_RE);
  assert.deepEqual(check(root, `v${version}`).problems, []);
});

test("check-version: a prerelease version passes the same gates as a release", () => {
  const { version } = check(root);
  const beta = "1.0.1-beta.1";
  assert.match(beta, VERSION_RE);
  const { dir, edit } = versionTree();
  for (const f of ["Cargo.toml", "app/package.json"]) edit(f, (t) => t.replaceAll(`version = "${version}"`, `version = "${beta}"`).replaceAll(`"version": "${version}"`, `"version": "${beta}"`));
  edit("app/package-lock.json", (t) => t.replaceAll(`"version": "${version}"`, `"version": "${beta}"`));
  edit("Cargo.lock", (t) => t.replace(/(name = "(?:easylauncher|easylauncher-core|ezl)"\nversion = )"[^"]+"/g, `$1"${beta}"`));
  const r = check(dir, `v${beta}`);
  assert.deepEqual(r.problems, []);
  assert.equal(r.version, beta);
});

test("check-version: each place that drifts is named", () => {
  const { version } = check(root);
  const cases = [
    ["app/package.json", (t) => t.replace(`"version": "${version}"`, '"version": "9.9.9"'), /app\/package\.json is 9\.9\.9/],
    ["app/package-lock.json", (t) => t.replace(`"version": "${version}"`, '"version": "9.9.9"'), /package-lock\.json is 9\.9\.9/],
    ["Cargo.lock", (t) => t.replace(`name = "ezl"\nversion = "${version}"`, 'name = "ezl"\nversion = "9.9.9"'), /Cargo\.lock ezl is 9\.9\.9/],
    ["Cargo.lock", (t) => t.replace(`name = "easylauncher-core"\nversion = "${version}"`, 'name = "easylauncher-core"\nversion = "9.9.9"'), /easylauncher-core is 9\.9\.9/],
    ["app/src-tauri/tauri.conf.json", (t) => t.replace("{", '{\n  "version": "1.0.0",'), /tauri\.conf\.json version \(must be absent\) is 1\.0\.0 \(set\)/],
    ["Cargo.toml", (t) => t.replace(`version = "${version}"`, 'version = "one"'), /no valid workspace version/],
  ];
  for (const [file, fn, want] of cases) {
    const { dir, edit } = versionTree();
    edit(file, fn);
    const { problems } = check(dir);
    assert.ok(problems.some((p) => want.test(p)), `${file}: ${problems.join("; ")}`);
  }
});

test("check-version: a Windows checkout with CRLF line endings passes", () => {
  const { version } = check(root);
  const { dir, edit } = versionTree();
  for (const f of ["Cargo.toml", "Cargo.lock", "app/package.json", "app/package-lock.json", "app/src-tauri/tauri.conf.json"]) edit(f, (t) => t.replace(/\r?\n/g, "\r\n"));
  assert.deepEqual(check(dir, `v${version}`).problems, []);
});

test("check-version: a tag must match", () => {
  const { version } = check(root);
  assert.match(check(root, "v0.0.1").problems.join(), /tag v0\.0\.1 does not match/);
  assert.match(check(root, version).problems.join(), /expected v/);
});

// ---- tauri-overlay ----

test("overlay: no options gives a build without an updater", () => {
  assert.deepEqual(overlay({}, {}), {});
});

test("overlay: --updater configures the plugin, artifacts, the endpoint and the signed version", () => {
  const o = overlay({ updater: pub, endpoint: NO_FEED }, {});
  assert.equal(o.bundle.createUpdaterArtifacts, true);
  assert.deepEqual(o.plugins.updater.endpoints, [NO_FEED]);
  assert.equal(o.plugins.updater.requireSignedVersion, true);
  assert.equal(o.plugins.updater.windows.installMode, "passive");
  assert.equal(Buffer.from(o.plugins.updater.pubkey, "base64").toString().split("\n")[0], "untrusted comment: minisign public key: 4930AEF72A5BF5D9");
  assert.ok(!o.plugins.updater.dangerousInsecureTransportProtocol);
  assert.equal(o.bundle.windows, undefined);
});

test("overlay: only --release builds use the GitHub feed; others must name an endpoint", () => {
  assert.throws(() => overlay({ updater: pub }, {}), /needs --endpoint outside --release/);
  assert.deepEqual(overlay({ updater: pub, endpoint: ENDPOINT }, {}).plugins.updater.endpoints, [ENDPOINT]);
  const r = overlay({ release: true, updater: pub }, {});
  assert.deepEqual(r.plugins.updater.endpoints, [ENDPOINT]);
  assert.equal(r.plugins.updater.requireSignedVersion, true);
});

test("overlay: plain http only for 127.0.0.1 and only with --insecure", () => {
  assert.throws(() => overlay({ updater: pub, endpoint: "http://127.0.0.1:8765/latest.json" }, {}), /not https/);
  assert.throws(() => overlay({ updater: pub, endpoint: "http://example.com/latest.json", insecure: true }, {}), /only allows 127\.0\.0\.1/);
  const o = overlay({ updater: pub, endpoint: "http://127.0.0.1:8765/latest.json", insecure: true }, {});
  assert.equal(o.plugins.updater.dangerousInsecureTransportProtocol, true);
});

test("overlay: --release refuses every test option and a missing key", () => {
  for (const extra of [{ insecure: true }, { version: "1.0.1" }, { signCommand: "x %1" }])
    assert.throws(() => overlay({ release: true, updater: pub, ...extra }, {}), /test-only/);
  assert.throws(() => overlay({ release: true }, {}), /needs --updater/);
  assert.throws(() => overlay({ release: true, updater: "nope/updater.pub" }, {}), /set-updater-key\.sh/);
  assert.throws(() => overlay({ release: true, updater: pub, endpoint: "https://example.com/latest.json" }, {}), /release builds use/);
  assert.deepEqual(overlay({ release: true, updater: pub }, {}).plugins.updater.endpoints, [ENDPOINT]);
});

test("overlay: Windows signing stays off unless WINDOWS_SIGNING is exactly true", () => {
  assert.equal(overlay({ updater: pub, endpoint: NO_FEED }, { WINDOWS_SIGNING: "false" }).bundle.windows, undefined);
  assert.equal(overlay({ updater: pub, endpoint: NO_FEED }, {}).bundle.windows, undefined);
  assert.throws(() => overlay({ updater: pub, endpoint: NO_FEED }, { WINDOWS_SIGNING: "yes" }), /must be true or false/);
  assert.throws(() => overlay({ updater: pub, endpoint: NO_FEED }, { WINDOWS_SIGNING: "true", AZURE_SIGNING_ENDPOINT: "https://weu.codesigning.azure.net" }), /AZURE_SIGNING_ACCOUNT, AZURE_SIGNING_PROFILE not set/);
  const env = { WINDOWS_SIGNING: "true", AZURE_SIGNING_ENDPOINT: "https://weu.codesigning.azure.net", AZURE_SIGNING_ACCOUNT: "acct", AZURE_SIGNING_PROFILE: "prof" };
  const { cmd, args } = overlay({ release: true, updater: pub }, env).bundle.windows.signCommand;
  assert.equal(cmd, "trusted-signing-cli");
  assert.deepEqual(args, ["-e", env.AZURE_SIGNING_ENDPOINT, "-a", "acct", "-c", "prof", "-d", "EasyLauncher", "%1"]);
  assert.throws(() => overlay({ updater: pub, endpoint: NO_FEED, signCommand: "stub %1" }, env), /both set/);
});

test("overlay: a sign command needs %1; the CLI parser rejects unknown options", () => {
  assert.throws(() => overlay({ signCommand: "stub-sign" }, {}), /needs %1/);
  assert.deepEqual(overlay({ signCommand: "node stub.mjs %1" }, {}).bundle.windows.signCommand, { cmd: "node", args: ["stub.mjs", "%1"] });
  // A checkout path with spaces stays one argument when quoted.
  assert.deepEqual(overlay({ signCommand: 'node "D:/work space/EasyLauncher/scripts/test/stub-sign.mjs" --fail %1' }, {}).bundle.windows.signCommand,
    { cmd: "node", args: ["D:/work space/EasyLauncher/scripts/test/stub-sign.mjs", "--fail", "%1"] });
  assert.deepEqual(overlay({ signCommand: "'C:/Program Files/signer.exe' -d a\"b c\" %1" }, {}).bundle.windows.signCommand,
    { cmd: "C:/Program Files/signer.exe", args: ["-d", "ab c", "%1"] });
  assert.throws(() => parse(["--bogus"]), /unknown option/);
  assert.throws(() => parse(["--updater"]), /needs a value/);
});

// ---- verify-minisign ----

test("verify-minisign: a Tauri signature verifies; tampering and another key fail", () => {
  const data = readFileSync(fx("payload.bin"));
  const sig = readFileSync(fx("payload.bin.sig"), "utf8");
  const key = readFileSync(pub, "utf8");
  verifyData(data, sig, key);
  assert.throws(() => verifyData(Buffer.concat([data, Buffer.from("x")]), sig, key), /does not match the file/);
  assert.throws(() => verifyData(data, sig, readFileSync(fx("other.key.pub"), "utf8")), /different key/);
  // A changed trusted comment breaks the global signature.
  const lines = Buffer.from(sig, "base64").toString().split("\n");
  lines[2] = lines[2].replace("file:", "file:evil-");
  assert.throws(() => verifyData(data, Buffer.from(lines.join("\n")).toString("base64"), key), /trusted comment/);
  assert.throws(() => verifyData(data, "bm90IGEgc2ln", key), /not a minisign/);
});

// ---- latest-json ----

/** The fixture signature with "version:<v>" added to its trusted comment, as the Tauri CLI writes it.
 * latest-json reads the comment only; the clients verify the signature over it. */
function sigFor(v) {
  const text = Buffer.from(readFileSync(fx("payload.bin.sig"), "utf8").trim(), "base64").toString("utf8");
  const lines = text.split("\n").map((l) => (l.startsWith("trusted comment:") && v ? `${l}\tversion:${v}` : l));
  return Buffer.from(lines.join("\n")).toString("base64");
}

function artifacts({ mac = 1, win = 1, sig = true, signed = "1.0.0", winSigned = signed } = {}) {
  const dir = tmp();
  const put = (rel, v) => {
    mkdirSync(dirname(join(dir, rel)), { recursive: true });
    copyFileSync(fx("payload.bin"), join(dir, rel));
    if (sig) writeFileSync(join(dir, `${rel}.sig`), sigFor(v));
  };
  for (let i = 0; i < mac; i++) put(`EasyLauncher-macos-latest/bundle/macos/EasyLauncher${i || ""}.app.tar.gz`, signed);
  for (let i = 0; i < win; i++) put(`EasyLauncher-windows-latest/bundle/nsis/EasyLauncher_1.0.0_x64${i ? i : ""}-setup.exe`, winSigned);
  return dir;
}

test("latest-json: three platforms, versioned names, signatures from the .sig files", () => {
  const out = join(tmp(), "release");
  const m = build({ version: "1.0.0", artifacts: artifacts(), out, baseUrl: "https://github.com/S4kr0s/EasyLauncher/releases/download/v1.0.0/", notes: "Notes", date: "2026-11-29T00:00:00Z" });
  assert.deepEqual(Object.keys(m.platforms).sort(), ["darwin-aarch64", "darwin-x86_64", "windows-x86_64"]);
  assert.equal(m.platforms["darwin-aarch64"].url, "https://github.com/S4kr0s/EasyLauncher/releases/download/v1.0.0/EasyLauncher_1.0.0_universal.app.tar.gz");
  assert.equal(m.platforms["windows-x86_64"].url, "https://github.com/S4kr0s/EasyLauncher/releases/download/v1.0.0/EasyLauncher_1.0.0_x64-setup.exe");
  assert.equal(m.platforms["darwin-x86_64"].signature, sigFor("1.0.0"));
  assert.equal(m.notes, "Notes");
  assert.equal(m.version, "1.0.0");
  for (const f of ["latest.json", "EasyLauncher_1.0.0_universal.app.tar.gz.sig", "EasyLauncher_1.0.0_x64-setup.exe"]) assert.ok(existsSync(join(out, f)), f);
  assert.deepEqual(JSON.parse(readFileSync(join(out, "latest.json"), "utf8")), m);
});

test("latest-json: missing, doubled or unsigned artifacts fail", () => {
  const args = (dir) => ({ version: "1.0.0", artifacts: dir, out: join(tmp(), "r"), baseUrl: "https://x/" });
  assert.throws(() => build(args(artifacts({ win: 0 }))), /windows: expected one updater artifact, found 0/);
  assert.throws(() => build(args(artifacts({ mac: 2 }))), /mac: expected one updater artifact, found 2/);
  assert.throws(() => build(args(artifacts({ sig: false }))), /has no \.sig/);
  assert.throws(() => build({ ...args(artifacts()), version: "latest" }), /bad --version/);
  assert.throws(() => build({ ...args(artifacts()), baseUrl: "" }), /--base-url/);
});

test("latest-json: an artifact signed for another version, or for none, fails", () => {
  const args = (dir) => ({ version: "1.0.1", artifacts: dir, out: join(tmp(), "r"), baseUrl: "https://x/" });
  assert.equal(build(args(artifacts({ signed: "1.0.1" }))).version, "1.0.1");
  assert.equal(build(args(artifacts({ signed: "v1.0.1" }))).version, "1.0.1");
  assert.throws(() => build(args(artifacts({ signed: "1.0.1", winSigned: "1.0.0" }))), /x64-setup\.exe is signed for 1\.0\.0, not 1\.0\.1/);
  assert.throws(() => build(args(artifacts({ signed: null }))), /names no version/);
});

// ---- release-hosts ----

test("release-hosts: every redirect host of a download must be a listed contact", async () => {
  const { downloadHosts, unlisted, contactHosts } = await import("../release-hosts.mjs");
  const hops = {
    "https://github.com/o/r/releases/download/v1/a": { status: 302, location: "https://release-assets.githubusercontent.com/x?sig=1" },
    "https://release-assets.githubusercontent.com/x?sig=1": { status: 200 },
    "https://github.com/o/r/releases/download/v1/b": { status: 302, location: "https://objects.example.net/b" },
    "https://objects.example.net/b": { status: 200 },
  };
  const fake = async (url) => {
    const h = hops[url];
    return { status: h.status, ok: h.status < 300, headers: { get: () => h.location ?? null } };
  };
  assert.deepEqual(await downloadHosts("https://github.com/o/r/releases/download/v1/a", fake), ["github.com", "release-assets.githubusercontent.com"]);
  assert.deepEqual(await unlisted("https://github.com/o/r/releases/download/v1/a", fake), []);
  assert.deepEqual(await unlisted("https://github.com/o/r/releases/download/v1/b", fake), ["objects.example.net"]);
  assert.ok(contactHosts().has("release-assets.githubusercontent.com"));
});

test("the updater-e2e feature is never on by default", () => {
  const toml = readFileSync(join(here, "..", "..", "app", "src-tauri", "Cargo.toml"), "utf8");
  const features = toml.slice(toml.indexOf("[features]")).split(/\n\[/)[0];
  assert.match(features, /^updater-e2e = \[\]$/m);
  assert.doesNotMatch(features.match(/^default\s*=.*$/m)?.[0] ?? "", /updater-e2e/);
});

test("build-warnings: a new cargo, rustc or Tauri warning fails; main's do not", async () => {
  const { warnings, unexpected, allowed } = await import("../build-warnings.mjs");
  const log = [
    "\x1b[1m\x1b[33mwarning\x1b[0m\x1b[1m: unused variable: `x`\x1b[0m",
    "warning[E0599]: something odd",
    "warning: `easylauncher` (lib) generated 1 warning",
    "     Warn Signing with an ad-hoc identity",
    "   Compiling easylauncher v1.0.0",
    "npm warn deprecated whatwg-encoding@3.1.1",
    "(!) Some chunks are larger than 500 kB after minification. Consider:",
  ].join("\n");
  assert.deepEqual(warnings(log), ["unused variable: `x`", "something odd", "Signing with an ad-hoc identity", "deprecated whatwg-encoding@3.1.1", "Some chunks are larger than 500 kB after minification. Consider:"]);
  assert.deepEqual(unexpected(log, allowed("# main\nsomething odd\n")), ["unused variable: `x`", "Signing with an ad-hoc identity", "deprecated whatwg-encoding@3.1.1", "Some chunks are larger than 500 kB after minification. Consider:"]);
  assert.deepEqual(unexpected("   Finished `release` profile\n", []), []);
});

test("check-minos: every slice needs a deployment target of at most the maximum", async () => {
  const { spawnSync } = await import("node:child_process");
  const { chmodSync } = await import("node:fs");
  const script = fileURLToPath(new URL("../check-minos.sh", import.meta.url));
  // On Windows, prefer Git's Bash when present. The system bash.exe can be a WSL launcher.
  const windows = process.platform === "win32";
  const git = windows && spawnSync("git", ["--exec-path"], { encoding: "utf8" });
  const gitBash = git && git.status === 0 && join(git.stdout.trim(), "..", "..", "..", "bin", "bash.exe");
  const bash = gitBash && existsSync(gitBash) ? gitBash : "bash";
  // Fake lipo/vtool: the slices and their load commands come from the environment.
  const run = (archs, builds, max = "11.0") => {
    const bin = mkdtempSync(join(tmpdir(), "minos-"));
    writeFileSync(join(bin, "lipo"), `#!/usr/bin/env bash\necho "${archs}"\n`);
    writeFileSync(join(bin, "vtool"), `#!/usr/bin/env bash\ncat "$(dirname "$0")/$2.txt"\n`); // vtool -arch <a> -show-build <bin>
    for (const [a, out] of Object.entries(builds)) writeFileSync(join(bin, `${a}.txt`), `${out}\n`);
    for (const f of ["lipo", "vtool"]) chmodSync(join(bin, f), 0o755);
    // Let Bash convert the fixture directory to its own PATH format before invoking the checker.
    const args = [bin, script, "app", max].map((arg) => windows ? arg.replaceAll("\\", "/") : arg);
    return spawnSync(bash, ["-c", 'fixtures=$(cd -- "$1" && pwd) || exit; shift; PATH="$fixtures:$PATH" exec bash "$@"', "check-minos", ...args], { encoding: "utf8" });
  };
  const build = (v) => `Load command 10\n      cmd LC_BUILD_VERSION\n    minos ${v}\n      sdk 15.0\n     tool LD\n  version 1100.0`;
  const legacy = (v) => `Load command 9\n      cmd LC_VERSION_MIN_MACOSX\n  version ${v}\n      sdk 15.0`;
  const supported = run("x86_64 arm64", { x86_64: legacy("10.15"), arm64: build("11.0") });
  assert.equal(supported.status, 0, supported.error?.message ?? (supported.stderr || supported.stdout));
  assert.equal(run("x86_64 arm64", { x86_64: build("10.13"), arm64: build("11.0") }).status, 0);
  const newer = run("x86_64 arm64", { x86_64: build("10.15"), arm64: build("12.0") });
  assert.equal(newer.status, 1);
  assert.match(newer.stderr, /arm64\): needs macOS 12\.0/);
  const none = run("x86_64 arm64", { x86_64: build("10.15"), arm64: "Load command 10\n      cmd LC_SOURCE_VERSION" });
  assert.equal(none.status, 1);
  assert.match(none.stderr, /arm64\): no deployment target/);
  assert.equal(run("x86_64", { x86_64: build("11.0.1") }).status, 1);
});

test("e2e scripts never negate a check with !, which set -e ignores", () => {
  for (const f of ["updater-mac.sh", "updater-windows.sh"]) {
    const text = readFileSync(fileURLToPath(new URL(`../e2e/${f}`, import.meta.url)), "utf8");
    const bad = text.split("\n").filter((l) => /^\s*!\s/.test(l));
    assert.deepEqual(bad, [], `${f}: a bare "! cmd" never fails the script under set -e`);
  }
});

// Any local process can read another's command line (ps), so the updater key's password never goes there.
export function passwordArgs(script) {
  return script.split("\n").filter((l) => /tauri\s+signer\b/.test(l) && /\s(-p|--password)(\s|=)/.test(l));
}

test("set-updater-key.sh never puts the key password on a command line", () => {
  const script = readFileSync(join(root, "scripts", "set-updater-key.sh"), "utf8");
  assert.deepEqual(passwordArgs(script), []);
  assert.match(script, /TAURI_SIGNING_PRIVATE_KEY_PASSWORD="\$pw" npx tauri signer sign/);
  assert.equal(passwordArgs('(cd app && npx tauri signer sign -f "$key" -p "$pw" "$probe/f")').length, 1);
  assert.equal(passwordArgs('npx tauri signer generate --ci --password "$pw" -w k').length, 1);
});

test("makensis warnings count too", async () => {
  const { warnings } = await import("../build-warnings.mjs");
  const log = "Processing script file: installer.nsi\n1 warning:\nwarning 6000: unknown variable/constant \"FOO\" detected, ignoring (installer.nsi:12)\n";
  assert.deepEqual(warnings(log), ['warning 6000: unknown variable/constant "FOO" detected, ignoring (installer.nsi:12)']);
});

test("the e2e build's next version handles prereleases", async () => {
  const { nextPatch } = await import("../next-patch.mjs");
  assert.equal(nextPatch("1.0.0"), "1.0.1");
  assert.equal(nextPatch("1.0.9"), "1.0.10");
  assert.equal(nextPatch("1.0.1-beta.1"), "1.0.2");
  assert.throws(() => nextPatch("1.0"), /not a version/);
  const wf = readFileSync(join(root, ".github", "workflows", "build.yml"), "utf8");
  assert.match(wf, /new=\$\(node \.\.\/scripts\/next-patch\.mjs "\$old"\)/);
  // The old inline split('.') made 1.0.NaN.1 from a prerelease.
  assert.doesNotMatch(wf, /split\('\.'\)/);
});

test("npm ci warnings count too", async () => {
  const { warnings } = await import("../build-warnings.mjs");
  const log = "added 300 packages in 4s\nnpm warn deprecated whatwg-encoding@3.1.1: Use @exodus/bytes instead\n";
  assert.deepEqual(warnings(log), ["deprecated whatwg-encoding@3.1.1: Use @exodus/bytes instead"]);
  const action = readFileSync(join(root, ".github", "actions", "build-app", "action.yml"), "utf8");
  assert.match(action, /npm ci 2>&1 \| tee "\$RUNNER_TEMP\/npm-ci\.log"/);
  assert.match(action, /build-warnings\.mjs "\$RUNNER_TEMP\/npm-ci\.log" "\$RUNNER_TEMP\/tauri-build\.log"/);
});

test("release-notes: only the exact version's section", () => {
  const log = "# Changelog\n\n## [1.0.1-beta.1]\n- beta dot\n\n## [1.0.1-beta-1] - 2026-12-01\n- beta dash\n\n## [1.0.0]\n- first\n";
  assert.equal(notes(log, "1.0.1-beta.1"), "- beta dot");
  assert.equal(notes(log, "1.0.1-beta-1"), "- beta dash");
  assert.equal(notes(log, "1.0.0"), "- first");
  assert.equal(notes(log, "1.0"), "");
  assert.ok(notes(readFileSync(join(root, "CHANGELOG.md"), "utf8"), check(root).version).length > 0);
});

test("Node's own warnings count too, whatever the process id", async () => {
  const { warnings } = await import("../build-warnings.mjs");
  const log = "(node:123) [DEP0040] DeprecationWarning: The `punycode` module is deprecated.\n(node:456) [DEP0040] DeprecationWarning: The `punycode` module is deprecated.\n(node:7) ExperimentalWarning: VM modules are experimental\n";
  assert.deepEqual(warnings(log), ["DeprecationWarning: The `punycode` module is deprecated.", "ExperimentalWarning: VM modules are experimental"]);
});
