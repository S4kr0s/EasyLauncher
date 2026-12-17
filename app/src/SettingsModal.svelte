<script lang="ts">
  import Modal from "./Modal.svelte";
  import { onMount } from "svelte";
  import { api, type HubStatus, type Settings } from "./lib/api";
  import Icon from "./Icon.svelte";
  import UpdatesSection from "./UpdatesSection.svelte";
  import { t, gb } from "./lib/i18n";
  import type { Updater } from "./lib/updater.svelte";
  import { tasks } from "./lib/tasks.svelte";

  let { hubs, updater, onClose }: { hubs: HubStatus[]; updater: Updater | null; onClose: () => void } = $props();
  let settings = $state<Settings | null>(null), hubInput = $state(""), error = $state<string | null>(null);
  let busy = $state(false), showAdvanced = $state(false), saveError = $state<string | null>(null), loadError = $state<string | null>(null);

  onMount(async () => {
    try { settings = await api.getSettings(); } catch (e) { loadError = t("settings.notLoaded", { error: String(e) }); }
  });

  let queue: Promise<unknown> = Promise.resolve(), savesPending = 0, queued = false;
  const serial = <T,>(f: () => Promise<T>): Promise<T> => { const r = queue.then(f, f); queue = r.catch(() => {}); return r; };
  const reloadHubs = async () => { const fresh = await api.getSettings(); if (settings) settings.hubs = fresh.hubs; };

  function save() {
    if (queued) return;
    queued = true; savesPending++;
    return serial(async () => {
      queued = false;
      try {
        if (!settings) return;
        saveError = null;
        try { await api.saveSettings($state.snapshot(settings)); }
        catch (e) {
          saveError = t("settings.notSaved", { error: String(e) });
          if (savesPending === 1) { const stored = await api.getSettings().catch(() => null); if (stored && savesPending === 1) settings = stored; }
        }
      } finally { savesPending--; }
    });
  }

  async function addHub() {
    busy = true; error = null;
    try { await serial(async () => { await api.addHub(hubInput); hubInput = ""; await reloadHubs(); }); }
    catch (e) { error = String(e); } finally { busy = false; }
  }
  const removeHub = (url: string) => serial(async () => { await api.removeHub(url); await reloadHubs(); }).catch((e) => { error = String(e); });
  const name = (url: string) => hubs.find((h) => h.url === url)?.name ?? url;
</script>

<Modal label={t("settings.title")} {onClose} closeLabel={t("settings.done")}>
  <h2>{t("settings.title")}</h2>
  {#if settings}
    <h3>{t("settings.hubs")}</h3>
    <p class="hint">{t("settings.hubsHint")}</p>
    {#each settings.hubs as h}
      <div class="hub">
        <div class="who"><b>{name(h)}</b><span class="hint ellipsis">{h}</span></div>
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

    {#if updater}<h3>{t("updates.title")}</h3><UpdatesSection {updater} busy={tasks.anyRunning} bind:auto={settings.autoUpdate} onAutoChange={save} />{/if}
    {#if saveError}<p class="error" role="alert">{saveError}</p>{/if}

    <button class="ghost link adv-btn" onclick={() => (showAdvanced = !showAdvanced)}>{showAdvanced ? t("settings.hideAdvanced") : t("settings.showAdvanced")}</button>
    {#if showAdvanced}
      <div class="adv">
        <label class="field">
          <span>{t("settings.jvmArgs")}</span>
          <textarea rows="2" value={settings.jvmArgs.join(" ")} onchange={(e) => { settings!.jvmArgs = (e.target as HTMLTextAreaElement).value.split(/\s+/).filter(Boolean); save(); }}></textarea>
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
    {#if updater}<h3>{t("updates.title")}</h3><UpdatesSection {updater} busy={tasks.anyRunning} toggle={false} />{/if}
  {/if}
</Modal>

<style>
  h3 { margin: 18px 0 6px; }
  h3:first-of-type { margin-top: 0; }
  .hub { display: flex; gap: 8px; align-items: center; padding: 8px 10px; border-bottom: 1px solid var(--hairline); margin: 8px 0; }
  .adv { display: grid; gap: 14px; margin-top: 8px; }
  .adv-btn { padding: 8px 0; margin-top: 10px; }
</style>
