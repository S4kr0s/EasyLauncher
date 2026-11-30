import { describe, expect, it, vi, afterEach } from "vitest";
import { render, cleanup, waitFor } from "@testing-library/svelte";

// The packaged app's launch: App mounts, wires the real updater (Tauri plugins mocked here) and,
// with automatic checks on, asks the feed once.
const check = vi.fn(async (_o?: unknown) => null);
vi.mock("@tauri-apps/plugin-updater", () => ({ check: (o?: unknown) => check(o) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
let autoUpdate = true;
vi.mock("../lib/api", () => ({
  api: {
    overview: async () => ({ hubs: [], projects: [] }),
    listAccounts: async () => ({ accounts: [], selected: null }),
    getSettings: async () => ({ hubs: [], defaultMemoryMb: 4096, msClientId: null, jvmArgs: [], autoUpdate }),
    updaterInfo: async () => ({ available: true, closesApp: false }),
  },
  onTask: async () => () => {},
  onTaskDone: async () => () => {},
}));

import App from "../App.svelte";

afterEach(() => {
  cleanup();
  check.mockClear();
});

describe("app launch", () => {
  it("checks for an update once when automatic checks are on", async () => {
    autoUpdate = true;
    render(App);
    await waitFor(() => expect(check).toHaveBeenCalledOnce());
  });

  it("does not check when they are off", async () => {
    autoUpdate = false;
    render(App);
    await new Promise((r) => setTimeout(r, 50));
    expect(check).not.toHaveBeenCalled();
  });
});
