<script lang="ts">
  import { api } from "./lib/api";
  import { t, currentLang } from "./lib/i18n";
  import { info, LICENSE_URL, REPO, SUPPORT_LINKS, WEBSITE } from "./lib/about";
  import { CONTACTS } from "./lib/contacts";
  import icon from "../src-tauri/icons/128x128@2x.png";

  let { onClose }: { onClose: () => void } = $props();
  let notices = $state<string | null>(null);
  let showNotices = $state(false);
  let noticesError = $state(false);
  const lang = currentLang();

  async function toggleNotices() {
    showNotices = !showNotices;
    if (showNotices && notices === null && !noticesError) {
      try {
        const text = (await import("../../THIRD_PARTY_NOTICES.md?raw")).default;
        if (text.trim()) notices = text;
        else noticesError = true;
      } catch {
        noticesError = true;
      }
    }
  }
</script>

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="modal" role="dialog" aria-label={t("app.about")}>
    <div class="head">
      <img src={icon} alt="" width="72" height="72" />
      <div>
        <h2>EasyLauncher</h2>
        <div class="hint">{t("about.version", { version: info.version })}</div>
        <div>{t("about.madeBy")} · <button class="ghost link" onclick={() => api.openUrl(WEBSITE)}>sakros.de</button></div>
      </div>
    </div>

    <div class="links">
      <button class="ghost link" onclick={() => api.openUrl(REPO)}>{t("about.source")}</button>
      <button class="ghost link" onclick={() => api.openUrl(LICENSE_URL)}>{t("about.license")}</button>
      {#each SUPPORT_LINKS as l}
        <button class="ghost link" onclick={() => api.openUrl(l.url)}>{t("about.support")}: {l.label}</button>
      {/each}
    </div>

    <p class="hint">{t("about.unofficial")}</p>

    <h3>{t("about.privacy")}</h3>
    <p class="hint">{t("about.privacyText")}</p>
    <ul class="contacts">
      {#each CONTACTS as c}<li><code>{c.host}</code> — {c.why[lang]}</li>{/each}
      <li>{t("about.privacyHubs")}</li>
    </ul>

    <button class="ghost link" onclick={toggleNotices}>{showNotices ? t("about.hideNotices") : t("about.showNotices")}</button>
    {#if showNotices}
      {#if noticesError}
        <p class="error">{t("about.noticesMissing")}</p>
      {:else}
        <pre class="notices" aria-label={t("about.notices")}>{notices ?? "…"}</pre>
      {/if}
    {/if}

    <div class="row end"><button onclick={onClose}>{t("about.close")}</button></div>
  </div>
</div>

<style>
  .head { display: flex; gap: 16px; align-items: center; margin-bottom: 14px; }
  .head img { border-radius: var(--radius-card); }
  .head h2 { margin: 0 0 2px; }
  .links { display: flex; flex-wrap: wrap; gap: 4px 14px; margin-bottom: 10px; }
  .link { color: var(--accent-text); padding: 2px 0; }
  h3 { margin: 16px 0 6px; font: var(--text-section-label); color: var(--ink-secondary); }
  p { margin: 0 0 8px; line-height: 1.45; }
  .contacts { margin: 0 0 10px; padding-left: 18px; font-size: 12.5px; line-height: 1.6; color: var(--ink-secondary); }
  .contacts code { font-family: var(--font-mono); color: var(--ink); user-select: text; }
  .notices {
    max-height: 260px; overflow: auto; white-space: pre-wrap; font-size: 11px; line-height: 1.4; margin: 6px 0 0;
    background: var(--surface-card); border: 1px solid var(--hairline); border-radius: var(--radius-md); padding: 10px;
    font-family: var(--font-mono); user-select: text;
  }
  .end { justify-content: flex-end; margin-top: 18px; }
</style>
