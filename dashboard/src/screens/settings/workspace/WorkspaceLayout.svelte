<!-- The list + detail layout shared by MCP servers, Skills and Permissions: the list, and
     beside it at wide+ the open detail (a drawer at wide and medium). At compact an open
     detail replaces the list (drill-in). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { viewport } from "../../../lib/viewport.svelte";

  interface Props {
    children: Snippet;
    detail?: Snippet | null;
  }

  const { children, detail = null }: Props = $props();
</script>

{#if viewport.compact && detail !== null}
  {@render detail()}
{:else}
  <div class="ws" class:split={viewport.cls === "wideplus" && detail !== null}>
    <div class="list">{@render children()}</div>
    {#if detail !== null}<div class="side">{@render detail()}</div>{/if}
  </div>
{/if}

<style>
  .ws {
    display: flex;
    align-items: flex-start;
    gap: var(--space-6);
  }

  .list {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--panel-gap);
    min-width: 0;
    max-width: var(--settings-content-max);
  }

  .side {
    display: contents;
  }

  .split .side {
    position: sticky;
    top: var(--space-6);
    display: block;
    flex: 0 0 clamp(21.25rem, 38%, 26.25rem);
    min-width: 0;
  }
</style>
