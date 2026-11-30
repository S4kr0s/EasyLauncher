#!/usr/bin/env node
// Guards the release secrets: only jobs that run for v* tags, inside the
// protected `release` environment, may read secrets or use that environment.
//
//   node scripts/check-workflows.mjs [workflow dir]   (default .github/workflows)
import { readdirSync, readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const { parse } = createRequire(join(here, "..", "app", "package.json"))("yaml");

export const TAG_CONDITION = "startsWith(github.ref, 'refs/tags/v')";
const RELEASE_FILE = "build.yml";

const strip = (s) => String(s ?? "").replace(/^\s*\$\{\{\s*/, "").replace(/\s*\}\}\s*$/, "").trim();

/** Splits `a && b && c` at the top level (outside parentheses and quotes). */
function conjuncts(expr) {
  const out = [];
  let depth = 0, quote = false, start = 0;
  for (let i = 0; i < expr.length; i++) {
    const c = expr[i];
    if (c === "'") quote = !quote;
    else if (!quote && c === "(") depth++;
    else if (!quote && c === ")") depth--;
    else if (!quote && depth === 0 && expr.startsWith("&&", i)) {
      out.push(expr.slice(start, i).trim());
      start = i + 2;
      i++;
    }
  }
  out.push(expr.slice(start).trim());
  return out;
}

/** The job runs only for refs/tags/v*: a top-level `&&` with the exact tag check and no `||` or `!` anywhere. */
export function tagOnly(cond) {
  const e = strip(cond);
  if (!e || /\|\||!(?!=)|always\(\)/.test(e)) return false;
  return conjuncts(e).some((c) => c === TAG_CONDITION || c === `(${TAG_CONDITION})`);
}

/** Evaluates the tag check for a sample ref (the other conjuncts are assumed true). */
export function allows(cond, ref) {
  return tagOnly(cond) && ref.startsWith("refs/tags/v");
}

/** The bodies of every ${{ … }} in text. Like the Actions parser, a }} inside a '…' string
 * (with '' as the escaped quote) does not end the expression; an unclosed one runs to the end. */
export function expressions(text) {
  const out = [];
  let i = text.indexOf("${{");
  while (i !== -1) {
    let j = i + 3;
    let quoted = false;
    for (; j < text.length; j++) {
      const c = text[j];
      if (quoted) {
        if (c === "'") {
          if (text[j + 1] === "'") j++;
          else quoted = false;
        }
      } else if (c === "'") quoted = true;
      else if (c === "}" && text[j + 1] === "}") break;
    }
    out.push(text.slice(i + 3, j));
    i = text.indexOf("${{", j + 2);
  }
  return out;
}

function usesSecrets(job) {
  // JSON text: whitespace inside an expression shows up as spaces or as \t \n \r escapes.
  const text = JSON.stringify(job);
  if (/\bsecrets: *inherit|"secrets":"inherit"/.test(text)) return true;
  // Any use of the secrets context inside ${{ }} counts (secrets.X, secrets['X'], toJson (secrets),
  // format('{0}', secrets) …), whatever the spacing or case; only secrets.GITHUB_TOKEN is allowed.
  for (const raw of expressions(text)) {
    const expr = raw.replace(/\\[tnr]/g, " ").replace(/\bsecrets\s*\.\s*GITHUB_TOKEN\b/gi, "");
    if (/\bsecrets\b/i.test(expr)) return true;
  }
  return false;
}

// GitHub matches environment names case-insensitively: "Release" is the protected "release".
const envName = (job) => {
  const n = typeof job.environment === "string" ? job.environment : job.environment?.name;
  return typeof n === "string" ? n.trim().toLowerCase() : n;
};

export function checkWorkflows(dir) {
  const problems = [];
  const files = readdirSync(dir).filter((f) => /\.ya?ml$/.test(f));
  for (const f of files) {
    const wf = parse(readFileSync(join(dir, f), "utf8"));
    if (wf.env && usesSecrets({ env: wf.env })) problems.push(`${f}: workflow-level env reads secrets`);
    for (const [id, job] of Object.entries(wf.jobs ?? {})) {
      const env = envName(job);
      const secret = usesSecrets(job);
      // Fail closed: any expression anywhere in the name, even between literal characters.
      if (env !== undefined && (typeof env !== "string" || env.includes("${{"))) problems.push(`${f}: job ${id} computes its environment name`);
      if (env === "release" && f !== RELEASE_FILE) problems.push(`${f}: job ${id} uses the release environment; only ${RELEASE_FILE} may`);
      if (secret && env !== "release") problems.push(`${f}: job ${id} reads secrets outside the release environment`);
      // ref_name is ambiguous (a branch can be named v1.0.0); conditions must use github.ref.
      if ((secret || env === "release") && /ref_name/.test(String(job.if ?? ""))) problems.push(`${f}: job ${id} tests github.ref_name; use ${TAG_CONDITION}`);
      if ((secret || env === "release") && !tagOnly(job.if)) problems.push(`${f}: job ${id} must run only for v* tags (if: ${TAG_CONDITION})`);
      if (job.uses && job.secrets) problems.push(`${f}: job ${id} passes secrets to a reusable workflow`);
    }
  }
  return problems;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dir = process.argv[2] ?? join(here, "..", ".github", "workflows");
  const problems = checkWorkflows(dir);
  if (problems.length) {
    for (const p of problems) console.error(`workflows: ${p}`);
    process.exit(1);
  }
  console.log("workflows: secrets and the release environment are used only by v* tag jobs");
}
