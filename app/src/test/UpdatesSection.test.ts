import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup } from "@testing-library/svelte";
import { tick } from "svelte";
import UpdatesSection from "../UpdatesSection.svelte";
import { Updater, type DownloadEvent } from "../lib/updater.svelte";
import { info } from "../lib/about";
import { setLocale } from "../lib/i18n";
import { deps, fakeUpdate } from "./fakes";

beforeEach(() => {
  info.version = "1.0.0";
  setLocale("en-US");
});

afterEach(cleanup);

describe("Settings › Updates", () => {
  it("says so when the build has no updater", () => {
    const d = deps({ available: false });
    render(UpdatesSection, { updater: new Updater(d) });
    expect(screen.getByText(/Updates are not available in this build/)).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(d.check).not.toHaveBeenCalled();
  });

  it("Install is disabled with a hint while a game or install runs", async () => {
    const d = deps({ check: vi.fn(async () => fakeUpdate("1.0.1")) });
    const u = new Updater(d);
    await u.check();
    const r = render(UpdatesSection, { updater: u, busy: true });
    const install = screen.getByRole("button", { name: "Install and restart" }) as HTMLButtonElement;
    expect(install.disabled).toBe(true);
    expect(screen.getByText("Close the game and wait for installs to finish, then update.")).toBeTruthy();
    await fireEvent.click(install);
    expect(d.begin).not.toHaveBeenCalled();
    await r.rerender({ updater: u, busy: false });
    expect(install.disabled).toBe(false);
    expect(screen.queryByText(/Close the game/)).toBeNull();
  });

  it("after a failed install, a game running still leaves a manual check", async () => {
    const d = deps({ check: vi.fn(async () => fakeUpdate("1.0.1", [], "connection reset")) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state).toMatchObject({ kind: "error", retry: "install" });
    render(UpdatesSection, { updater: u, busy: true });
    (d.check as ReturnType<typeof vi.fn>).mockImplementationOnce(async () => fakeUpdate("1.0.2"));
    const check = screen.getByRole("button", { name: "Check for updates" }) as HTMLButtonElement;
    expect(check.disabled).toBe(false);
    await fireEvent.click(check);
    await tick();
    expect(d.check).toHaveBeenCalledTimes(2);
    expect(d.begin).toHaveBeenCalledOnce(); // only the failed install reserved the app
    expect(await screen.findByText(/1\.0\.2/)).toBeTruthy();
  });

  it("after a failed install, Try again waits with a hint while a game or install runs", async () => {
    const found = fakeUpdate("1.0.1", [], "connection reset");
    const d = deps({ check: vi.fn(async () => found) });
    const u = new Updater(d);
    await u.check();
    await u.install();
    expect(u.state).toMatchObject({ kind: "error", retry: "install" });
    const r = render(UpdatesSection, { updater: u, busy: true });
    const retry = screen.getByRole("button", { name: "Try again" }) as HTMLButtonElement;
    expect(retry.disabled).toBe(true);
    expect(screen.getByText("Close the game and wait for installs to finish, then update.")).toBeTruthy();
    await fireEvent.click(retry);
    expect(d.check).toHaveBeenCalledTimes(1);
    expect(found.downloadAndInstall).toHaveBeenCalledTimes(1);
    await r.rerender({ updater: u, busy: false });
    expect(retry.disabled).toBe(false);
    expect(screen.queryByText(/Close the game/)).toBeNull();
  });

  it("while a version is offered, Check for updates finds a newer one", async () => {
    const d = deps({ check: vi.fn(async () => fakeUpdate("1.0.1")) });
    const u = new Updater(d);
    await u.check();
    render(UpdatesSection, { updater: u });
    expect(screen.getByText(/1\.0\.1/)).toBeTruthy();
    (d.check as ReturnType<typeof vi.fn>).mockResolvedValueOnce(fakeUpdate("1.0.2"));
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await tick();
    expect(d.check).toHaveBeenCalledTimes(2);
    expect(screen.getByText(/1\.0\.2/)).toBeTruthy();
    expect(screen.queryByText(/1\.0\.1/)).toBeNull();
  });

  it("manual check with no update", async () => {
    const d = deps();
    render(UpdatesSection, { updater: new Updater(d) });
    expect(screen.getByText("You have version 1.0.0.")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await tick();
    expect(d.check).toHaveBeenCalledOnce();
    expect(screen.getByText("EasyLauncher 1.0.0 is the latest version.")).toBeTruthy();
  });

  it("shows version, notes and download progress, then restarts", async () => {
    let step!: (e: DownloadEvent) => void;
    let finish!: () => void;
    const update = fakeUpdate("1.0.1");
    update.downloadAndInstall = vi.fn(
      (cb) =>
        new Promise<void>((r) => {
          step = cb;
          finish = r;
        }),
    );
    const d = deps({ check: vi.fn(async () => update) });
    render(UpdatesSection, { updater: new Updater(d) });
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await tick();
    expect(screen.getByText("EasyLauncher 1.0.1 is available.")).toBeTruthy();
    expect(screen.getByText("Faster installs.")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    await tick();
    step({ event: "Started", data: { contentLength: 200 } });
    step({ event: "Progress", data: { chunkLength: 50 } });
    await tick();
    expect(screen.getByText("Downloading the update… 25 %")).toBeTruthy();
    step({ event: "Finished" });
    await tick();
    expect(screen.getByText("Installing…")).toBeTruthy();
    finish();
    await vi.waitFor(() => expect(screen.getByText("Restarting…")).toBeTruthy());
    expect(d.relaunch).toHaveBeenCalledOnce();
  });

  it("Windows warns that the app quits", async () => {
    const d = deps({ closesApp: true, check: vi.fn(async () => fakeUpdate()) });
    const u = new Updater(d);
    await u.check();
    render(UpdatesSection, { updater: u });
    expect(screen.getByRole("button", { name: "Install (EasyLauncher quits)" })).toBeTruthy();
  });

  it("a failure can be retried", async () => {
    const d = deps({ check: vi.fn(async () => Promise.reject(new Error("offline"))) });
    render(UpdatesSection, { updater: new Updater(d) });
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await tick();
    expect(screen.getByText("The update didn't work: Can't reach the update server. Check your internet and try again.")).toBeTruthy();
    (d.check as ReturnType<typeof vi.fn>).mockResolvedValueOnce(null);
    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await tick();
    expect(screen.getByText("EasyLauncher 1.0.0 is the latest version.")).toBeTruthy();
  });

  it("a failed restart says the update is installed and offers a restart", async () => {
    const d = deps({ check: vi.fn(async () => fakeUpdate()), relaunch: vi.fn(async () => Promise.reject(new Error("no"))) });
    const u = new Updater(d);
    render(UpdatesSection, { updater: u });
    await u.check();
    await u.install();
    await tick();
    expect(screen.getByText("Version 1.0.1 is installed. Quit and reopen EasyLauncher to use it.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Check for updates" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Restart now" }));
    expect(d.relaunch).toHaveBeenCalledTimes(2);
  });

  it("German", async () => {
    setLocale("de-DE");
    render(UpdatesSection, { updater: new Updater(deps()) });
    expect(screen.getByRole("checkbox", { name: "Automatisch nach Updates suchen" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Nach Updates suchen" })).toBeTruthy();
  });
});
