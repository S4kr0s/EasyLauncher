import { message, t } from "./i18n";

const OFFLINE = /error sending request|timed out|timeout|could not fetch a valid release json|dns error|connection (refused|reset|closed)|network|offline/i;
export const updateError = (e: unknown) => (OFFLINE.test(String(e)) ? t("updates.offline") : message(String(e)));
export const DOWNLOAD_TIMEOUT_MS = 15 * 60_000;
export const CHECK_TIMEOUT_MS = 30_000;

export type DownloadEvent = { event: "Started"; data: { contentLength?: number } } | { event: "Progress"; data: { chunkLength: number } } | { event: "Finished" };
export type FoundUpdate = { version: string; body?: string; downloadAndInstall: (onEvent: (e: DownloadEvent) => void, options?: { timeout?: number }) => Promise<void>; close?: () => Promise<void> };
export type UpdaterDeps = { available: boolean; closesApp: boolean; check: () => Promise<FoundUpdate | null>; begin: () => Promise<void>; end: () => Promise<void>; relaunch: () => Promise<void> };
export type UpdaterState =
  | { kind: "unavailable" | "idle" | "checking" | "none" }
  | { kind: "available"; version: string; notes: string }
  | { kind: "downloading"; version: string; notes: string; done: number; total: number | null }
  | { kind: "installing" | "restarting"; version: string }
  | { kind: "error"; message: string; retry: "check" | "install" }
  | { kind: "installed"; version: string; error?: string };

export class Updater {
  state = $state<UpdaterState>({ kind: "idle" });
  dismissed = $state(false);
  #found: FoundUpdate | null = null;
  #deps: UpdaterDeps;

  constructor(deps: UpdaterDeps) {
    this.#deps = deps;
    if (!deps.available) this.state = { kind: "unavailable" };
  }
  get closesApp() { return this.#deps.closesApp; }
  get banner() { return this.state.kind === "available" && !this.dismissed; }

  async startup(load: () => Promise<{ autoUpdate: boolean } | null>) {
    if ((await load().catch(() => null))?.autoUpdate) await this.check(true);
  }

  async check(quiet = false) {
    if (!this.#deps.available || ["checking", "downloading", "installing", "restarting", "installed"].includes(this.state.kind)) return;
    this.state = { kind: "checking" };
    try {
      const u = await this.#deps.check(), old = this.#found;
      this.#found = u;
      if (old && old !== u) await old.close?.().catch(() => {});
      this.state = u ? { kind: "available", version: u.version, notes: u.body?.trim() ?? "" } : { kind: "none" };
    } catch (e) { this.state = quiet ? { kind: "idle" } : { kind: "error", message: updateError(e), retry: "check" }; }
  }

  async install() {
    const u = this.#found;
    if (!u || (this.state.kind !== "available" && !(this.state.kind === "error" && this.state.retry === "install"))) return;
    this.state = { kind: "downloading", version: u.version, notes: u.body?.trim() ?? "", done: 0, total: null };
    try { await this.#deps.begin(); } catch (e) { this.state = { kind: "error", message: message(String(e)), retry: "install" }; return; }
    try {
      await u.downloadAndInstall((e) => {
        const s = this.state;
        if (s.kind !== "downloading") return;
        this.state = e.event === "Started" ? { ...s, total: e.data.contentLength ?? null }
          : e.event === "Progress" ? { ...s, done: s.done + e.data.chunkLength }
          : { kind: "installing", version: u.version };
      }, { timeout: DOWNLOAD_TIMEOUT_MS });
    } catch (e) { await this.#deps.end().catch(() => {}); this.state = { kind: "error", message: updateError(e), retry: "install" }; return; }
    await this.#relaunch(u.version);
  }

  async restart() {
    if (this.state.kind !== "installed") return;
    const { version } = this.state;
    this.state = { kind: "restarting", version };
    try { await this.#deps.begin(); } catch (e) { this.state = { kind: "installed", version, error: message(String(e)) }; return; }
    await this.#relaunch(version);
  }

  async #relaunch(version: string) {
    this.state = { kind: "restarting", version };
    try { await this.#deps.relaunch(); } catch { await this.#deps.end().catch(() => {}); this.state = { kind: "installed", version }; }
  }

  async retry() {
    if (this.state.kind !== "error") return;
    const failed = this.state.retry === "install" ? this.#found?.version : undefined;
    await this.check();
    const s = this.state as UpdaterState;
    if (failed && s.kind === "available" && s.version === failed) await this.install();
  }
}
