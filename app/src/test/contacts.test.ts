import { describe, expect, it } from "vitest";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { CONTACTS } from "../lib/contacts";

const root = join(__dirname, "..", "..", "..");
// Not connections: the Xbox token's audience name, and About's links (opened in the browser on a click).
const NOT_CONTACTS = new Set(["auth.xboxlive.com", "sakros.de", "github.com/S4kr0s"]);

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    if (f === "test" || f === "node_modules") return [];
    return statSync(p).isDirectory() ? files(p) : /\.(rs|ts|svelte)$/.test(f) ? [p] : [];
  });
}

const sources = ["packages/core/src", "cli/src", "app/src-tauri/src", "app/src"].flatMap((d) => files(join(root, d)));
const hosts = new Set(
  sources
    .filter((f) => !f.endsWith("contacts.ts") && !f.endsWith("about.ts"))
    .flatMap((f) => [...readFileSync(f, "utf8").matchAll(/https?:\/\/([a-z0-9.-]+\.[a-z]{2,})/gi)].map((m) => m[1].toLowerCase()))
    .filter((h) => !NOT_CONTACTS.has(h)),
);

describe("network contacts", () => {
  it("every host in the source is listed", () => {
    expect(hosts.size).toBeGreaterThan(10);
    const listed = new Set(CONTACTS.map((c) => c.host));
    expect([...hosts].filter((h) => !listed.has(h))).toEqual([]);
  });

  it("the library hosts that loader profiles and Forge mirrors name at run time are listed", () => {
    const profiles = JSON.parse(readFileSync(join(__dirname, "fixtures", "loader-profile-hosts.json"), "utf8"));
    const runtime = [...profiles.fabric, ...profiles.quilt, ...profiles.forgeMirrors, ...profiles.forgeInstaller].map((u: string) => new URL(u).host);
    expect(runtime).toContain("maven.creeperhost.net");
    expect(runtime).toContain("maven.quiltmc.org");
    expect(runtime).toContain("sessionserver.mojang.com");
    const listed = new Set(CONTACTS.map((c) => c.host));
    expect(runtime.filter((h) => !listed.has(h))).toEqual([]);
  });

  it("README and About name the WebView2 download of the Windows installer", () => {
    const conf = JSON.parse(readFileSync(join(root, "app", "src-tauri", "tauri.conf.json"), "utf8"));
    const mode = conf.bundle?.windows?.webviewInstallMode?.type ?? "downloadBootstrapper";
    const readme = readFileSync(join(root, "README.md"), "utf8");
    if (["downloadBootstrapper", "embedBootstrapper"].includes(mode)) {
      const privacy = readme.slice(readme.indexOf("## Privacy"));
      expect(privacy).toContain("`go.microsoft.com`");
      expect(privacy).toContain("`msedge.sf.dl.delivery.mp.microsoft.com`");
      expect(privacy).toContain("`msedge.api.cdp.microsoft.com`");
      const listed = CONTACTS.map((c) => c.host);
      expect(listed).toContain("go.microsoft.com");
      expect(listed).toContain("msedge.sf.dl.delivery.mp.microsoft.com");
      expect(listed).toContain("msedge.api.cdp.microsoft.com");
    }
  });

  it("the updater endpoint's host is listed", () => {
    const wf = readFileSync(join(root, "scripts", "tauri-overlay.mjs"), "utf8");
    const endpoint = wf.match(/https:\/\/([a-z0-9.-]+)\/S4kr0s\/EasyLauncher\/releases/)?.[1];
    expect(endpoint).toBe("github.com");
    expect(CONTACTS.map((c) => c.host)).toContain(endpoint);
  });

  it("README's privacy section names every listed host", () => {
    const readme = readFileSync(join(root, "README.md"), "utf8");
    const privacy = readme.slice(readme.indexOf("## Privacy"));
    expect(privacy.length).toBeGreaterThan(100);
    expect(CONTACTS.map((c) => c.host).filter((h) => !privacy.includes(`\`${h}\``))).toEqual([]);
  });
});
