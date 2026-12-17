<script lang="ts">
  import { onMount } from "svelte";
  import { api, onTask, onTaskDone, type Account, type Overview, type Project } from "./lib/api";
  import { tasks, type Task } from "./lib/tasks.svelte";
  import ProjectView from "./ProjectView.svelte";
  import AccountsModal from "./AccountsModal.svelte";
  import SettingsModal from "./SettingsModal.svelte";
  import AboutModal from "./AboutModal.svelte";
  import Icon from "./Icon.svelte";
  import { t, stage } from "./lib/i18n";
  import { createUpdater } from "./lib/shell";
  import type { Updater } from "./lib/updater.svelte";

  let overview = $state.raw<Overview | null>(null), selected = $state<string | null>(null), loadError = $state<string | null>(null);
  let accounts = $state<Account[]>([]), accountError = $state<string | null>(null), modal = $state<"accounts" | "settings" | "about" | null>(null);
  let updater = $state<Updater | null>(null), hubInput = $state(""), hubError = $state<string | null>(null), addingHub = $state(false);
  const project = $derived(overview?.projects.find((p) => p.id === selected) ?? null), active = $derived(accounts.find((a) => a.active));

  async function refresh() {
    try {
      overview = await api.overview(); loadError = null;
      for (const id of overview.running ?? []) tasks.get(id).running = true;
      if (!selected || !overview.projects.some((p) => p.id === selected)) selected = overview.projects[0]?.id ?? null;
    } catch (e) { loadError = String(e); }
  }
  async function refreshAccounts() {
    try { accounts = (await api.listAccounts()).accounts; accountError = null; } catch (e) { accountError = String(e); }
  }
  async function addHub() {
    addingHub = true; hubError = null;
    try { await api.addHub(hubInput); hubInput = ""; await refresh(); } catch (e) { hubError = String(e); } finally { addingHub = false; }
  }
  function status(p: Project, task: Task) {
    if (task.running) return { text: task.stage ? stage(task.stage) : t("status.working"), tone: "busy" };
    if (!p.installedVersion) return { text: t("status.notInstalled"), tone: "muted" };
    return p.latestVersion && p.latestVersion !== p.installedVersion ? { text: t("status.updateAvailable"), tone: "warn" } : { text: t("status.ready"), tone: "ok" };
  }

  onMount(() => {
    const frame = requestAnimationFrame(() => { refresh(); refreshAccounts(); createUpdater().then(async (u) => { updater = u; await u.startup(api.getSettings); }); });
    const un1 = onTask((id, e) => tasks.handle(id, e)), un2 = onTaskDone((d) => { tasks.done(d.project, d.error, d.exitCode, d.needsDownloads, d.kind); refresh(); });
    return () => { cancelAnimationFrame(frame); un1.then((f) => f()); un2.then((f) => f()); };
  });
</script>

