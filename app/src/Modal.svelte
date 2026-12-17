<script lang="ts">
  import type { Snippet } from "svelte";
  let { label, children, onClose, closeLabel, wide = false }: {
    label: string; children: Snippet; onClose?: () => void; closeLabel?: string; wide?: boolean;
  } = $props();
</script>

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose?.()}>
  <div class="modal" class:wide role="dialog" aria-label={label}>
    {@render children()}
    {#if onClose}<div class="row end"><button onclick={onClose}>{closeLabel}</button></div>{/if}
  </div>
</div>

<style>
  .wide { width: min(640px, 92vw); }
  .end { justify-content: flex-end; margin-top: 18px; }
</style>
