<!-- A panel (Settings v3 3): a titled, bordered paper group on the desk tone. 1 px rule,
     radius 10, no shadow. Header padding 16 / 20 / 4 (14 / 14 / 4 at compact): title 15/600/22, a one-line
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
    action?: Snippet | undefined;
    /** A glyph before the title (a search result's page). */
    icon?: Snippet;
    /** A rule under the header, edge to edge, 10 below it (a list or result group). */
    ruled?: boolean;
    children: Snippet;
  }

  const {
    title,
    purpose,
    level = 2,
    action,
    icon,
    ruled = false,
    children,
  }: Props = $props();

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
            class="title"
          >
            {#if icon}{@render icon()}{/if}{title}
          </svelte:element>{/if}
        {#if purpose !== undefined}<p class="purpose">{purpose}</p>{/if}
      </div>
      {#if action}<div class="action">{@render action()}</div>{/if}
    </div>
  {/if}
  <div class="body" class:ruled>{@render children()}</div>
</section>

<style>
  .panel {
    min-width: 0;
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    /* 16 above the title (14 at compact), 4 under the purpose. */
    padding: var(--panel-head-top) var(--panel-pad) var(--space-1);
  }

  .body {
    display: flex;
    flex-direction: column;
    padding-inline: var(--panel-pad);
  }

  .ruled {
    margin-top: var(--space-2-5);
    border-top: var(--rule) solid var(--color-rule);
  }

  .text {
    flex: 1 1 12rem;
    min-width: 0;
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    margin: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-wordmark-weight);
    line-height: var(--line-22);
  }

  .purpose {
    margin-top: var(--space-half);
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .action {
    flex-shrink: 0;
  }
</style>
