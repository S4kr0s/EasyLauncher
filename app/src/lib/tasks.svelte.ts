import type { CoreEvent, Missing } from "./api";
import { t as t_, message } from "./i18n";

const MAX_LINES = 3000, MAX_CHARS = 1 << 20;

export class Task {
  revision = $state(0); running = $state(false); playing = $state(false);
  stage = $state(""); done = $state(0); total = $state(0);
  error = $state<string | null>(null); exitCode = $state<number | null>(null);
  needs = $state<Missing[] | null>(null); resume = $state<"play" | "update">("play");
  #lines: string[] = []; #head = 0; #count = 0; #chars = 0;
  logVersion = $state(0);
  log = $derived.by(() => { this.logVersion; return Array.from({ length: this.#count }, (_, i) => this.#lines[(this.#head + i) % MAX_LINES]); });

  push(batch: string) {
    for (const line of batch.slice(-MAX_CHARS).split("\n")) {
      while (this.#count === MAX_LINES || this.#chars + line.length > MAX_CHARS) {
        this.#chars -= this.#lines[this.#head].length;
        this.#lines[this.#head] = "";
        this.#head = (this.#head + 1) % MAX_LINES;
        this.#count--;
      }
      this.#lines[(this.#head + this.#count++) % MAX_LINES] = line;
      this.#chars += line.length;
    }
    this.logVersion++;
  }
}

class Tasks {
  #map = new Map<string, Task>();
  #active = $state<string[]>([]);
  get anyRunning() { return this.#active.length > 0; }
  #mark(id: string, on: boolean) {
    const has = this.#active.includes(id);
    if (on !== has) this.#active = on ? [...this.#active, id] : this.#active.filter((x) => x !== id);
  }
  get(id: string): Task { let t = this.#map.get(id); if (!t) this.#map.set(id, (t = new Task())); return t; }
  begin(id: string) {
    this.#mark(id, true);
    Object.assign(this.get(id), { running: true, error: null, exitCode: null, needs: null, stage: t_("task.starting"), done: 0, total: 0 });
  }
  async run(id: string, call: () => Promise<unknown>) {
    this.begin(id);
    try { await call(); } catch (e) { this.done(id, message(String(e))); }
  }
  handle(id: string, e: CoreEvent) {
    const t = this.get(id);
    this.#mark(id, true); t.running = true;
    if (e.kind === "stage") { t.stage = e.text; t.done = t.total = 0; t.playing = e.text === "Running"; t.push(`== ${e.text}`); }
    else if (e.kind === "progress") { t.done = e.done; t.total = e.total; }
    else t.push(e.kind === "log" ? e.text : e.line);
  }
  done(id: string, error?: string | null, exitCode?: number | null, needs?: Missing[] | null, kind?: "play" | "update") {
    const t = this.get(id);
    t.revision++; t.needs = needs?.length ? needs : null;
    if (kind) t.resume = kind;
    if (t.needs) t.push(`== ${t_("task.needsDownloads", { n: t.needs.length })}`);
    this.#mark(id, false);
    Object.assign(t, { running: false, playing: false, stage: "", error: error ?? null, exitCode: exitCode ?? null });
    if (error) t.push(`!! ${error}`);
    if (exitCode != null) t.push(`== ${t_("task.gameClosed", { code: String(exitCode) })}`);
  }
}

export const tasks = new Tasks();
