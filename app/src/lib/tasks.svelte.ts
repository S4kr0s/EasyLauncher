import type { CoreEvent, Missing } from "./api";
import { t as t_, message } from "./i18n";

export class Task {
  running = $state(false);
  stage = $state("");
  done = $state(0);
  total = $state(0);
  error = $state<string | null>(null);
  /** Launcher messages and game output, newest last (capped). */
  log = $state<string[]>([]);
  exitCode = $state<number | null>(null);
  playing = $state(false);
  /** Set when the task stopped because files must come through the browser. */
  needs = $state<Missing[] | null>(null);
  /** What to run again once they are there. */
  resume = $state<"play" | "update">("play");

  push(line: string) {
    this.log.push(line);
    if (this.log.length > 3000) this.log.splice(0, this.log.length - 3000);
  }
}

class Tasks {
  // A plain Map on purpose: get() runs during rendering, where writing to
  // $state is not allowed. Each Task's own fields are reactive.
  #map = new Map<string, Task>();
  /** Ids with a game or install in flight; written only from begin/handle/done (events, not rendering). */
  #active = $state<string[]>([]);

  /** True while any game or install runs (Settings › Updates disables Install then). */
  get anyRunning() {
    return this.#active.length > 0;
  }

  #mark(id: string, on: boolean) {
    const has = this.#active.includes(id);
    if (on && !has) this.#active = [...this.#active, id];
    else if (!on && has) this.#active = this.#active.filter((x) => x !== id);
  }

  get(id: string): Task {
    let t = this.#map.get(id);
    if (!t) {
      t = new Task();
      this.#map.set(id, t);
    }
    return t;
  }

  begin(id: string) {
    const t = this.get(id);
    this.#mark(id, true);
    t.running = true;
    t.error = null;
    t.exitCode = null;
    t.needs = null;
    t.stage = t_("task.starting");
    t.done = t.total = 0;
  }

  /** Starts play or update. The command's own error means it never started and no task-done follows,
   * so the task ends here (e.g. refused while EasyLauncher installs an update). */
  async run(id: string, call: () => Promise<unknown>) {
    this.begin(id);
    try {
      await call();
    } catch (e) {
      this.done(id, message(String(e)));
    }
  }

  handle(id: string, e: CoreEvent) {
    const t = this.get(id);
    this.#mark(id, true);
    t.running = true;
    switch (e.kind) {
      case "stage":
        t.stage = e.text;
        t.done = t.total = 0;
        t.playing = e.text === "Running";
        t.push(`== ${e.text}`);
        break;
      case "progress":
        t.done = e.done;
        t.total = e.total;
        break;
      case "log":
        t.push(e.text);
        break;
      case "game":
        t.push(e.line);
        break;
    }
  }

  done(id: string, error?: string | null, exitCode?: number | null, needs?: Missing[] | null, kind?: "play" | "update") {
    const t = this.get(id);
    t.needs = needs?.length ? needs : null;
    if (kind) t.resume = kind;
    if (t.needs) t.push(`== ${t_("task.needsDownloads", { n: t.needs.length })}`);
    this.#mark(id, false);
    t.running = false;
    t.playing = false;
    t.stage = "";
    t.error = error ?? null;
    t.exitCode = exitCode ?? null;
    if (error) t.push(`!! ${error}`);
    if (exitCode != null) t.push(`== ${t_("task.gameClosed", { code: String(exitCode) })}`);
  }
}

export const tasks = new Tasks();
