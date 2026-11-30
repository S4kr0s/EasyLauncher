// @vitest-environment node
import { describe, it, expect, vi } from "vitest";
import { taggedLogger } from "../../vite-logger";

describe("taggedLogger", () => {
  it("prefixes Vite warnings so the build-warning gate sees them", () => {
    const base = { warn: vi.fn(), warnOnce: vi.fn(), info: vi.fn(), error: vi.fn(), clearScreen: vi.fn(), hasErrorLogged: vi.fn(), hasWarned: false };
    const l = taggedLogger(base as never);
    l.warn('Module "fs" has been externalized for browser compatibility\n  imported by x');
    l.warnOnce("(!) Some chunks are larger than 500 kB");
    expect(base.warn).toHaveBeenCalledWith('warning: vite: Module "fs" has been externalized for browser compatibility\n  imported by x', undefined);
    expect(base.warnOnce).toHaveBeenCalledWith("warning: vite: (!) Some chunks are larger than 500 kB", undefined);
    l.warn("\n(!) outDir x is not inside project root");
    expect(base.warn).toHaveBeenLastCalledWith("\nwarning: vite: (!) outDir x is not inside project root", undefined);
  });
});
