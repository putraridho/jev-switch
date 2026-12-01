<!-- What the tray does (Startup & tray): a small picture of a panel with Flashboard's icon
     and its menu, then the words. Without a tray the picture fades and says so. -->
<script lang="ts">
  import StatusChip from "../../lib/ui/StatusChip.svelte";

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
      <span class="icon"
        ><svg width="12" height="12" viewBox="0 0 12 12"
          ><circle cx="2" cy="2" r="1.2" /><circle
            cx="6"
            cy="2"
            r="1.2"
          /><circle cx="10" cy="2" r="1.2" /><circle
            cx="2"
            cy="6"
            r="1.2"
          /><circle cx="6" cy="6" r="1.2" /><circle
            cx="2"
            cy="10"
            r="1.2"
          /></svg
        ></span
      >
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
    padding: var(--space-3) 0 var(--space-4);
    border-bottom: var(--rule) solid var(--color-rule);
  }

  .picture {
    display: flex;
    flex: 0 1 13.75rem;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 11rem;
    padding: var(--space-2);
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
    border-radius: var(--radius-small);
    opacity: 0.6;
  }

  .icon {
    display: flex;
    padding: calc(var(--space-1) / 2);
    border: 1.5px solid var(--color-ink);
    border-radius: var(--radius-small);
    fill: var(--color-ink);
  }

  .gone .icon {
    border-color: var(--color-faint);
  }

  .time {
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
  }

  .menu {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    align-self: flex-end;
    width: 7.5rem;
    padding: var(--space-1) var(--space-2);
    background: var(--color-paper);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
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
  }

  .words :global(.chip) {
    font-size: var(--text-sm);
    white-space: normal;
  }

  .words :global(.chip .label) {
    white-space: normal;
  }
</style>
