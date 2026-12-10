<!-- A scope group of a workspace list (Settings v3): a paper panel whose header names the
     group and the file it lives in, an optional purpose, then its rows edge to edge. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import TruncatedText from "../../../lib/ui/TruncatedText.svelte";

  interface Props {
    title: string;
    file?: string;
    purpose?: string;
    /** A chip after the title ("Read only"). */
    tag?: string;
    children: Snippet;
  }

  const { title, file = "", purpose = "", tag, children }: Props = $props();

  const uid = $props.id();
</script>

<section class="group" aria-labelledby="{uid}-title">
  <div class="head">
    <h2 class="title" id="{uid}-title">
      <span>{title}</span>
      {#if tag !== undefined}<span class="tag">{tag}</span>{/if}
      {#if file !== ""}<span class="file">
          <span class="sr-only">in </span><TruncatedText
            text={file}
            middle
            mono
          />
        </span>{/if}
    </h2>
    {#if purpose !== ""}<p class="purpose">{purpose}</p>{/if}
  </div>
  <ul class="rows">
    {@render children()}
  </ul>
</section>

<style>
  .group {
    min-width: 0;
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    padding: var(--panel-head-top) var(--panel-pad) var(--space-3-5);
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

  .title > span:first-child {
    flex-shrink: 0;
  }

  .file {
    min-width: 0;
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight);
  }

  .tag {
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    height: 1.25rem;
    padding-inline: var(--space-1-75);
    color: var(--color-muted);
    background: var(--color-chip);
    border-radius: var(--radius-pill);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
  }

  .purpose {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .rows {
    margin: 0;
    padding: 0;
    list-style: none;
    border-top: var(--rule) solid var(--color-rule);
  }

  .rows > :global(li + li) {
    border-top: var(--rule) solid var(--color-rule);
  }

  .rows > :global(li:last-child .item-row) {
    border-bottom-left-radius: var(--radius-panel);
    border-bottom-right-radius: var(--radius-panel);
  }
</style>
