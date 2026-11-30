<!-- A keycap (Settings v3 Keyboard): DM Mono, 1 px rule with a 2 px bottom edge, 24 tall,
     radius 5. One key per cap; write a chord as caps side by side ("Ctrl" "+") and a range
     with words between ("1" to "5"). `spoken` names a key whose glyph a screen reader would
     not say well ("," → "comma"). -->
<script lang="ts">
  interface Props {
    key: string;
    spoken?: string;
    /** Dimmed with its row (single keys while the switch is off). */
    dimmed?: boolean;
  }

  const { key, spoken, dimmed = false }: Props = $props();
</script>

{#if spoken === undefined}
  <kbd class:dimmed>{key}</kbd>
{:else}
  <kbd class:dimmed
    ><span aria-hidden="true">{key}</span><span class="spoken">{spoken}</span
    ></kbd
  >
{/if}

<style>
  kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    min-width: var(--keycap-h);
    height: var(--keycap-h);
    padding-inline: var(--space-2);
    color: var(--color-ink);
    background: var(--color-paper);
    border: var(--rule) solid var(--color-rule);
    border-bottom-width: var(--keycap-edge);
    border-radius: var(--radius-keycap);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    white-space: nowrap;
  }

  .spoken {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .spoken {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .dimmed {
    opacity: var(--dim-opacity);
  }

  @media (forced-colors: active) {
    kbd {
      border-color: currentColor;
    }
  }
</style>
