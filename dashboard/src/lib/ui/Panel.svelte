<!-- A panel (Settings v3 3): a titled, bordered paper group on the desk tone. 1 px rule,
     radius 10, no shadow, padding 20 (14 at compact). Header: title 15/600, a one-line
     purpose (13, muted) and an optional action on the right. Rows inside are divided by
     hairlines (SettingRow does that); panels stack with `--panel-gap` between them (use
     PanelStack, or `display: grid; gap: var(--panel-gap)`). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title?: string;
    purpose?: string;
    /** The heading level of the title (2 by default). */
    level?: 2 | 3;
    /** A button or link on the right of the header (Check all, Refresh, Open ›). */
    action?: Snippet;
    children: Snippet;
  }

  const { title, purpose, level = 2, action, children }: Props = $props();

  const uid = $props.id();
</script>

<section
  class="panel"
  aria-labelledby={title === undefined ? undefined : `${uid}-title`}
>
  {#if title !== undefined || action}
    <div class="head">
      <div class="text">
        {#if title !== undefined}<svelte:element
            this={`h${String(level)}`}
            id="{uid}-title"
            class="title">{title}</svelte:element
          >{/if}
        {#if purpose !== undefined}<p class="purpose">{purpose}</p>{/if}
      </div>
      {#if action}<div class="action">{@render action()}</div>{/if}
    </div>
  {/if}
  {@render children()}
</section>

<style>
  .panel {
    min-width: 0;
    padding: var(--panel-pad);
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    margin-bottom: var(--space-2);
  }

  .text {
    flex: 1 1 12rem;
    min-width: 0;
  }

  .title {
    margin: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-wordmark-weight);
    line-height: var(--text-md-line);
  }

  .purpose {
    margin-top: var(--space-1);
    color: var(--color-muted);
  }

  .action {
    flex-shrink: 0;
  }
</style>
