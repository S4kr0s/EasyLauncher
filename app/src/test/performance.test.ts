import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render } from "@testing-library/svelte";
import { Task, tasks } from "../lib/tasks.svelte";
import { preview } from "../lib/details";
import { api, type Details, type Missing } from "../lib/api";
import DownloadsModal from "../DownloadsModal.svelte";

vi.mock("../lib/api", () => ({ api: { scanDownloads: vi.fn(), details: vi.fn() } }));

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("task throughput", () => {
  it("keeps the most recent 3000 lines in order with one notification per batch", () => {
    const id = "stress";
    const task = tasks.get(id);
    for (let i = 0; i < 100; i++) {
      const line = Array.from({ length: 1000 }, (_, j) => String(i * 1000 + j)).join("\n");
      tasks.handle(id, { kind: "game", line });
    }
    expect(task.logVersion).toBe(100);
    expect(task.log).toEqual(Array.from({ length: 3000 }, (_, i) => String(97000 + i)));
    tasks.done(id, null, 0);
    expect(task.log[task.log.length - 2]).toBe("99999");
    expect(tasks.anyRunning).toBe(false);
  });

  it("bounds huge lines and preserves empty lines across wraparound", () => {
    const task = new Task();
    task.push("x".repeat(2 << 20));
    expect(task.log.join("").length).toBeLessThanOrEqual(1 << 20);
    task.push("a\n\nb");
    expect(task.log).toEqual(["a", "", "b"]);
  });

  it("deduplicates in-flight previews, expires them and retries failures", async () => {
    vi.useFakeTimers();
    const details = vi.mocked(api.details).mockResolvedValue({ changes: 42 } as Details);
    await Promise.all([preview("pack", 1), preview("pack", 1)]);
    expect(details).toHaveBeenCalledOnce();
    await preview("pack", 2);
    expect(details).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(31_000);
    details.mockRejectedValueOnce(new Error("offline"));
    await expect(preview("pack", 2)).rejects.toThrow("offline");
    expect((await preview("pack", 2)).changes).toBe(42);
    expect(details).toHaveBeenCalledTimes(4);
  });

  it("pauses while hidden, never overlaps scans and cancels delayed completion on unmount", async () => {
    vi.useFakeTimers();
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    let resolve!: (found: string[]) => void;
    const scan = vi.mocked(api.scanDownloads).mockImplementation(() => new Promise((r) => { resolve = r; }));
    const item: Missing = { sha1: "abc", name: "test", path: "mod.jar", size: 12, page: "", filename: null };
    const onDone = vi.fn();
    const view = render(DownloadsModal, { items: [item], onDone, onCancel: vi.fn() });
    await vi.advanceTimersByTimeAsync(5000);
    expect(scan).not.toHaveBeenCalled();
    const visible = (value: boolean) => {
      hidden.mockReturnValue(!value);
      document.dispatchEvent(new Event("visibilitychange"));
    };
    visible(true);
    await vi.advanceTimersByTimeAsync(6000);
    expect(scan).toHaveBeenCalledOnce();
    visible(false);
    resolve([]);
    await vi.advanceTimersByTimeAsync(4000);
    expect(scan).toHaveBeenCalledOnce();
    visible(true);
    expect(scan).toHaveBeenCalledTimes(2);
    resolve(["abc"]);
    await vi.advanceTimersByTimeAsync(100);
    view.unmount();
    await vi.advanceTimersByTimeAsync(6000);
    expect(onDone).not.toHaveBeenCalled();
    expect(scan).toHaveBeenCalledTimes(2);
  });
});
