import { vi } from "vitest";
import type { DownloadEvent, FoundUpdate, UpdaterDeps } from "../lib/updater.svelte";

export function fakeUpdate(version = "1.0.1", events: DownloadEvent[] = [], fail?: string): FoundUpdate {
  return {
    version,
    body: "  Faster installs.\n",
    downloadAndInstall: vi.fn(async (cb) => {
      for (const e of events) cb(e);
      if (fail) throw new Error(fail);
    }),
    close: vi.fn(async () => {}),
  };
}

export function deps(over: Partial<UpdaterDeps> = {}): UpdaterDeps {
  return {
    available: true,
    closesApp: false,
    check: vi.fn(async () => null),
    begin: vi.fn(async () => {}),
    end: vi.fn(async () => {}),
    relaunch: vi.fn(async () => {}),
    ...over,
  };
}

