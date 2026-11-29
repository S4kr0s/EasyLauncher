import { describe, expect, it, vi } from "vitest";

const check = vi.fn(async (_opts?: { timeout?: number }) => null);
vi.mock("@tauri-apps/plugin-updater", () => ({ check: (o?: { timeout?: number }) => check(o) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
vi.mock("../lib/api", () => ({ api: { updaterInfo: async () => ({ available: true, closesApp: false }) } }));

import { createUpdater } from "../lib/shell";
import { CHECK_TIMEOUT_MS } from "../lib/updater.svelte";

describe("shell updater wiring", () => {
  it("the latest.json request has a time limit, so a stalled server ends in an error", async () => {
    const u = await createUpdater();
    await u.check();
    expect(check).toHaveBeenCalledWith({ timeout: CHECK_TIMEOUT_MS });
    expect(CHECK_TIMEOUT_MS).toBeGreaterThan(0);
  });
});
