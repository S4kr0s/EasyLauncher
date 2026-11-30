import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/svelte";
import type { Settings } from "../lib/api";

// The backend's settings file, as get_settings / save_settings see it.
let stored: Settings;
vi.mock("../lib/api", () => ({
  api: {
    getSettings: vi.fn(async () => structuredClone(stored)),
    saveSettings: vi.fn(async (s: Settings) => void (stored = structuredClone(s))),
    removeHub: vi.fn(async (url: string) => void (stored = { ...stored, hubs: stored.hubs.filter((h) => h !== url) })),
  },
}));

import SettingsModal from "../SettingsModal.svelte";
import { api } from "../lib/api";
import { Updater } from "../lib/updater.svelte";
import { info } from "../lib/about";
import { setLocale } from "../lib/i18n";
import { deps } from "./fakes";

beforeEach(() => {
  info.version = "1.0.0";
  setLocale("en-US");
  stored = { hubs: [], defaultMemoryMb: 4096, msClientId: null, jvmArgs: [], autoUpdate: true };
});
afterEach(cleanup);

describe("Settings › automatic update checks", () => {
  it("unchecking saves it; the next launch skips the check, a manual one still works", async () => {
    render(SettingsModal, { hubs: [], updater: new Updater(deps()), onClose: () => {} });
    const box = (await screen.findByRole("checkbox")) as HTMLInputElement;
    expect(box.checked).toBe(true);
    await fireEvent.click(box);
    await waitFor(() => expect(stored.autoUpdate).toBe(false));
    expect(api.saveSettings).toHaveBeenCalled();
    cleanup();

    // Next launch, the way App.svelte starts the updater.
    const d = deps();
    const next = new Updater(d);
    await next.startup(api.getSettings);
    expect(d.check).not.toHaveBeenCalled();
    render(SettingsModal, { hubs: [], updater: next, onClose: () => {} });
    expect(((await screen.findByRole("checkbox")) as HTMLInputElement).checked).toBe(false);
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(d.check).toHaveBeenCalledOnce();
  });

  it("a save that fails shows the stored setting again and says so", async () => {
    vi.mocked(api.saveSettings).mockRejectedValueOnce(new Error("read-only folder"));
    render(SettingsModal, { hubs: [], updater: new Updater(deps()), onClose: () => {} });
    const box = (await screen.findByRole("checkbox")) as HTMLInputElement;
    await fireEvent.click(box);
    expect((await screen.findByRole("alert")).textContent).toContain("read-only folder");
    await waitFor(() => expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(true));
    expect(stored.autoUpdate).toBe(true);
  });

  it("unreadable settings still offer the manual update check", async () => {
    vi.mocked(api.getSettings).mockRejectedValueOnce(new Error("settings.json: expected value"));
    const d = deps();
    render(SettingsModal, { hubs: [], updater: new Updater(d), onClose: () => {} });
    expect((await screen.findByRole("alert")).textContent).toContain("expected value");
    expect(screen.queryByRole("checkbox")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(d.check).toHaveBeenCalledOnce();
  });

  it("flipping the switch while a hub is being removed keeps both changes", async () => {
    stored = { ...stored, hubs: ["https://a.example/hub.json"] };
    let release!: () => void;
    const gate = new Promise<void>((r) => (release = r));
    render(SettingsModal, { hubs: [], updater: new Updater(deps()), onClose: () => {} });
    await screen.findByRole("button", { name: "Remove hub" });
    // The removal is on disk; the settings reload after it is still on its way.
    vi.mocked(api.getSettings).mockImplementationOnce(async () => {
      await gate;
      return structuredClone(stored);
    });
    await fireEvent.click(screen.getByRole("button", { name: "Remove hub" }));
    await fireEvent.click(screen.getByRole("checkbox"));
    release();
    await waitFor(() => expect(stored.hubs).toEqual([]));
    await waitFor(() => expect(stored.autoUpdate).toBe(false));
    await new Promise((r) => setTimeout(r, 20));
    expect(stored).toMatchObject({ hubs: [], autoUpdate: false });
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
  });

  it("a failed save does not undo a switch flipped while it was running", async () => {
    let fail!: (e: Error) => void;
    vi.mocked(api.saveSettings).mockImplementationOnce(() => new Promise((_, reject) => (fail = reject)));
    render(SettingsModal, { hubs: [], updater: new Updater(deps()), onClose: () => {} });
    const slider = (await screen.findByRole("slider")) as HTMLInputElement;
    await fireEvent.input(slider, { target: { value: "8192" } });
    await fireEvent.change(slider);
    await fireEvent.click(screen.getByRole("checkbox"));
    fail(new Error("disk full"));
    await waitFor(() => expect(stored.autoUpdate).toBe(false));
    await new Promise((r) => setTimeout(r, 20));
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
    expect(stored.autoUpdate).toBe(false);
  });

  it("a switch flipped while a failed save re-reads the settings keeps its new value", async () => {
    vi.mocked(api.saveSettings).mockRejectedValueOnce(new Error("disk full"));
    render(SettingsModal, { hubs: [], updater: new Updater(deps()), onClose: () => {} });
    const slider = (await screen.findByRole("slider")) as HTMLInputElement;
    let release!: () => void;
    const gate = new Promise<void>((r) => (release = r));
    let reading = false;
    vi.mocked(api.getSettings).mockImplementationOnce(async () => {
      reading = true;
      await gate;
      return structuredClone(stored);
    });
    await fireEvent.input(slider, { target: { value: "8192" } });
    await fireEvent.change(slider);
    await waitFor(() => expect(reading).toBe(true)); // the recovery read is on its way
    await fireEvent.click(screen.getByRole("checkbox"));
    release();
    await waitFor(() => expect(stored.autoUpdate).toBe(false));
    await new Promise((r) => setTimeout(r, 20));
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
    expect(stored.autoUpdate).toBe(false);
  });

  it("with it on, the launch checks quietly; unreadable settings do not check", async () => {
    const on = deps();
    await new Updater(on).startup(api.getSettings);
    expect(on.check).toHaveBeenCalledOnce();
    const broken = deps();
    await new Updater(broken).startup(async () => Promise.reject(new Error("no file")));
    expect(broken.check).not.toHaveBeenCalled();
  });
});
