/** Facts shown in About. Support links appear only when this list has entries. */
export const SUPPORT_LINKS: { label: string; url: string }[] = [];

export const WEBSITE = "https://sakros.de";
export const REPO = "https://github.com/S4kr0s/EasyLauncher";
export const LICENSE_URL = `${REPO}/blob/main/LICENSE`;

/** Filled from the shell at start (the Cargo workspace version). */
export { info } from "./system.svelte";
