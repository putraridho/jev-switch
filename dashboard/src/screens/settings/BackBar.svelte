<!-- The compact drill-in bar (Settings v3): sticky, "‹ Settings" (or "‹ MCP servers" from
     a detail) on the left and ✓ Saved on the right. -->
<script lang="ts">
  import SavedTag from "./SavedTag.svelte";

  interface Props {
    to: string;
    onback: () => void;
  }

  const { to, onback }: Props = $props();
</script>

<div class="bar">
  <button type="button" class="back text" data-back onclick={onback}>
    <span class="chev" aria-hidden="true">‹</span>{to}
  </button>
  <span class="grow"></span>
  <SavedTag />
</div>

<style>
  .bar {
    position: sticky;
    top: var(--header-stuck, 0);
    z-index: 3;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--header-bar-h);
    margin-inline: calc(-1 * var(--settings-x));
    padding-inline: var(--settings-x);
    background: var(--color-desk);
  }

  .back {
    gap: var(--space-1);
    min-height: var(--hit-min);
    margin-inline-start: calc(-1 * var(--space-2));
    color: var(--color-text);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
  }

  .chev {
    color: var(--color-muted);
    font-size: var(--text-title);
    line-height: var(--text-micro-line);
  }

  .grow {
    flex: 1;
  }
</style>
