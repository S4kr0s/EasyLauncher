// The app updater as a small state machine. The plugin calls are injected so
// tests can drive every state without a Tauri shell.

import { message, t } from "./i18n";

// The plugin's network errors name the URL and the HTTP library; offline, say so plainly.
const OFFLINE = /error sending request|timed out|timeout|could not fetch a valid release json|dns error|connection (refused|reset|closed)|network|offline/i;
export const updateError = (e: unknown) => (OFFLINE.test(String(e)) ? t("updates.offline") : message(String(e)));

export type DownloadEvent =
  | { event: "Started"; data: { contentLength?: number } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

export type FoundUpdate = {
  version: string;
  body?: string;
  downloadAndInstall: (onEvent: (e: DownloadEvent) => void, options?: { timeout?: number }) => Promise<void>;
  /** Frees the plugin's native handle (the Tauri Update is a Resource). */
  close?: () => Promise<void>;
};

/** Longest a download may take: a server that stalls mid-file must not hold the app reserved forever. */
export const DOWNLOAD_TIMEOUT_MS = 15 * 60_000;
/** Longest the latest.json request may take, so a stalled server does not leave Settings in "Checking". */
export const CHECK_TIMEOUT_MS = 30_000;

export type UpdaterDeps = {
  /** False when this build has no updater config; nothing is ever requested then. */
  available: boolean;
  /** Windows: the installer closes the app itself. */
  closesApp: boolean;
  check: () => Promise<FoundUpdate | null>;
  /** Reserves the app (fails while a game or install runs). */
  begin: () => Promise<void>;
  end: () => Promise<void>;
  relaunch: () => Promise<void>;
};

export type UpdaterState =
  | { kind: "unavailable" }
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "none" }
  | { kind: "available"; version: string; notes: string }
  | { kind: "downloading"; version: string; notes: string; done: number; total: number | null }
  | { kind: "installing"; version: string }
  | { kind: "restarting"; version: string }
  | { kind: "error"; message: string; retry: "check" | "install" }
  /** Installed, but the automatic restart failed: the new version starts on the next launch. */
  | { kind: "installed"; version: string; error?: string };

export class Updater {
  state = $state<UpdaterState>({ kind: "idle" });
  /** The banner stays hidden after "Later" until the next start. */
  dismissed = $state(false);
  #found: FoundUpdate | null = null;
  #deps: UpdaterDeps;

  constructor(deps: UpdaterDeps) {
    this.#deps = deps;
    if (!deps.available) this.state = { kind: "unavailable" };
  }

  get closesApp() {
    return this.#deps.closesApp;
  }

  /** At launch: checks quietly only when the saved settings allow it (Settings › Updates). */
  async startup(load: () => Promise<{ autoUpdate: boolean } | null>) {
    const s = await load().catch(() => null);
    if (s?.autoUpdate) await this.check(true);
  }

  /** `quiet` is the start-up check: failures (offline) leave no error behind. */
  async check(quiet = false) {
    if (!this.#deps.available) return;
    if (["checking", "downloading", "installing", "restarting", "installed"].includes(this.state.kind)) return;
    this.state = { kind: "checking" };
    try {
      const u = await this.#deps.check();
      // A newer answer replaces the handle from the last check; free that one.
      const old = this.#found;
      this.#found = u;
      if (old && old !== u) await old.close?.().catch(() => {});
      this.state = u ? { kind: "available", version: u.version, notes: u.body?.trim() ?? "" } : { kind: "none" };
    } catch (e) {
      this.state = quiet ? { kind: "idle" } : { kind: "error", message: updateError(e), retry: "check" };
    }
  }

  async install() {
    const u = this.#found;
    if (!u || (this.state.kind !== "available" && !(this.state.kind === "error" && this.state.retry === "install"))) return;
    // Leave the clickable state before the first await, so a second click is a no-op.
    const notes = u.body?.trim() ?? "";
    this.state = { kind: "downloading", version: u.version, notes, done: 0, total: null };
    try {
      await this.#deps.begin();
    } catch (e) {
      this.state = { kind: "error", message: message(String(e)), retry: "install" };
      return;
    }
    try {
      await u.downloadAndInstall((e) => {
        const s = this.state;
        if (s.kind !== "downloading") return;
        if (e.event === "Started") this.state = { ...s, total: e.data.contentLength ?? null };
        else if (e.event === "Progress") this.state = { ...s, done: s.done + e.data.chunkLength };
        else this.state = { kind: "installing", version: u.version };
      }, { timeout: DOWNLOAD_TIMEOUT_MS });
    } catch (e) {
      await this.#deps.end().catch(() => {});
      this.state = { kind: "error", message: updateError(e), retry: "install" };
      return;
    }
    await this.#relaunch(u.version);
  }

  /** "Restart now" after a failed automatic restart: reserves the app again first, so no game or install is cut off. */
  async restart() {
    if (this.state.kind !== "installed") return;
    const { version } = this.state;
    // Leave the clickable state before the first await, so a second click is a no-op.
    this.state = { kind: "restarting", version };
    try {
      await this.#deps.begin();
    } catch (e) {
      this.state = { kind: "installed", version, error: message(String(e)) };
      return;
    }
    await this.#relaunch(version);
  }

  /** Relaunches into the installed version (the guard is held); if that fails, says so and frees the app again. */
  async #relaunch(version: string) {
    this.state = { kind: "restarting", version };
    try {
      await this.#deps.relaunch();
    } catch {
      await this.#deps.end().catch(() => {});
      this.state = { kind: "installed", version };
    }
  }

  /** "Try again": a failed install asks the feed again first, so a withdrawn release is not retried.
   * The same version installs again; a different one is only offered, with its notes, for the user to confirm. */
  async retry() {
    if (this.state.kind !== "error") return;
    const failed = this.state.retry === "install" ? this.#found?.version : undefined;
    await this.check();
    const s = this.state as UpdaterState;
    if (failed && s.kind === "available" && s.version === failed) await this.install();
  }

  /** Whether the start-up banner shows. */
  get banner() {
    return this.state.kind === "available" && !this.dismissed;
  }
}
