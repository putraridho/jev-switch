<!-- A list banner (Settings v3 Reload): progress while reloading, then the result in green
     (or red), with a 3 px bar of its tone and an optional action on the right. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    tone?: "ink" | "added" | "alert";
    children: Snippet;
    action?: Snippet;
  }

  const { tone = "ink", children, action }: Props = $props();
</script>

<div class="banner {tone}" role="status">
  <span class="text">{@render children()}</span>
  {#if action}{@render action()}{/if}
</div>

<style>
  .banner {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2-5);
    padding: var(--space-2-5) var(--space-3-5);
    background: var(--color-paper);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile);
    box-shadow: inset var(--bar-selected) 0 0 var(--color-ink);
    font-size: var(--text-sm);
    line-height: var(--line-19);
  }

  .added {
    box-shadow: inset var(--bar-selected) 0 0 var(--color-added);
  }

  .alert {
    box-shadow: inset var(--bar-selected) 0 0 var(--color-alert);
  }

  .text {
    flex: 1;
    min-width: 0;
  }
</style>
