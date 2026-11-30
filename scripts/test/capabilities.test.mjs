// node --test 'scripts/test/*.test.mjs'
// Every Tauri plugin function the UI calls must be allowed for the main window, or it fails only in
// the packaged app (the mocked UI tests never reach the permission check). Restart from Settings,
// for example, needs process:allow-restart.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "app");

// What each imported function needs: any one of the sets, each set in full. An import missing here
// fails the test until it is added. check() hands back the update whose downloadAndInstall Install calls.
const NEEDS = {
  "plugin-updater": { check: [["updater:default"], ["updater:allow-check", "updater:allow-download-and-install"]] },
  "plugin-process": { relaunch: [["process:allow-restart"]], exit: [["process:allow-exit"]] },
  "plugin-dialog": { open: [["dialog:default"], ["dialog:allow-open"]], save: [["dialog:default"], ["dialog:allow-save"]] },
  "plugin-opener": { openUrl: [["opener:default"]], openPath: [["opener:default"]], revealItemInDir: [["opener:default"]] },
};

export const allowed = (needs, permissions) => needs.some((set) => set.every((p) => permissions.includes(p)));

function sources(dir) {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) return f === "test" ? [] : sources(p);
    return /\.(ts|svelte)$/.test(f) && !/\.test\./.test(f) ? [p] : [];
  });
}

export function pluginCalls(text) {
  const calls = [];
  for (const m of text.matchAll(/import\s*\{([^}]*)\}\s*from\s*["']@tauri-apps\/(plugin-[\w-]+)["']/g))
    for (const name of m[1].split(",").map((s) => s.trim().split(/\s+as\s+/)[0]).filter(Boolean)) calls.push([m[2], name]);
  return calls;
}

test("the UI's Tauri plugin calls are allowed for the main window", () => {
  const cap = JSON.parse(readFileSync(join(app, "src-tauri", "capabilities", "default.json"), "utf8"));
  assert.ok(cap.windows.includes("main"));
  const calls = sources(join(app, "src")).flatMap((f) => pluginCalls(readFileSync(f, "utf8")));
  assert.ok(calls.some(([p, n]) => p === "plugin-process" && n === "relaunch"), "Settings restarts through plugin-process relaunch");
  for (const [plugin, name] of calls) {
    const any = NEEDS[plugin]?.[name];
    assert.ok(any, `@tauri-apps/${plugin} ${name}: add the permission it needs to NEEDS`);
    assert.ok(allowed(any, cap.permissions), `@tauri-apps/${plugin} ${name} needs one of ${any.map((s) => s.join(" + ")).join(" or ")}`);
  }
});

test("Install needs download-and-install, not only check", () => {
  const needs = NEEDS["plugin-updater"].check;
  assert.equal(allowed(needs, ["updater:allow-check"]), false);
  assert.equal(allowed(needs, ["updater:allow-check", "updater:allow-download-and-install"]), true);
  assert.equal(allowed(needs, ["updater:default"]), true);
});

test("pluginCalls reads named and renamed imports", () => {
  assert.deepEqual(pluginCalls(`import { relaunch as r, exit } from "@tauri-apps/plugin-process";`), [["plugin-process", "relaunch"], ["plugin-process", "exit"]]);
});

test("only one EasyLauncher runs: single-instance is the first plugin", () => {
  // The busy state that keeps an update from installing under a running game is per process.
  const lib = readFileSync(join(app, "src-tauri", "src", "lib.rs"), "utf8");
  const plugins = [...lib.matchAll(/\.plugin\((tauri_plugin_[a-z_]+)::/g)].map((m) => m[1]);
  assert.equal(plugins[0], "tauri_plugin_single_instance");
});

// Every command the UI invokes must be registered with the app, or the packaged app fails at that
// call while the mocked UI tests (which stub invoke) stay green: Install needs begin_app_update,
// About's version needs app_info.
export function invokedCommands(text) {
  return [...text.matchAll(/\binvoke(?:<[^>]*>)?\(\s*["']([\w-]+)["']/g)].map((m) => m[1]);
}

export function registeredCommands(rust) {
  const list = /generate_handler!\[([^\]]*)\]/.exec(rust)?.[1] ?? "";
  return list.split(",").map((s) => s.trim()).filter(Boolean);
}

test("every command the UI invokes is registered", () => {
  const calls = new Set(sources(join(app, "src")).flatMap((f) => invokedCommands(readFileSync(f, "utf8"))));
  for (const c of ["begin_app_update", "end_app_update", "app_info", "updater_info", "save_settings"]) assert.ok(calls.has(c), `the UI no longer invokes ${c}`);
  const registered = registeredCommands(readFileSync(join(app, "src-tauri", "src", "lib.rs"), "utf8"));
  assert.deepEqual([...calls].filter((c) => !registered.includes(c)), []);
});

test("a command missing from generate_handler is caught", () => {
  const rust = "tauri::generate_handler![\n  overview,\n  app_info\n]";
  assert.deepEqual(registeredCommands(rust), ["overview", "app_info"]);
  assert.deepEqual(invokedCommands(`invoke<void>("begin_app_update"); invoke('app_info', {})`), ["begin_app_update", "app_info"]);
  assert.equal(registeredCommands(rust).includes("begin_app_update"), false);
});
