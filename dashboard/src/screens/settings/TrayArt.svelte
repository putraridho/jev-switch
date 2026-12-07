<!-- What the tray does (Startup & tray): a small picture of a panel with Flashboard's icon
     and its menu, then the words. Without a tray the picture fades and says so. -->
<script lang="ts">
  import StatusChip from "../../lib/ui/StatusChip.svelte";
  import Glyph from "./Glyph.svelte";

  interface Props {
    available: boolean;
  }

  const { available }: Props = $props();
</script>

<div class="art">
  <div class="picture" class:gone={!available} aria-hidden="true">
    <div class="panel">
      <span class="app"></span><span class="app"></span><span class="app"
      ></span>
      <span class="icon"><Glyph page="providers" size={12} /></span>
      <span class="time">9:41</span>
    </div>
    <div class="menu">
      <span>Open Flashboard</span>
      <span class="muted">Claude 62% · Codex 31%</span>
      <span class="quit">Quit</span>
    </div>
  </div>
  <div class="words">
    <p>
      In the tray, Flashboard keeps checking your providers and can still notify
      you. Its menu shows the numbers at a glance, opens the window, and quits.
    </p>
    {#if available}
      <StatusChip kind="ok" label="A tray is available on this system." />
    {:else}
      <StatusChip
        kind="off"
        label="No tray here, so the window stays a normal window."
      />
    {/if}
  </div>
</div>

<style>
  .art {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-3-5) 0 var(--space-4);
    border-bottom: var(--rule) solid var(--color-rule);
  }

  .picture {
    display: flex;
    flex: 0 0 13.75rem;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-2-5);
    background: var(--color-desk);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile);
  }

  .gone {
    opacity: 0.5;
  }

  .panel {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    height: 1.375rem;
    padding-inline: var(--space-2);
    background: var(--color-chip);
    border-radius: var(--radius-keycap);
  }

  .app {
    width: 0.5rem;
    height: 0.5rem;
    background: var(--color-faint);
    border-radius: var(--radius-2);
    opacity: 0.6;
  }

  .icon {
    display: flex;
    padding: var(--space-half);
    border-radius: var(--radius-small);
    box-shadow: 0 0 0 1.5px var(--color-ink);
  }

  .icon :global(.glyph) {
    color: var(--color-ink);
  }

  .gone .icon {
    box-shadow: 0 0 0 1.5px var(--color-faint);
  }

  .time {
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-10);
  }

  .menu {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    align-self: flex-end;
    width: 7.5rem;
    padding: var(--space-1-5) var(--space-2);
    background: var(--color-paper);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
    font-size: var(--text-axis);
    line-height: var(--line-normal);
  }

  .muted {
    color: var(--color-muted);
  }

  .quit {
    padding-top: var(--space-1);
    border-top: var(--rule) solid var(--color-rule);
  }

  .words {
    display: flex;
    flex: 1 1 14rem;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .words p {
    color: var(--color-muted);
    line-height: var(--text-sm-line);
  }

  @media (--compact) {
    .art {
      flex-direction: column;
      align-items: stretch;
    }
    .picture {
      flex-basis: auto;
    }
  }

  .words :global(.chip) {
    font-size: var(--text-sm);
    white-space: normal;
  }

  .words :global(.chip .label) {
    white-space: normal;
  }
</style>
