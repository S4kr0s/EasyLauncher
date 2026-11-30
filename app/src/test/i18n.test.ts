import { describe, expect, it, beforeEach } from "vitest";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { dictionaries, setLocale, stage, t, size, gb, num, message, type Key } from "../lib/i18n";

const root = join(__dirname, "..", "..", "..");
const params = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
const texts = (e: unknown) => (typeof e === "string" ? [e] : Object.values(e as object));

function files(dir: string, ext: RegExp): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? files(p, ext) : ext.test(f) ? [p] : [];
  });
}

describe("dictionaries", () => {
  it("German has every English key with the same placeholders and plural shape", () => {
    const { en, de } = dictionaries;
    expect(Object.keys(de).sort()).toEqual(Object.keys(en).sort());
    for (const k of Object.keys(en) as Key[]) {
      expect(typeof de[k], k).toBe(typeof en[k]);
      const enP = texts(en[k]).map(params);
      const deP = texts(de[k]).map(params);
      expect(deP, k).toEqual(enP);
    }
  });

  it("every key the UI uses exists", () => {
    const src = files(join(__dirname, ".."), /\.(svelte|ts)$/).filter((f) => !f.includes("/test/"));
    const used = new Set<string>();
    for (const f of src) for (const m of readFileSync(f, "utf8").matchAll(/\bt_?\("([\w.]+)"/g)) used.add(m[1]);
    expect(used.size).toBeGreaterThan(100);
    for (const k of used) expect(dictionaries.en, k).toHaveProperty([k]);
  });

  it("no visible English is left in component markup", () => {
    // Text nodes between tags that contain letters and are not {expressions}.
    for (const f of files(join(__dirname, ".."), /\.svelte$/)) {
      const markup = readFileSync(f, "utf8").replace(/<script[\s\S]*?<\/script>/, "").replace(/<style[\s\S]*?<\/style>/, "");
      const loose = [...markup.matchAll(/>([^<>{}]*[A-Za-z]{2}[^<>{}]*)</g)].map((m) => m[1].trim()).filter((s) => s && s !== "EasyLauncher" && s !== "sakros.de");
      expect(loose, f).toEqual([]);
      const attrs = [...markup.matchAll(/\b(?:title|placeholder|aria-label)="([^"{]*[A-Za-z][^"{]*)"/g)].map((m) => m[1]);
      expect(attrs.filter((a) => !a.startsWith("https://") && !/^-XX/.test(a)), f).toEqual([]);
    }
  });
});

describe("core stage texts", () => {
  // Every stage(r, ...) call in the core, with sample values for format! arguments.
  const calls = files(join(root, "packages", "core", "src"), /\.rs$/).flatMap((f) =>
    [...readFileSync(f, "utf8").matchAll(/stage\(r, (?:format!\()?"([^"]+)"/g)].map((m) => m[1]),
  );
  const samples = calls.map((c) => c.replace("{}", "12").replace("{major}", "21").replace("{:?}", "Fabric").replace("{ver}", "0.16.10"));

  beforeEach(() => setLocale("de-DE"));

  it("finds the stage calls", () => expect(calls.length).toBeGreaterThanOrEqual(13));

  it("translates every one into German", () => {
    for (const s of samples) {
      expect(s).not.toMatch(/\{/);
      expect(stage(s), s).not.toBe(s);
    }
  });

  it("keeps values", () => {
    expect(stage("Downloading 12 files")).toBe("12 Dateien werden geladen");
    expect(stage("Downloading 1 files")).toBe("1 Datei wird geladen");
    expect(stage("Installing Java 21")).toBe("Java 21 wird installiert");
    expect(stage("Downloading NeoForge 21.1.77")).toBe("NeoForge 21.1.77 wird geladen");
    expect(stage("Something new")).toBe("Something new");
  });
});

describe("language and formatting", () => {
  it("follows the system language", () => {
    setLocale("de-AT");
    expect(t("project.play")).toBe("Spielen");
    setLocale("en-GB");
    expect(t("project.play")).toBe("Play");
    setLocale("ja-JP");
    expect(t("project.play")).toBe("Play");
    setLocale("not a locale!!");
    expect(t("project.play")).toBe("Play");
  });

  it("plurals", () => {
    setLocale("en-US");
    expect(t("project.updateReady", { n: 1 })).toMatch(/^Update ready: 1 file changes/);
    expect(t("project.updateReady", { n: 3 })).toMatch(/^Update ready: 3 files change/);
    setLocale("de-DE");
    expect(t("downloads.title", { n: 1 })).toBe("1 Datei zum Herunterladen");
  });

  it("numbers follow the regional format when it differs from the language", () => {
    setLocale("en-US", "de-DE");
    expect(t("project.play")).toBe("Play");
    expect(gb(4096)).toBe("4,0");
    setLocale("de-DE", "en-US");
    expect(t("project.play")).toBe("Spielen");
    expect(gb(4096)).toBe("4.0");
    setLocale("en-US", "not a locale!!");
    expect(gb(4096)).toBe("4.0");
    setLocale("en-US", null);
    expect(gb(4096)).toBe("4.0");
    // The user's own symbols (Windows Additional settings, macOS Number format) win over the format locale's.
    setLocale("en-US", "en-US", { decimal: ",", group: "." });
    expect(gb(4096)).toBe("4,0");
    expect(num(1234567)).toBe("1.234.567");
    // Windows digit grouping off: no group separator at all.
    setLocale("en-US", "en-US", { decimal: ".", group: "" });
    expect(num(1234)).toBe("1234");
    setLocale("en-US", "en-US", null);
    expect(num(1234.5, 1)).toBe("1,234.5");
  });

  it("numbers use the locale's separators", () => {
    setLocale("de-DE");
    expect(gb(4096)).toBe("4,0");
    expect(size(2_500_000_000)).toBe("2,5 GB");
    expect(size(1_234_000_000_000)).toBe("1.234,0 GB");
    setLocale("fr-FR");
    expect(gb(6144)).toBe("6,0");
    expect(num(12345)).toMatch(/^12\s345$/);
    setLocale("ja-JP");
    expect(gb(6144)).toBe("6.0");
    expect(size(12_000_000)).toBe("12 MB");
    setLocale("en-US");
    expect(size(1)).toBe("1 MB");
  });

  it("translates the app's own busy messages", () => {
    setLocale("de-DE");
    expect(message("Error: Close the game and wait for installs to finish, then update.")).toMatch(/^Schließ das Spiel/);
    expect(message("network down")).toBe("network down");
  });
});