<div class="shell">
  <aside>
    <div class="brand"><div class="logo"><Icon name="cube" size={18} /></div><span>EasyLauncher</span></div>
    <nav>
      {#each overview?.projects ?? [] as p (p.id)}
        {@const s = status(p, tasks.get(p.id))}
        <button class="item" class:sel={p.id === selected} onclick={() => (selected = p.id)}>
          {#if p.icon}<img src={p.icon} alt="" />{:else}<div class="ph">{p.name.slice(0, 1)}</div>{/if}
          <div class="meta"><div class="name ellipsis">{p.name}</div><div class="st {s.tone}">{s.text}</div></div>
        </button>
      {/each}
      {#if overview && !overview.projects.length && overview.hubs.length}<p class="hint pad">{t("app.noProjects")}</p>{/if}
    </nav>
    {#each overview?.hubs.filter((h) => h.error) ?? [] as h}<p class="hint pad error" title={h.error}>{t("app.hubUnreachable")}</p>{/each}
    {#if accountError}<p class="hint pad error">{accountError}</p>{/if}
    <div class="foot">
      <button class="ghost account" onclick={() => (modal = "accounts")}><Icon name="user" size={16} /><span class="ellipsis">{active ? active.name : t("app.addAccount")}</span></button>
      <button class="ghost" title={t("app.about")} aria-label={t("app.about")} onclick={() => (modal = "about")}><Icon name="info" size={16} /></button>
      <button class="ghost" title={t("app.settings")} aria-label={t("app.settings")} onclick={() => (modal = "settings")}><Icon name="gear" size={16} /></button>
    </div>
  </aside>

  <main>
    {#if updater?.banner && updater.state.kind === "available"}
      <div class="banner" role="status">
        <span>{t("updates.banner", { version: updater.state.version })}</span>
        <button class="ghost" onclick={() => updater && (updater.dismissed = true)}>{t("updates.later")}</button>
        <button class="primary" onclick={() => { if (updater) updater.dismissed = true; modal = "settings"; }}>{t("updates.view")}</button>
      </div>
    {/if}
    {#if loadError}<div class="center"><p class="error">{loadError}</p></div>
    {:else if !overview}<div class="center"><p class="hint">{t("app.loading")}</p></div>
    {:else if !overview.hubs.length && !overview.projects.length}
      <div class="center welcome">
        <div class="logo big"><Icon name="cube" size={34} /></div>
        <h1>{t("app.welcome")}</h1>
        <p class="hint">{t("app.welcomeHint")}</p>
        <form class="row" onsubmit={(e) => { e.preventDefault(); addHub(); }}>
          <input placeholder="https://…/hub.json" bind:value={hubInput} style="width: 340px" />
          <button class="primary" disabled={!hubInput || addingHub}>{addingHub ? t("app.adding") : t("app.add")}</button>
        </form>
        {#if hubError}<p class="error">{hubError}</p>{/if}
      </div>
    {:else if project}<ProjectView {project} hasAccount={!!active} onAccount={() => (modal = "accounts")} onChanged={refresh} />{/if}
  </main>
</div>

{#if modal === "accounts"}<AccountsModal onClose={() => { modal = null; refreshAccounts(); }} />{/if}
{#if modal === "settings"}<SettingsModal hubs={overview?.hubs ?? []} {updater} onClose={() => { modal = null; refresh(); }} />{/if}
{#if modal === "about"}<AboutModal onClose={() => (modal = null)} />{/if}

<style>
  .shell { display: grid; grid-template-columns: 252px 1fr; height: 100vh; }
  aside { margin: var(--space-2); background: var(--surface-panel); border: 1px solid var(--hairline); border-radius: var(--radius-panel); display: flex; flex-direction: column; min-height: 0; }
  .brand { display: flex; align-items: center; gap: 10px; padding: 18px 16px 14px; font-weight: 700; letter-spacing: 0.01em; }
  .logo { width: 30px; height: 30px; border-radius: var(--radius-sm); display: grid; place-items: center; background: var(--surface-tile); color: var(--ink-secondary); }
  .logo.big { width: 64px; height: 64px; border-radius: var(--radius-card); margin-bottom: 8px; }
  nav { flex: 1; overflow: auto; padding: 4px 8px; display: grid; align-content: start; gap: 2px; }
  .item { display: flex; align-items: center; gap: 10px; width: 100%; text-align: left; background: transparent; border: 1px solid transparent; padding: 8px; border-radius: var(--radius-md); }
  .item:hover { background: var(--surface-tile); }
  .item.sel { background: var(--surface-tile-hover); border-color: var(--hairline); }
  .item img, .ph { width: 40px; height: 40px; border-radius: var(--radius-sm); object-fit: cover; flex: none; }
  .meta { min-width: 0; }
  .name { font-weight: 600; }
  .st { font-size: 12px; color: var(--ink-secondary); }
  .st.busy { color: var(--ink); }
  .pad { padding: 0 16px; }
  .foot { display: flex; gap: 4px; padding: 10px 8px; border-top: 1px solid var(--hairline); }
  .foot :global(svg) { color: var(--ink-secondary); }
  .account { flex: 1; display: flex; align-items: center; gap: 8px; text-align: left; overflow: hidden; }
  main { min-width: 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  main > :global(:last-child) { flex: 1; min-height: 0; }
  .banner { display: flex; gap: 8px; align-items: center; margin: var(--space-2) var(--space-2) 0; padding: 8px 10px 8px 14px; background: var(--surface-card); border: 1px solid var(--hairline); border-radius: var(--radius-md); }
  .banner span { flex: 1; }
  .center { height: 100%; display: grid; place-content: center; justify-items: center; gap: 10px; text-align: center; padding: 24px; }
  .welcome h1 { margin: 0; font: var(--text-window-title); font-variant-numeric: tabular-nums; }
</style>
