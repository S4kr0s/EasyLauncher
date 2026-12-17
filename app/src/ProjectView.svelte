<script lang="ts">
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, type Details, type InstanceSettings, type Project } from "./lib/api";
  import { t, gb, size, stage } from "./lib/i18n";
  import { preview } from "./lib/details";
  import { tasks } from "./lib/tasks.svelte";
  import Icon from "./Icon.svelte";
  import DownloadsModal from "./DownloadsModal.svelte";

  let { project, hasAccount, onAccount, onChanged }: { project: Project; hasAccount: boolean; onAccount: () => void; onChanged: () => void } = $props();

  const projectId = $derived(project.id);
  const manifestUrl = $derived(project.manifestUrl);
  const task = $derived(tasks.get(projectId));
  let details = $state.raw<Details | null>(null);
  let detailsError = $state<string | null>(null);
  let tab = $state<"overview" | "mods" | "options" | "log">("overview");
  let inst = $state<InstanceSettings | null>(null);
  let savedNote = $state(false);
  let logEl: HTMLElement | undefined = $state();
  let confirmUninstall = $state(false);

  const installed = $derived(!!project.installedVersion);
  const needsUpdate = $derived(!!details && (details.changes > 0 || details.installedVersion !== details.pack.version));
  const mc = $derived(details?.pack.minecraft);
  const optional = $derived(details?.pack.files.filter((f) => f.optional) ?? []);
  const mods = $derived(details?.pack.files.filter((f) => f.path.startsWith("mods/")) ?? []);
  const pct = $derived(task.total > 0 ? Math.min(100, (task.done / task.total) * 100) : null);

  $effect(() => {
    const id = projectId;
    let active = true;
    inst = null;
    tab = "overview";
    confirmUninstall = savedNote = false;
    api.getInstanceSettings(id).then(
      (settings) => { if (active) inst = settings; },
      (e) => { if (active) tasks.get(id).error = String(e); },
    );
    return () => { active = false; clearTimeout(saveTimer); };
  });

  $effect(() => {
    let active = true;
    detailsError = null;
    details = null;
    preview(manifestUrl, task.revision).then(
      (value) => { if (active) details = value; },
      (e) => { if (active) detailsError = String(e); },
    );
    return () => { active = false; };
  });

  function resume() {
    const kind = task.resume;
    task.needs = null;
    kind === "update" ? update() : play();
  }

  function play() {
    if (!hasAccount) return onAccount();
    return run("play");
  }

  function update() {
    return run("update");
  }

  async function run(kind: "play" | "update") {
    const { id, manifestUrl } = project;
    await pending;
    await tasks.run(id, () => api[kind](manifestUrl, id));
  }

  // Serialize writes and coalesce queued changes to the same instance.
  let pending = Promise.resolve();
  const queued = new WeakSet<InstanceSettings>();
  let saveTimer: ReturnType<typeof setTimeout>;
  async function saveInst() {
    if (!inst || queued.has(inst)) return;
    const { id } = project;
    const settings = inst;
    queued.add(settings);
    const write = pending.then(() => {
      queued.delete(settings);
      return api.saveInstanceSettings(id, $state.snapshot(settings));
    });
    pending = write.catch((e) => { tasks.get(id).error = String(e); });
    await pending;
    if (inst !== settings || tasks.get(id).error) return;
    clearTimeout(saveTimer);
    savedNote = true;
    saveTimer = setTimeout(() => (savedNote = false), 1500);
  }

  async function pickJava() {
    const target = inst;
    const p = await open({ multiple: false, directory: false, title: t("project.chooseJava") });
    if (typeof p === "string" && inst && target === inst) {
      inst.javaPath = p;
      saveInst();
    }
  }

  async function toggleOptional(path: string, enabled: boolean) {
    const current = task;
    try {
      await api.setOptional(project.id, path, enabled);
    } catch (e) {
      current.error = String(e);
    }
    current.revision++;
  }

  async function uninstall() {
    const current = task;
    const currentId = project.id;
    confirmUninstall = false;
    try {
      await pending;
      await api.uninstall(currentId);
      current.revision++;
      onChanged();
    } catch (e) {
      current.error = String(e);
    }
  }

  $effect(() => {
    if (tab === "log" && task.logVersion && logEl) {
      tick().then(() => logEl && (logEl.scrollTop = logEl.scrollHeight));
    }
  });

  const loaderName: Record<string, string> = { vanilla: "Vanilla", fabric: "Fabric", quilt: "Quilt", forge: "Forge", neoforge: "NeoForge" };
  const memGb = $derived(gb(inst?.memoryMb ?? mc?.memoryMb ?? 4096));
  const mcVersion = (v: string) => (v === "latest-release" ? t("project.latestRelease") : v === "latest-snapshot" ? t("project.latestSnapshot") : v);
