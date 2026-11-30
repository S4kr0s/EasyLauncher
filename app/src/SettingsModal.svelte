<script lang="ts">
  import { onMount } from "svelte";
  import { api, type HubStatus, type Settings } from "./lib/api";
  import Icon from "./Icon.svelte";
  import UpdatesSection from "./UpdatesSection.svelte";
  import { t, gb } from "./lib/i18n";
  import type { Updater } from "./lib/updater.svelte";
  import { tasks } from "./lib/tasks.svelte";

  let { hubs, updater, onClose }: { hubs: HubStatus[]; updater: Updater | null; onClose: () => void } = $props();
  let settings = $state<Settings | null>(null);
  let hubInput = $state("");
  let error = $state<string | null>(null);
  let busy = $state(false);
  let showAdvanced = $state(false);
  let saveError = $state<string | null>(null);

  let loadError = $state<string | null>(null);

  // An unreadable settings file still leaves the manual update check (it needs no settings).
  onMount(async () => {
    try {
      settings = await api.getSettings();
    } catch (e) {
      loadError = t("settings.notLoaded", { error: String(e) });
    }
  });

  // Every settings write runs after the one before it, and each save takes its snapshot when it runs,
  // so a save never writes back a hub that a pending removal is deleting (or drops one being added).
  let queue: Promise<unknown> = Promise.resolve();
  const serial = <T,>(f: () => Promise<T>): Promise<T> => {
    const run = queue.then(f, f);
    queue = run.catch(() => {});
    return run;
  };

  // After a hub change only the hub list is reloaded, so a switch flipped meanwhile keeps its new value.
  async function reloadHubs() {
    const fresh = await api.getSettings();
    if (settings) settings.hubs = fresh.hubs;
  }

  // A failed save shows the stored settings again, so a switch never looks off while the file says on.
  // Not while a later save waits: that one writes the newer values (and reloads if it fails too).
  let savesPending = 0;
  function save() {
    savesPending++;
    return serial(async () => {
      try {
        if (!settings) return;
        saveError = null;
        try {
          await api.saveSettings($state.snapshot(settings));
        } catch (e) {
          saveError = t("settings.notSaved", { error: String(e) });
          if (savesPending === 1) {
            const stored = await api.getSettings().catch(() => null);
            // A change made during the read is queued behind this save and writes the newer values.
            if (stored && savesPending === 1) settings = stored;
          }
        }
      } finally {
        savesPending--;
      }
    });
  }

  async function addHub() {
    busy = true;
    error = null;
    try {
      await serial(async () => {
        await api.addHub(hubInput);
        hubInput = "";
        await reloadHubs();
      });
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function removeHub(url: string) {
    return serial(async () => {
      await api.removeHub(url);
      await reloadHubs();
    });
  }

  const name = (url: string) => hubs.find((h) => h.url === url)?.name ?? url;
</script>

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="modal" role="dialog" aria-label={t("settings.title")}>
    <h2>{t("settings.title")}</h2>
    {#if settings}
      <h3>{t("settings.hubs")}</h3>
      <p class="hint">{t("settings.hubsHint")}</p>
      {#each settings.hubs as h}
        <div class="hub">
          <div class="who"><b>{name(h)}</b><span class="hint url">{h}</span></div>
          <button class="ghost" aria-label={t("settings.removeHub")} onclick={() => removeHub(h)}><Icon name="x" size={14} /></button>
        </div>
      {/each}
      <form class="row" onsubmit={(e) => { e.preventDefault(); addHub(); }}>
        <input placeholder="https://…/hub.json" bind:value={hubInput} style="flex: 1" />
        <button disabled={!hubInput || busy}>{t("settings.addHub")}</button>
      </form>
      {#if error}<p class="error">{error}</p>{/if}

      <h3>{t("settings.defaults")}</h3>
      <label class="field">
        <span>{t("settings.memory", { gb: gb(settings.defaultMemoryMb) })}</span>
        <input type="range" min="1024" max="32768" step="512" bind:value={settings.defaultMemoryMb} onchange={save} />
      </label>

      {#if updater}
        <h3>{t("updates.title")}</h3>
        <UpdatesSection {updater} busy={tasks.anyRunning} bind:auto={settings.autoUpdate} onAutoChange={save} />
      {/if}

      {#if saveError}<p class="error" role="alert">{saveError}</p>{/if}

      <button class="ghost link" onclick={() => (showAdvanced = !showAdvanced)}>{showAdvanced ? t("settings.hideAdvanced") : t("settings.showAdvanced")}</button>
      {#if showAdvanced}
        <div class="adv">
          <label class="field">
            <span>{t("settings.jvmArgs")}</span>
            <textarea rows="2" value={settings.jvmArgs.join(" ")}
              onchange={(e) => { settings!.jvmArgs = (e.target as HTMLTextAreaElement).value.split(/\s+/).filter(Boolean); save(); }}></textarea>
          </label>
          <label class="field">
            <span>{t("settings.msClient")}</span>
            <input value={settings.msClientId ?? ""} placeholder={t("settings.builtIn")} onchange={(e) => { settings!.msClientId = (e.target as HTMLInputElement).value.trim() || null; save(); }} />
            <span class="hint">{t("settings.msClientHint")}</span>
          </label>
        </div>
      {/if}
    {:else if loadError}
      <p class="error" role="alert">{loadError}</p>
      {#if updater}
        <h3>{t("updates.title")}</h3>
        <UpdatesSection {updater} busy={tasks.anyRunning} toggle={false} />
      {/if}
    {/if}
    <div class="row end"><button onclick={onClose}>{t("settings.done")}</button></div>
  </div>
</div>

<style>
  h3 { margin: 18px 0 6px; font: var(--text-section-label); font-variant-numeric: tabular-nums; color: var(--ink-secondary); }
  h3:first-of-type { margin-top: 0; }
  .hub { display: flex; gap: 8px; align-items: center; padding: 8px 10px; border-bottom: 1px solid var(--hairline); margin: 8px 0; }
  .who { flex: 1; display: grid; min-width: 0; }
  .url { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .adv { display: grid; gap: 14px; margin-top: 8px; }
  .link { color: var(--accent-text); padding: 8px 0; margin-top: 10px; }
  .end { justify-content: flex-end; margin-top: 18px; }
</style>
