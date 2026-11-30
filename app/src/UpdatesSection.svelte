<script lang="ts">
  import { t, num } from "./lib/i18n";
  import { info } from "./lib/about";
  import type { Updater } from "./lib/updater.svelte";

  let {
    updater,
    auto = $bindable(true),
    onAutoChange,
    busy = false,
    toggle = true,
  }: {
    updater: Updater;
    auto?: boolean;
    onAutoChange?: () => void;
    /** A game or install runs: Install waits. */
    busy?: boolean;
    /** Shows the automatic-check switch (off when the settings could not be read, so it could not be saved). */
    toggle?: boolean;
  } = $props();
  const s = $derived(updater.state);
  const pct = $derived(s.kind === "downloading" && s.total ? Math.min(100, (s.done / s.total) * 100) : null);
</script>

<div class="updates" data-state={s.kind}>
  {#if s.kind === "unavailable"}
    <p class="hint">{t("updates.unavailable")} {t("updates.current", { version: info.version })}</p>
  {:else}
    {#if toggle}
      <label class="row check">
        <input type="checkbox" bind:checked={auto} onchange={() => onAutoChange?.()} />
        <span>{t("updates.auto")}</span>
      </label>
    {/if}

    {#if s.kind === "available"}
      <p class="ok">{t("updates.available", { version: s.version })}</p>
      {#if s.notes}<pre class="notes">{s.notes}</pre>{/if}
      <div class="row">
        <button class="primary" disabled={busy} onclick={() => !busy && updater.install()}>{updater.closesApp ? t("updates.installQuits") : t("updates.install")}</button>
        <button onclick={() => updater.check()}>{t("updates.check")}</button>
      </div>
      {#if busy}<p class="hint">{t("updates.inUse")}</p>{/if}
    {:else if s.kind === "downloading"}
      <p>{pct === null ? t("updates.downloadingNoSize") : t("updates.downloading", { pct: `${num(Math.round(pct))} %` })}</p>
      <div class="bar"><div class="fill" style:width={`${pct ?? 30}%`}></div></div>
    {:else if s.kind === "installing"}
      <p>{t("updates.installing")}</p>
    {:else if s.kind === "restarting"}
      <p>{t("updates.restarting")}</p>
    {:else if s.kind === "installed"}
      <p>{t("updates.installed", { version: s.version })}</p>
      {#if s.error}<p class="error">{s.error}</p>{/if}
      <div class="row"><button onclick={() => updater.restart()}>{t("updates.restart")}</button></div>
    {:else if s.kind === "error"}
      <p class="error">{t("updates.failed", { error: s.message })}</p>
      <!-- Retrying a failed install installs: like Install, it waits while a game or install runs. -->
      {@const waits = busy && s.retry === "install"}
      <div class="row">
        <button disabled={waits} onclick={() => !waits && updater.retry()}>{t("updates.retry")}</button>
        <!-- Asking the feed again never installs, so it stays available while a game runs. -->
        {#if s.retry === "install"}<button onclick={() => updater.check()}>{t("updates.check")}</button>{/if}
      </div>
      {#if waits}<p class="hint">{t("updates.inUse")}</p>{/if}
    {:else}
      {#if s.kind === "none"}
        <p class="hint">{t("updates.none", { version: info.version })}</p>
      {:else}
        <p class="hint">{t("updates.current", { version: info.version })}</p>
      {/if}
      <div class="row">
        <button disabled={s.kind === "checking"} onclick={() => updater.check()}>
          {s.kind === "checking" ? t("updates.checking") : t("updates.check")}
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .updates { display: grid; gap: 8px; }
  .updates p { margin: 0; }
  .check { color: var(--ink); }
  .ok { color: var(--live); }
  .notes { white-space: pre-wrap; font-family: inherit; margin: 0; max-height: 160px; overflow: auto; color: var(--ink); line-height: 1.45; }
  .bar { height: 6px; background: var(--track); border-radius: var(--radius-pill); overflow: hidden; }
  .fill { height: 100%; background: var(--series-1); border-radius: var(--radius-pill); transition: width 0.25s; }
</style>
