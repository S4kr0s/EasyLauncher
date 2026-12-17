import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { api } from "./api";
import { Updater, CHECK_TIMEOUT_MS } from "./updater.svelte";

export async function createUpdater(): Promise<Updater> {
  const i = await api.updaterInfo().catch(() => ({ available: false, closesApp: false }));
  return new Updater({ ...i, check: () => check({ timeout: CHECK_TIMEOUT_MS }), begin: api.beginAppUpdate, end: api.endAppUpdate, relaunch });
}
