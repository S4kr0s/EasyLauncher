<script lang="ts">
  import Modal from "./Modal.svelte";
  import { onDestroy, onMount } from "svelte";
  import { api, type Account, type DeviceCode } from "./lib/api";
  import Icon from "./Icon.svelte";
  import { t } from "./lib/i18n";

  let { onClose }: { onClose: () => void } = $props();
  let accounts = $state<Account[]>([]);
  let msAvailable = $state(false);
  let offlineName = $state("");
  let error = $state<string | null>(null);
  let code = $state<DeviceCode | null>(null);
  let timer: ReturnType<typeof setTimeout>;
  let disposed = false;

  async function load(change?: Promise<void>) {
    try { await change; const r = await api.listAccounts(); accounts = r.accounts; msAvailable = r.microsoftAvailable; }
    catch (e) { error = String(e); }
  }
  onMount(() => load());
  onDestroy(() => { disposed = true; clearTimeout(timer); });

  async function signIn() {
    error = null;
    try {
      const cur = await api.msLoginStart();
      if (disposed) return;
      code = cur;
      api.openUrl(cur.verificationUri).catch((e) => { error = String(e); });
      const deadline = Date.now() + cur.expiresIn * 1000;
      const poll = async () => {
        if (code !== cur || disposed) return;
        if (Date.now() > deadline) { error = t("accounts.expired"); code = null; return; }
        try {
          if (await api.msLoginPoll(cur.deviceCode)) { code = null; await load(); return; }
        } catch (e) { error = String(e); code = null; return; }
        if (code === cur && !disposed) timer = setTimeout(poll, cur.interval * 1000);
      };
      timer = setTimeout(poll, cur.interval * 1000);
    } catch (e) { code = null; error = String(e); }
  }

  async function addOffline() {
    error = null;
    try { await api.addOffline(offlineName); offlineName = ""; await load(); }
    catch (e) { error = String(e); }
  }
</script>

<Modal label={t("accounts.title")} {onClose} closeLabel={t("accounts.done")}>
  <h2>{t("accounts.title")}</h2>
  {#each accounts as a (a.id)}
    <div class="acc" class:on={a.active}>
      <div class="avatar ph">{a.name.slice(0, 1).toUpperCase()}</div>
      <div class="who"><b>{a.name}</b><span class="hint">{a.kind === "microsoft" ? t("accounts.microsoft") : t("accounts.offline")}</span></div>
      {#if a.active}<span class="badge ok"><Icon name="check" size={13} /> {t("accounts.active")}</span>
      {:else}<button onclick={() => load(api.selectAccount(a.id))}>{t("accounts.use")}</button>{/if}
      <button class="ghost" title={t("accounts.remove")} aria-label={t("accounts.removeName", { name: a.name })} onclick={() => load(api.removeAccount(a.id))}><Icon name="x" size={14} /></button>
    </div>
  {/each}

  {#if code}
    <div class="code">
      <p>{t("accounts.enterCode")}</p>
      <div class="big">{code.userCode}</div>
      <div class="row">
        <button onclick={() => navigator.clipboard.writeText(code!.userCode)}>{t("accounts.copyCode")}</button>
        <button onclick={() => api.openUrl(code!.verificationUri)}>{t("accounts.openAgain")}</button>
        <span class="hint">{t("accounts.waiting")}</span>
      </div>
    </div>
  {:else}
    <div class="add">
      {#if msAvailable}<button class="primary" onclick={signIn}>{t("accounts.signIn")}</button>
      {:else}<p class="hint">{t("accounts.noMicrosoft")}</p>{/if}
      <form class="row" onsubmit={(e) => { e.preventDefault(); addOffline(); }}>
        <input placeholder={t("accounts.offlineName")} bind:value={offlineName} maxlength="16" />
        <button disabled={!offlineName}>{t("accounts.addOffline")}</button>
      </form>
    </div>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
</Modal>

<style>
  .acc { display: flex; gap: 10px; align-items: center; padding: 10px; border-bottom: 1px solid var(--hairline); margin-bottom: 6px; }
  .acc.on { background: var(--surface-tile-hover); }
  .avatar { width: 32px; height: 32px; border-radius: 6px; }
  .badge { display: flex; gap: 4px; align-items: center; font-size: 12.5px; }
  .add { display: grid; gap: 12px; margin-top: 14px; }
  .code { margin-top: 14px; padding: 14px; border: 1px solid var(--hairline); border-radius: var(--radius-md); background: var(--surface-tile); }
  .code p { margin: 0 0 10px; line-height: 1.45; }
  .code .big { font-size: 30px; font-weight: 800; letter-spacing: 0.18em; font-family: var(--font-mono); margin-bottom: 10px; user-select: text; }
</style>
