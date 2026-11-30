// node --test 'scripts/test/*.test.mjs'
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { checkWorkflows, tagOnly, allows, expressions, TAG_CONDITION } from "../check-workflows.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const T = TAG_CONDITION;

function problems(files) {
  const dir = mkdtempSync(join(tmpdir(), "wf-"));
  for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text);
  return checkWorkflows(dir);
}
const job = (lines) => `on: push\njobs:\n  j:\n    runs-on: ubuntu-latest\n${lines.map((l) => `    ${l}`).join("\n")}\n    steps:\n      - run: echo\n`;
const secretStep = `on: push\njobs:\n  j:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo "$K"\n        env:\n          K: \${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}\n`;

test("the repository's workflows pass", () => {
  assert.deepEqual(checkWorkflows(join(here, "..", "..", ".github", "workflows")), []);
});

test("a correct release job passes", () => {
  assert.deepEqual(problems({ "build.yml": job([`if: ${T}`, "environment: release", "env:", "  K: ${{ secrets.K }}"]) }), []);
});

test("secrets outside the release environment fail", () => {
  assert.match(problems({ "build.yml": secretStep }).join(), /reads secrets outside the release environment/);
  assert.match(problems({ "build.yml": job([`if: ${T}`, "env:", "  K: ${{ secrets['K'] }}"]) }).join(), /outside the release/);
  for (const e of ["toJSON(secrets)", "toJSON( secrets )", "toJSON(\tsecrets)", "toJson(secrets)", "TOJSON(secrets)", "toJson (secrets)", "toJson\t(secrets)", "secrets . K", "format('{0}', secrets)", "format('}}', secrets.K)", "format('it''s }}', secrets.K)"])
    assert.match(problems({ "build.yml": job([`if: ${T}`, `steps2: \${{ ${e} }}`]) }).join(), /outside the release/, e);
  assert.deepEqual(problems({ "build.yml": job([`if: ${T}`, "env:", "  G: ${{ secrets . GITHUB_TOKEN }}"]) }), []);
  assert.match(problems({ "build.yml": `on: push\nenv:\n  K: \${{ secrets.K }}\njobs: {}\n` }).join(), /workflow-level env reads secrets/);
});

test("expressions end at }} outside quoted strings only", () => {
  assert.deepEqual(expressions("a ${{ x }} b ${{ format('}}', y) }} c"), [" x ", " format('}}', y) "]);
  assert.deepEqual(expressions("${{ 'it''s }}' }}"), [" 'it''s }}' "]);
  assert.deepEqual(expressions("${{ open"), [" open"]);
});

test("the release environment without the tag condition fails", () => {
  assert.match(problems({ "build.yml": job(["environment: release"]) }).join(), /must run only for v\* tags/);
  assert.match(problems({ "build.yml": job(["if: github.event_name == 'push'", "environment: { name: release }"]) }).join(), /must run only for v\* tags/);
});

test("a condition that also lets a branch through fails", () => {
  const bypass = `${T} || github.ref == 'refs/heads/main'`;
  assert.match(problems({ "build.yml": job([`if: ${bypass}`, "environment: release"]) }).join(), /must run only for v\* tags/);
  for (const c of [bypass, `!(${T})`, `always() && ${T}`, `contains(github.ref, 'v') && (${T} || true)`, "startsWith(github.ref, 'refs/tags/')", "startsWith(github.ref, 'refs/heads/v')"])
    assert.equal(tagOnly(c), false, c);
  assert.equal(tagOnly(`\${{ ${T} }}`), true);
  // Exact: no extra terms, even ones that only narrow it.
  assert.equal(tagOnly(`(${T}) && github.event_name == 'push'`), false);
  assert.equal(tagOnly(`${T} && github.repository == 'S4kr0s/EasyLauncher'`), false);
  assert.match(problems({ "build.yml": job([`if: \${{ ${T} && github.repository == 'S4kr0s/EasyLauncher' }}`, "environment: release"]) }).join(), /must run only for v\* tags/);
});

test("sample refs: only v* tags are allowed", () => {
  assert.equal(allows(T, "refs/tags/v1.0.0"), true);
  for (const ref of ["refs/heads/main", "refs/heads/v1.0.0", "refs/pull/1/merge", "refs/tags/release-1"]) assert.equal(allows(T, ref), false, ref);
  assert.equal(allows(`${T} || true`, "refs/heads/main"), false);
});

test("github.ref_name, other workflows, computed names and reusable workflows fail", () => {
  assert.match(problems({ "build.yml": job(["if: startsWith(github.ref_name, 'v')", "environment: release"]) }).join(), /ref_name/);
  assert.match(problems({ "other.yml": job([`if: ${T}`, "environment: release"]) }).join(), /only build\.yml may/);
  assert.match(problems({ "other.yml": job([`if: ${T}`, "environment: Release"]) }).join(), /only build\.yml may/);
  assert.match(problems({ "other.yml": job([`if: ${T}`, "environment: { name: RELEASE }"]) }).join(), /only build\.yml may/);
  assert.match(problems({ "build.yml": job([`if: ${T}`, "environment: ${{ github.ref_name }}"]) }).join(), /computes its environment name/);
  assert.match(problems({ "build.yml": job([`if: ${T}`, "environment: rel${{ 'e' }}ase"]) }).join(), /computes its environment name/);
  assert.match(problems({ "build.yml": job([`if: ${T}`, "environment: { name: \"r${{ 'eleas' }}e\" }"]) }).join(), /computes its environment name/);
  assert.match(
    problems({ "build.yml": `on: push\njobs:\n  j:\n    if: ${T}\n    uses: ./.github/workflows/x.yml\n    secrets: inherit\n` }).join(),
    /passes secrets to a reusable workflow/,
  );
});

test("a release step must mark v*-* tags as prereleases", () => {
  const release = (w) => `on: push\njobs:\n  r:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: softprops/action-gh-release@v2\n${w}`;
  assert.match(problems({ "a.yml": release("        with:\n          files: x\n") }).join(), /prerelease/);
  assert.match(problems({ "a.yml": release("        with:\n          prerelease: false\n") }).join(), /prerelease/);
  assert.deepEqual(problems({ "a.yml": release("        with:\n          prerelease: ${{ contains(github.ref, '-') }}\n") }), []);
});

test("a piped run step needs shell: bash, so the pipe keeps the command's failure", () => {
  const step = (extra) => `on: push\njobs:\n  j:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo build 2>&1 | tee log\n${extra}`;
  assert.match(problems({ "a.yml": step("") }).join(), /pipefail/);
  assert.deepEqual(problems({ "a.yml": step("        shell: bash\n") }), []);
  assert.deepEqual(problems({ "a.yml": `on: push\njobs:\n  j:\n    runs-on: ubuntu-latest\n    steps:\n      - run: a || b\n` }), []);
});
