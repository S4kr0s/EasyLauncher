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

  it("unchecking automatic checks saves it; the next launch skips the check, a manual one still works", async () => {
    const saved = { autoUpdate: true };
    // Like SettingsModal: the change handler saves what the checkbox now says.
    const onAutoChange = vi.fn(() => (saved.autoUpdate = (screen.getByRole("checkbox") as HTMLInputElement).checked));
    render(UpdatesSection, { updater: new Updater(deps()), auto: true, onAutoChange });
    const box = screen.getByRole("checkbox") as HTMLInputElement;
    expect(box.checked).toBe(true);
    await fireEvent.click(box);
    expect(onAutoChange).toHaveBeenCalledOnce();
    expect(saved.autoUpdate).toBe(false);

    // Next launch with the saved settings.
    cleanup();
    const d = deps();
    const next = new Updater(d);
    await next.startup(async () => saved);
    expect(d.check).not.toHaveBeenCalled();
    render(UpdatesSection, { updater: next, auto: saved.autoUpdate });
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(d.check).toHaveBeenCalledOnce();

    // With it on, the launch checks quietly; unreadable settings do not check.
    const on = deps();
    await new Updater(on).startup(async () => ({ autoUpdate: true }));
    expect(on.check).toHaveBeenCalledOnce();
    const broken = deps();
    await new Updater(broken).startup(async () => Promise.reject(new Error("no file")));
    expect(broken.check).not.toHaveBeenCalled();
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
    expect(screen.getByText("The update didn't work: Error: offline")).toBeTruthy();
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
