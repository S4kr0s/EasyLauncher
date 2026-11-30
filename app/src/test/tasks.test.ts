import { describe, expect, it } from "vitest";
import { tasks } from "../lib/tasks.svelte";

describe("tasks.anyRunning", () => {
  it("is true from the first event of a game or install until its end", () => {
    expect(tasks.anyRunning).toBe(false);
    tasks.begin("a");
    tasks.handle("b", { kind: "stage", text: "Running" });
    expect(tasks.anyRunning).toBe(true);
    tasks.done("a");
    expect(tasks.anyRunning).toBe(true);
    tasks.done("b", null, 0);
    expect(tasks.anyRunning).toBe(false);
  });

  it("a play or update refused before it starts ends the task and frees Install", async () => {
    await tasks.run("p", async () => Promise.reject("EasyLauncher is installing an update. Try again after it restarts."));
    expect(tasks.get("p").running).toBe(false);
    expect(tasks.get("p").error).toMatch(/installing an update/);
    expect(tasks.anyRunning).toBe(false);
  });
});
