import { describe, expect, it, vi } from "vitest";

let found: unknown = null;
const check = vi.fn(async (_opts?: { timeout?: number }) => found);
vi.mock("@tauri-apps/plugin-updater", () => ({ check: (o?: { timeout?: number }) => check(o) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
const beginAppUpdate = vi.fn(async () => {});
const endAppUpdate = vi.fn(async () => {});
vi.mock("../lib/api", () => ({
  api: {
    updaterInfo: async () => ({ available: true, closesApp: false }),
    beginAppUpdate: () => beginAppUpdate(),
    endAppUpdate: () => endAppUpdate(),
  },
}));

import { createUpdater } from "../lib/shell";
import { CHECK_TIMEOUT_MS } from "../lib/updater.svelte";
import { fakeUpdate } from "./fakes";

describe("shell updater wiring", () => {
  it("the latest.json request has a time limit, so a stalled server ends in an error", async () => {
    const u = await createUpdater();
    await u.check();
    expect(check).toHaveBeenCalledWith({ timeout: CHECK_TIMEOUT_MS });
    expect(CHECK_TIMEOUT_MS).toBeGreaterThan(0);
  });

  // The backend reservation keeps a game or an install from starting during the update.
  it("reserves the app in the backend before it installs, and releases it when the install fails", async () => {
    const u = await createUpdater();
    const update = fakeUpdate("1.0.1");
    let reservedFirst = false;
    (update.downloadAndInstall as ReturnType<typeof vi.fn>).mockImplementation(async () => {
      reservedFirst = beginAppUpdate.mock.calls.length === 1;
      throw new Error("disk full");
    });
    found = update;
    await u.check();
    expect(u.state.kind).toBe("available");
    await u.install();
    expect(beginAppUpdate).toHaveBeenCalledOnce();
    expect(reservedFirst).toBe(true);
    expect(endAppUpdate).toHaveBeenCalledOnce();
  });
});
