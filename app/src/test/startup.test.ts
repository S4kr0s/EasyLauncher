import { expect, it, vi } from "vitest";
import { tick, unmount } from "svelte";
import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import type { AppInfo, Details } from "../lib/api";

let release!: (info: AppInfo) => void;
const delayed = new Promise<AppInfo>((resolve) => { release = resolve; });
const projects = ["First", "Second"].map((id) => ({ id, name: id, manifestUrl: id }));
const details = vi.fn(async (id: string): Promise<Details> => ({
  pack: { id, name: id, version: "1", changelog: id + " notes", files: [], servers: [] },
  changes: 0, kept: [], downloadBytes: 0, disabledOptional: [],
}));
vi.mock("../lib/api", () => ({
  api: {
    appInfo: () => delayed,
    overview: async () => ({ hubs: [], projects, running: [] }),
    listAccounts: async () => ({ accounts: [] }),
    getSettings: async () => ({ autoUpdate: false }),
    updaterInfo: async () => ({ available: false, closesApp: false }),
    getInstanceSettings: async () => ({ jvmArgs: [], autoJoin: true }),
    details: (id: string) => details(id),
  },
  onTask: async () => () => {},
  onTaskDone: async () => () => {},
}));

it("mounts before shell preferences resolve, applies the OS locale and reuses sidebar previews", async () => {
  document.body.innerHTML = '<div id="app"></div>';
  const { default: app } = await import("../main");
  try {
    expect(screen.getByText("EasyLauncher")).toBeTruthy();
    await screen.findByText("First notes");
    release({ version: "1.0.0", locale: "de-DE" });
    await tick();
    await screen.findByRole("button", { name: "Einstellungen" });
    await fireEvent.click(screen.getByText("Second"));
    await screen.findByText("Second notes");
    await fireEvent.click(screen.getByText("First"));
    await waitFor(() => expect(screen.getByText("First notes")).toBeTruthy());
    expect(details).toHaveBeenCalledTimes(2);
  } finally {
    await unmount(app);
  }
});