</script>

{#if task.needs}
  {#key project.id}<DownloadsModal items={task.needs} onDone={resume} onCancel={() => (task.needs = null)} />{/key}
{/if}

<div class="view">
  <header>
    {#if project.icon}<img class="icon" src={project.icon} alt="" />{:else}<div class="icon ph">{project.name.slice(0, 1)}</div>{/if}
    <div class="title">
      <h1>{project.name}</h1>
      <div class="sub">
        {#if mc}
          <span>{t("project.minecraft", { version: mcVersion(mc.version) })}</span>
          <span>·</span><span>{loaderName[mc.loader.type] ?? mc.loader.type}{mc.loader.version ? ` ${mc.loader.version}` : ""}</span>
        {/if}
        {#if details}<span>·</span><span>{t("project.pack", { version: details.pack.version })}</span>{/if}
      </div>
      {#if project.description}<p class="desc">{project.description}</p>{/if}
    </div>
  </header>

  <section class="action">
    {#if task.running}
      <div class="progress">
        <div class="stage">{stage(task.stage)}</div>
        <div class="bar"><div class="fill" class:indet={pct === null && !task.playing} style:width={pct === null ? (task.playing ? "100%" : "30%") : `${pct}%`}></div></div>
        {#if task.total > 0}<div class="hint">{t("project.sizeOf", { done: size(task.done), total: size(task.total) })}</div>{/if}
      </div>
      <button class="primary big" disabled>{task.playing ? t("project.playing") : t("project.working")}</button>
    {:else}
      <div class="progress">
        {#if task.error}
          <div class="error msg">{task.error}</div>
        {:else if detailsError}
          <div class="error msg">{installed ? t("project.unreachableInstalled") : t("project.unreachable")}</div>
        {:else if !installed}
          <div class="hint">{details ? t("project.firstDownload", { size: size(details.downloadBytes) }) : t("project.checking")}</div>
        {:else if needsUpdate}
          <div class="warn msg">{t("project.updateReady", { n: details?.changes ?? 0 })}</div>
        {:else}
          <div class="ok msg"><Icon name="check" size={15} /> {t("project.upToDate")}</div>
        {/if}
        {#if details && details.kept.length > 0 && !task.error}
          <div class="hint">{t("project.keeping", { n: details.kept.length })}</div>
        {/if}
      </div>
      {#if installed && needsUpdate}<button onclick={update}>{t("project.updateOnly")}</button>{/if}
      <button class="primary big" onclick={play}>
        <Icon name="play" size={18} />
        {!hasAccount ? t("project.addAccountToPlay") : !installed ? t("project.installPlay") : needsUpdate ? t("project.updatePlay") : t("project.play")}
      </button>
    {/if}
  </section>

  <div class="tabs">
    {#each [["overview", t("tab.overview")], ["mods", mods.length ? t("tab.modsCount", { n: mods.length }) : t("tab.mods")], ["options", t("tab.options")], ["log", t("tab.log")]] as [k, label]}
      <button class="tab" class:on={tab === k} onclick={() => (tab = k as typeof tab)}>{label}</button>
    {/each}
  </div>

  <div class="body">
    {#if tab === "overview"}
      {#if details?.pack.servers.length}
        <h3>{t("project.servers")}</h3>
        {#each details.pack.servers as s}
          <div class="card row"><Icon name="server" size={16} /><b>{s.name}</b><span class="hint">{s.address}</span></div>
        {/each}
        <p class="hint">{t("project.serversAdded")} {inst?.autoJoin ? t("project.autoJoins") : ""}</p>
      {/if}
      {#if details?.pack.changelog}
        <h3>{t("project.whatsNew")}</h3>
        <pre class="changelog">{details.pack.changelog}</pre>
      {/if}
      {#if details && !details.pack.servers.length && !details.pack.changelog}
        <p class="hint">{t("project.nothingElse")}</p>
      {/if}
    {:else if tab === "mods"}
      {#if optional.length}
        <h3>{t("project.optional")}</h3>
        {#each optional as f}
          {@const on = !details?.disabledOptional.includes(f.path)}
          <label class="card row toggle">
            <input type="checkbox" checked={on} onchange={(e) => toggleOptional(f.path, (e.target as HTMLInputElement).checked)} />
            <span>{f.name ?? f.path.split("/").pop()}</span>
          </label>
        {/each}
        <p class="hint">{t("project.applyNextPlay")}</p>
      {/if}
      <h3>{t("project.included")}</h3>
      <div class="mods">
        {#each mods.filter((m) => !m.optional) as m}<div class="mod">{m.path.slice(5)}</div>{/each}
      </div>
    {:else if tab === "options" && inst}
      <div class="grid">
        <label class="field">
          <span>{t("project.memory", { gb: memGb })}</span>
          <input type="range" min="1024" max="32768" step="512" value={inst.memoryMb ?? mc?.memoryMb ?? 4096}
            oninput={(e) => (inst!.memoryMb = +(e.target as HTMLInputElement).value)} onchange={saveInst} />
          <span class="hint">{mc?.memoryMb ? t("project.packSuggests", { gb: gb(mc.memoryMb) }) : t("project.moreNotFaster")}
            {#if inst.memoryMb}<button class="ghost link" onclick={() => { inst!.memoryMb = null; saveInst(); }}>{t("project.reset")}</button>{/if}</span>
        </label>
        <label class="field">
          <span>{t("project.java")}</span>
          <div class="row">
            <input readonly value={inst.javaPath ?? t("project.javaAuto")} style="flex: 1" />
            <button onclick={pickJava}>{t("project.choose")}</button>
            {#if inst.javaPath}<button onclick={() => { inst!.javaPath = null; saveInst(); }}>{t("project.automatic")}</button>{/if}
          </div>
        </label>
        <label class="field">
          <span>{t("project.extraJava")}</span>
          <textarea rows="2" value={inst.jvmArgs.join(" ")} placeholder="-XX:+UseZGC"
            onchange={(e) => { inst!.jvmArgs = (e.target as HTMLTextAreaElement).value.split(/\s+/).filter(Boolean); saveInst(); }}></textarea>
        </label>
        <label class="field">
          <span>{t("project.windowSize")}</span>
          <div class="row">
            <input type="number" placeholder="854" style="width: 90px" value={inst.width ?? ""} onchange={(e) => { inst!.width = +(e.target as HTMLInputElement).value || null; saveInst(); }} />
            ×
            <input type="number" placeholder="480" style="width: 90px" value={inst.height ?? ""} onchange={(e) => { inst!.height = +(e.target as HTMLInputElement).value || null; saveInst(); }} />
          </div>
        </label>
        <label class="row check">
          <input type="checkbox" bind:checked={inst.autoJoin} onchange={saveInst} />
          <span>{t("project.autoJoin")}</span>
        </label>
        <div class="row">
          <button onclick={() => api.openFolder(project.id)}><Icon name="folder" size={14} /> {t("project.openFolder")}</button>
          {#if installed}
            {#if confirmUninstall}
              <span class="error">{t("project.uninstallWarn")}</span>
              <button class="danger" onclick={uninstall}>{t("project.delete")}</button>
              <button onclick={() => (confirmUninstall = false)}>{t("project.cancel")}</button>
            {:else}
              <button class="danger" onclick={() => (confirmUninstall = true)}>{t("project.uninstall")}</button>
            {/if}
          {/if}
          {#if savedNote}<span class="hint">{t("project.saved")}</span>{/if}
        </div>
      </div>
    {:else if tab === "log"}
      <pre class="log" bind:this={logEl}>{task.log.join("\n") || t("project.logEmpty")}</pre>
    {/if}
  </div>
</div>

<style>
  .view { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  header { display: flex; gap: 20px; padding: 30px 32px 18px; align-items: flex-start; }
  .icon { width: 92px; height: 92px; border-radius: var(--radius-card); object-fit: cover; flex: none; box-shadow: 0 8px 30px rgba(0, 0, 0, 0.35); }
  .ph { display: grid; place-items: center; background: var(--surface-tile); font-size: 36px; font-weight: 700; color: var(--ink-secondary); }
  h1 { margin: 2px 0 6px; font: var(--text-window-title); font-variant-numeric: tabular-nums; letter-spacing: -0.01em; }
  .sub { display: flex; gap: 6px; color: var(--ink-secondary); flex-wrap: wrap; }
  .desc { margin: 10px 0 0; color: var(--ink); max-width: 640px; line-height: 1.45; }
  .action {
    display: flex; gap: 10px; align-items: center; margin: 0 32px; padding: 16px 18px;
    background: var(--surface-card); border: 1px solid var(--hairline); border-radius: var(--radius-card);
  }
  .progress { flex: 1; display: grid; gap: 6px; min-width: 0; }
  .stage { font-weight: 600; }
  .msg { display: flex; gap: 6px; align-items: center; }
  .ok { color: var(--live); }
  .warn { color: var(--warn); }
  .bar { height: 6px; background: var(--track); border-radius: var(--radius-pill); overflow: hidden; }
  .fill { height: 100%; background: var(--series-1); border-radius: var(--radius-pill); transition: width 0.25s; }
  .fill.indet { animation: slide 1.2s ease-in-out infinite; }
  @keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(340%); } }
  .big { display: flex; align-items: center; gap: 8px; padding: 12px 26px; font-size: 15px; border-radius: var(--radius-md); min-width: 170px; justify-content: center; }
  .tabs { display: flex; gap: 2px; padding: 18px 32px 0; border-bottom: 1px solid var(--hairline); }
  .tab { background: none; border: none; border-bottom: 2px solid transparent; border-radius: 0; padding: 10px 12px; color: var(--ink-secondary); }
  .tab.on { color: var(--ink); border-bottom-color: var(--accent); }
  .body { flex: 1; overflow: auto; padding: 18px 32px 32px; min-height: 0; }
  h3 { margin: 6px 0 10px; font: var(--text-section-label); font-variant-numeric: tabular-nums; color: var(--ink-secondary); }
  .card { background: var(--surface-card); border: 1px solid var(--hairline); border-radius: var(--radius-card); padding: 10px 12px; margin-bottom: 6px; }
  .card :global(svg) { color: var(--ink-secondary); }
  .toggle { cursor: pointer; }
  .changelog { white-space: pre-wrap; font-family: inherit; margin: 0; line-height: 1.5; color: var(--ink); }
  .mods { columns: 2 260px; column-gap: 24px; }
  .mod { padding: 3px 0; color: var(--ink); font-size: 13px; break-inside: avoid; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grid { display: grid; gap: 18px; max-width: 560px; }
  .check { color: var(--ink); }
  .link { padding: 0 4px; color: var(--accent-text); }
  .log {
    margin: 0; height: 100%; min-height: 240px; overflow: auto; background: var(--surface-card); border: 1px solid var(--hairline);
    border-radius: var(--radius-md); padding: 12px; font-size: 11.5px; line-height: 1.45; white-space: pre-wrap; word-break: break-all;
    font-family: var(--font-mono); color: var(--ink); user-select: text;
  }
</style>
