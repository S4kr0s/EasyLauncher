import { describe, expect, it, vi, beforeEach } from "vitest";
import { deps, fakeUpdate } from "./fakes";
import { Updater, DOWNLOAD_TIMEOUT_MS, type DownloadEvent } from "../lib/updater.svelte";
import { setLocale } from "../lib/i18n";

beforeEach(() => setLocale("en-US"));

describe("Updater", () => {
  it("without updater config never checks", async () => {
    const d = deps({ available: false });
    const u = new Updater(d);
    await u.check();
    await u.check(true);
    expect(u.state.kind).toBe("unavailable");
    expect(d.check).not.toHaveBeenCalled();
  });

  it("reports no update", async () => {
    const u = new Updater(deps());
    await u.check();
    expect(u.state).toEqual({ kind: "none" });
    expect(u.banner).toBe(false);
  });

  it("a failed start-up check stays quiet, a manual one shows the error", async () => {
    const d = deps({ check: vi.fn(async () => Promise.reject(new Error("offline"))) });
    const u = new Updater(d);
    await u.check(true);
    expect(u.state.kind).toBe("idle");
    await u.check();
    expect(u.state).toMatchObject({ kind: "error", retry: "check", message: "Can't reach the update server. Check your internet and try again." });
  });

  it("offline, the plugin's request error becomes a plain message without the URL", async () => {
    const err = "error sending request for url (https://github.com/S4kr0s/EasyLauncher/releases/latest/download/latest.json)";
    const d = deps({ check: vi.fn(async () => Promise.reject(err)) });
    const u = new Updater(d);
    await u.check();
    expect(u.state).toMatchObject({ kind: "error", message: "Can't reach the update server. Check your internet and try again." });
    expect(JSON.stringify(u.state)).not.toMatch(/https?:/);
    setLocale("de-DE");
    await u.check();
    expect(u.state).toMatchObject({ message: "Der Update-Server ist nicht erreichbar. Prüf deine Internetverbindung und versuch es noch mal." });
    // Other errors (a refused signature) keep their text.
    const sig = deps({ check: vi.fn(async () => Promise.reject(new Error("The signature verification failed"))) });
    const v = new Updater(sig);
    await v.check();
    expect(v.state).toMatchObject({ message: "Error: The signature verification failed" });
  });

  it("a download that stalls times out, frees the app and offers a retry", async () => {
    const update = fakeUpdate("1.0.1", [{ event: "Started", data: { contentLength: 1000 } }], "operation timed out");
    const d = deps({ check: vi.fn(async () => update) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(update.downloadAndInstall).toHaveBeenCalledWith(expect.any(Function), { timeout: DOWNLOAD_TIMEOUT_MS });
    expect(DOWNLOAD_TIMEOUT_MS).toBeGreaterThan(0);
    expect(d.end).toHaveBeenCalled();
    expect(u.state).toMatchObject({ kind: "error", retry: "install" });
  });

  it("finds, downloads with progress, installs and restarts", async () => {
    const update = fakeUpdate("1.0.1", [
      { event: "Started", data: { contentLength: 1000 } },
      { event: "Progress", data: { chunkLength: 400 } },
      { event: "Progress", data: { chunkLength: 600 } },
    ]);
    const seen: unknown[] = [];
    const d = deps({ check: vi.fn(async () => update) });
    const u = new Updater(d);
    await u.check(true);
    expect(u.state).toEqual({ kind: "available", version: "1.0.1", notes: "Faster installs." });
    expect(u.banner).toBe(true);
    u.dismissed = true;
    expect(u.banner).toBe(false);

    (update.downloadAndInstall as ReturnType<typeof vi.fn>).mockImplementationOnce(async (cb: (e: DownloadEvent) => void) => {
      cb({ event: "Started", data: { contentLength: 1000 } });
      seen.push(structuredClone($state.snapshot(u.state)));
      cb({ event: "Progress", data: { chunkLength: 400 } });
      seen.push(structuredClone($state.snapshot(u.state)));
      cb({ event: "Finished" });
      seen.push(structuredClone($state.snapshot(u.state)));
    });
    await u.install();
    expect(d.begin).toHaveBeenCalledOnce();
    expect(seen).toEqual([
      { kind: "downloading", version: "1.0.1", notes: "Faster installs.", done: 0, total: 1000 },
      { kind: "downloading", version: "1.0.1", notes: "Faster installs.", done: 400, total: 1000 },
      { kind: "installing", version: "1.0.1" },
    ]);
    expect(u.state).toEqual({ kind: "restarting", version: "1.0.1" });
    expect(d.relaunch).toHaveBeenCalledOnce();
    expect(d.end).not.toHaveBeenCalled();
  });

  it("refuses while a game runs, in the user's language", async () => {
    setLocale("de-DE");
    const update = fakeUpdate();
    const d = deps({
      check: vi.fn(async () => update),
      begin: vi.fn(async () => Promise.reject("Close the game and wait for installs to finish, then update.")),
    });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state).toMatchObject({ kind: "error", retry: "install" });
    expect((u.state as { message: string }).message).toMatch(/^Schließ das Spiel/);
    expect(update.downloadAndInstall).not.toHaveBeenCalled();
  });

  it("a failed download releases the guard and can be retried", async () => {
    const update = fakeUpdate("1.0.1", [], "signature mismatch");
    const d = deps({ check: vi.fn(async () => update) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state).toMatchObject({ kind: "error", retry: "install", message: "Error: signature mismatch" });
    expect(d.end).toHaveBeenCalledOnce();
    expect(d.relaunch).not.toHaveBeenCalled();

    (update.downloadAndInstall as ReturnType<typeof vi.fn>).mockResolvedValueOnce(undefined);
    await u.retry();
    expect(u.state.kind).toBe("restarting");
    expect(d.begin).toHaveBeenCalledTimes(2);
  });

  it("Try again after a failed install asks the feed again and only offers a different release", async () => {
    const withdrawn = fakeUpdate("1.0.1", [], "404 Not Found");
    const replacement = fakeUpdate("1.0.2");
    const d = deps({ check: vi.fn(async () => withdrawn) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state).toMatchObject({ kind: "error", retry: "install" });

    (d.check as ReturnType<typeof vi.fn>).mockResolvedValueOnce(replacement);
    await u.retry();
    expect(d.check).toHaveBeenCalledTimes(2);
    expect(withdrawn.downloadAndInstall).toHaveBeenCalledOnce();
    // 1.0.2 is new to the user: shown with its notes, installed only on their click.
    expect(replacement.downloadAndInstall).not.toHaveBeenCalled();
    expect(u.state).toEqual({ kind: "available", version: "1.0.2", notes: "Faster installs." });
    await u.install();
    expect(replacement.downloadAndInstall).toHaveBeenCalledOnce();
    expect(u.state.kind).toBe("restarting");

    // Withdrawn and nothing newer: Try again ends at "latest version", not another install.
    const gone = deps({ check: vi.fn(async () => withdrawn) });
    const v = new Updater(gone);
    await v.check();
    await v.install();
    (gone.check as ReturnType<typeof vi.fn>).mockResolvedValueOnce(null);
    await v.retry();
    expect(v.state).toEqual({ kind: "none" });
  });

  it("a second Install click while the first is starting does nothing", async () => {
    let release!: () => void;
    const update = fakeUpdate();
    const d = deps({ check: vi.fn(async () => update), begin: vi.fn(() => new Promise<void>((r) => (release = r))) });
    const u = new Updater(d);
    await u.check();
    const first = u.install();
    expect(u.state.kind).toBe("downloading");
    await u.install();
    release();
    await first;
    expect(d.begin).toHaveBeenCalledOnce();
    expect(update.downloadAndInstall).toHaveBeenCalledOnce();
    expect(u.state.kind).toBe("restarting");
  });

  it("a failed restart frees the app and offers to restart again", async () => {
    const update = fakeUpdate();
    const d = deps({ check: vi.fn(async () => update), relaunch: vi.fn(async () => Promise.reject(new Error("restart unavailable"))) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state).toEqual({ kind: "installed", version: "1.0.1" });
    expect(d.end).toHaveBeenCalledOnce();
    (d.relaunch as ReturnType<typeof vi.fn>).mockResolvedValueOnce(undefined);
    await u.restart();
    expect(d.begin).toHaveBeenCalledTimes(2);
    expect(d.relaunch).toHaveBeenCalledTimes(2);
    expect(u.state.kind).toBe("restarting");
  });

  it("a second Restart now click while the first is starting does nothing", async () => {
    let release!: () => void;
    const d = deps({ check: vi.fn(async () => fakeUpdate()), relaunch: vi.fn(async () => Promise.reject(new Error("no"))) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state.kind).toBe("installed");
    (d.begin as ReturnType<typeof vi.fn>).mockImplementationOnce(() => new Promise<void>((r) => (release = r)));
    (d.relaunch as ReturnType<typeof vi.fn>).mockResolvedValueOnce(undefined);
    const first = u.restart();
    expect(u.state.kind).toBe("restarting");
    await u.restart();
    release();
    await first;
    expect(d.begin).toHaveBeenCalledTimes(2);
    expect(u.state.kind).toBe("restarting");
  });

  it("Restart now waits while a game or install runs", async () => {
    const d = deps({ check: vi.fn(async () => fakeUpdate()), relaunch: vi.fn(async () => Promise.reject(new Error("no"))) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    (d.begin as ReturnType<typeof vi.fn>).mockRejectedValueOnce("Close the game and wait for installs to finish, then update.");
    await u.restart();
    expect(d.relaunch).toHaveBeenCalledOnce();
    expect(u.state).toMatchObject({ kind: "installed", version: "1.0.1" });
    expect((u.state as { error?: string }).error).toBeTruthy();
  });

  it("a new check frees the handle of the update it replaces", async () => {
    const first = fakeUpdate("1.0.1");
    const second = fakeUpdate("1.0.2");
    const d = deps({ check: vi.fn(async () => first) });
    const u = new Updater(d);
    await u.check();
    (d.check as ReturnType<typeof vi.fn>).mockResolvedValueOnce(second).mockResolvedValueOnce(null);
    await u.check();
    expect(first.close).toHaveBeenCalledOnce();
    expect(second.close).not.toHaveBeenCalled();
    expect(u.state).toMatchObject({ kind: "available", version: "1.0.2" });
    await u.check();
    expect(second.close).toHaveBeenCalledOnce();
    expect(u.state).toEqual({ kind: "none" });
  });

  it("ignores a second check while one runs", async () => {
    let resolve!: (v: null) => void;
    const d = deps({ check: vi.fn(() => new Promise<null>((r) => (resolve = r))) });
    const u = new Updater(d);
    const first = u.check();
    await u.check();
    expect(d.check).toHaveBeenCalledOnce();
    resolve(null);
    await first;
    expect(u.state.kind).toBe("none");
  });
});
