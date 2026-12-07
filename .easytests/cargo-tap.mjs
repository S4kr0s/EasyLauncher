import { spawnSync } from "node:child_process";
import { basename } from "node:path";

// Merge Cargo's harness labels (stderr) with libtest's case results (stdout).
const cargo = spawnSync("cargo test --workspace --locked --no-fail-fast --color never 2>&1", {
  shell: true,
  encoding: "utf8",
  maxBuffer: 16 * 1024 * 1024,
});

const output = cargo.stdout ?? "";
process.stderr.write(output);
if (cargo.error) console.error(cargo.error.message);

const cases = [];
let harness = "";
let reported = 0;
for (const line of output.split(/\r?\n/)) {
  const executable = /^\s*Running .* \((.+)\)$/.exec(line);
  if (executable) harness = basename(executable[1]).replace(/-[a-f0-9]+(?:\.exe)?$/, "");
  const doctests = /^\s*Doc-tests (\S+)$/.exec(line);
  if (doctests) harness = `${doctests[1]} doctests`;

  const result = /^test (.+) \.\.\. (ok|FAILED|ignored)(?:, (.*))?$/.exec(line);
  if (result) cases.push({ name: `${harness}: ${result[1]}`, status: result[2], reason: result[3] });

  const summary = /^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured;/.exec(line);
  if (summary) reported += summary.slice(1).reduce((sum, count) => sum + Number(count), 0);
}

console.log("TAP version 13");
for (const [index, { name, status, reason }] of cases.entries()) {
  const verdict = status === "FAILED" ? "not ok" : "ok";
  const directive = status === "ignored" ? ` # SKIP ${reason ?? "ignored by Rust"}` : "";
  console.log(`${verdict} ${index + 1} - ${name}${directive}`);
}
console.log(`1..${cases.length}`);

if (cases.length === 0 || cases.length !== reported) {
  console.error(`Incomplete Rust test report: captured ${cases.length} results, Cargo reported ${reported}.`);
  process.exitCode = 1;
} else {
  process.exitCode = cargo.status ?? 1;
}
