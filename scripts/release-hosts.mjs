// Follows a GitHub release download the way the updater does and checks that every host
// on the way (the release page and its redirect targets) is in app/src/lib/contacts.ts,
// which contacts.test.ts keeps equal to README's privacy section.
//   node scripts/release-hosts.mjs <release asset URL>   (a /releases/latest/download/… URL, like the feed's)
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

export function contactHosts(text = readFileSync(join(root, "app", "src", "lib", "contacts.ts"), "utf8")) {
  return new Set([...text.matchAll(/host: "([^"]+)"/g)].map((m) => m[1]));
}

/** The hosts a download passes through, in order, following up to 10 redirects. */
export async function downloadHosts(url, fetchImpl = fetch) {
  const hosts = [];
  for (let i = 0; i < 10; i++) {
    hosts.push(new URL(url).host);
    const res = await fetchImpl(url, { method: "HEAD", redirect: "manual" });
    const next = res.status >= 300 && res.status < 400 ? res.headers.get("location") : null;
    if (!next) {
      if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
      return hosts;
    }
    url = new URL(next, url).href;
  }
  throw new Error("more than 10 redirects");
}

export async function unlisted(url, fetchImpl = fetch, listed = contactHosts()) {
  return (await downloadHosts(url, fetchImpl)).filter((h) => !listed.has(h));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const url = process.argv[2];
  const missing = await unlisted(url);
  if (missing.length) {
    console.error(`release downloads reach hosts missing from contacts.ts and README Privacy: ${missing.join(", ")}`);
    process.exit(1);
  }
  console.log(`ok: every host of ${new URL(url).host} downloads is listed`);
}
