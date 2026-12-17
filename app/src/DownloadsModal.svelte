<script lang="ts">
  import Modal from "./Modal.svelte";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, type Missing } from "./lib/api";
  import { t, size } from "./lib/i18n";
  import Icon from "./Icon.svelte";

  let { items, onDone, onCancel }: { items: Missing[]; onDone: () => void; onCancel: () => void } = $props();

  const BATCH = 8;
  let found = $state<string[]>([]);
  let opened = $state<string[]>([]);
  let note = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout>;
  let scanning = false;
  let disposed = false;
  let finished = false;

  const left = $derived(items.filter((i) => !found.includes(i.sha1)));
  const toOpen = $derived(left.filter((i) => !opened.includes(i.sha1)));

  function check(nowFound: string[]) {
    if (disposed || finished) return;
    found = [...new Set([...found, ...nowFound])];
    if (!left.length) {
      finished = true;
      clearTimeout(timer);
      timer = setTimeout(onDone, 600);
    }
  }

  async function scan() {
    if (disposed || finished || scanning || document.hidden) return;
    scanning = true;
    try {
      check(await api.scanDownloads(left));
    } catch (e) {
      note = String(e);
    } finally {
      scanning = false;
      if (!disposed && !finished && !document.hidden) timer = setTimeout(scan, 2000);
    }
  }

  function openOne(i: Missing) {
    api.openUrl(i.page).catch((e) => { note = String(e); });
    if (!opened.includes(i.sha1)) opened = [...opened, i.sha1];
  }

  function openBatch() {
    for (const i of toOpen.slice(0, BATCH)) openOne(i);
  }

  async function choose() {
    const picked = await open({ multiple: true, directory: false, title: t("downloads.chooseTitle") });
    const files = Array.isArray(picked) ? picked : picked ? [picked] : [];
    const got: string[] = [];
    for (const f of files) {
      const sha = await api.importDownload(f, left);
      if (sha) got.push(sha);
    }
    note = files.length && !got.length ? t("downloads.wrongFiles") : null;
    check(got);
  }

  onMount(() => {
    function visibility() {
      if (finished) return;
      clearTimeout(timer);
      if (!document.hidden) scan();
    }
    document.addEventListener("visibilitychange", visibility);
    scan();
    return () => {
      disposed = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  });
</script>

<Modal label={t("downloads.label")} wide>
    <h2>{t("downloads.title", { n: items.length })}</h2>
    <p class="lead">{t("downloads.lead")}</p>

    <div class="progress">
      <div class="bar"><div class="fill" style:width={`${(found.length / items.length) * 100}%`}></div></div>
      <span class="hint">{t("downloads.found", { found: found.length, total: items.length })}</span>
    </div>

    <div class="list">
      {#each items as i (i.sha1 + i.path)}
        {@const ok = found.includes(i.sha1)}
        <div class="item">
          <div class="who">
            <b>{i.name}</b>
            <span class="hint">{i.filename ?? i.path.split("/").pop()} · {size(i.size)}</span>
          </div>
          {#if ok}
            <span class="found"><Icon name="check" size={14} /> {t("downloads.foundOne")}</span>
          {:else}
            <button onclick={() => openOne(i)}>{opened.includes(i.sha1) ? t("downloads.openAgain") : t("downloads.open")}</button>
          {/if}
        </div>
      {/each}
    </div>

    {#if note}<p class="error">{note}</p>{/if}
    <div class="row end">
      <button class="ghost" onclick={onCancel}>{t("downloads.cancel")}</button>
      <button onclick={() => choose().catch((e) => (note = String(e)))}>{t("downloads.choose")}</button>
      {#if toOpen.length}
        <button class="primary" onclick={openBatch}>
          {toOpen.length > BATCH ? t("downloads.openBatchOf", { count: BATCH, total: toOpen.length }) : t("downloads.openBatch", { count: toOpen.length })}
        </button>
      {:else if left.length}
        <span class="hint">{t("downloads.waiting")}</span>
      {/if}
    </div>
</Modal>

<style>
  .lead { line-height: 1.5; margin: 0 0 14px; color: var(--ink); }
  .progress { display: flex; gap: 10px; align-items: center; margin-bottom: 10px; }
  .bar { flex: 1; height: 6px; background: var(--track); border-radius: var(--radius-pill); overflow: hidden; }
  .fill { height: 100%; background: var(--series-1); transition: width 0.3s; }
  .list { max-height: 46vh; overflow: auto; display: grid; gap: 6px; padding-right: 4px; }
  .item { display: flex; gap: 10px; align-items: center; padding: 8px 10px; border-bottom: 1px solid var(--hairline); }
  .who { flex: 1; display: grid; min-width: 0; }
  .who .hint { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .found { display: flex; gap: 4px; align-items: center; color: var(--live); font-size: 12.5px; }
  .end { justify-content: flex-end; margin-top: 16px; align-items: center; }
</style>
