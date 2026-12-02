/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";
import { taggedLogger } from "./vite-logger.ts";

// The repository root: Vite checks `?raw` imports by folder, and About reads ../THIRD_PARTY_NOTICES.md.
const repo = fileURLToPath(new URL("..", import.meta.url));

// A release build must not bundle an empty notices file (a failed scripts/notices.sh leaves none,
// but an empty one would show a blank license list in About). The notices build itself sets NOTICES_OUT.
const noticesPresent = {
  name: "notices-present",
  apply: "build" as const,
  buildStart() {
    if (process.env.NOTICES_OUT || process.env.VITEST) return;
    let text = "";
    try { text = readFileSync(`${repo}/THIRD_PARTY_NOTICES.md`, "utf8"); } catch {}
    if (!text.trim()) throw new Error("THIRD_PARTY_NOTICES.md is missing or empty: run scripts/notices.sh");
  },
};

export default defineConfig(({ mode }) => ({
  plugins: [svelte(), noticesPresent],
  customLogger: taggedLogger(),
  clearScreen: false,
  server: { port: 1420, strictPort: true, fs: { allow: [repo] } },
  build: { target: "es2021", outDir: "dist" },
  resolve: mode === "test" ? { conditions: ["browser"] } : undefined,
  test: { environment: "jsdom", include: ["src/**/*.test.ts"] },
}));
