<!-- The list + detail layout shared by MCP servers, Skills and Permissions: the list, and
     beside it at wide+ the open detail (a drawer at wide and medium). At compact an open
     detail replaces the list (drill-in). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { viewport } from "../../../lib/viewport.svelte";
  import Splitter from "../../../lib/ui/Splitter.svelte";
  import { ResizablePanel } from "../../../lib/ui/resizable.svelte";
  import { cssVars } from "../../../lib/ui/css-vars";
  import { SETTINGS_CONTENT_MIN } from "../../../lib/ui/splitter";

  interface Props {
    /** The page head: above the list, so a wide+ detail starts level with the title. */
    head?: Snippet;
    children: Snippet;
    detail?: Snippet | null;
  }

  const { head, children, detail = null }: Props = $props();

  // Wide+: the inline detail is resizable (it closes with its ✕, so it does not fold).
  const side = new ResizablePanel("settings_detail");
  let layoutWidth = $state(0);
  const split = $derived(viewport.cls === "wideplus" && detail !== null);
  /** The space between the list and the detail (half on each side of the splitter). */
  const SPLIT_GAP = 24;
  $effect(() => {
    if (layoutWidth > 0)
      side.room = layoutWidth - SETTINGS_CONTENT_MIN - SPLIT_GAP;
  });
</script>

{#if viewport.compact && detail !== null}
  {@render detail()}
{:else}
  <div
    class="ws"
    class:split
    bind:clientWidth={layoutWidth}
    use:cssVars={{ "--settings-detail-w": side.css }}
  >
    <div class="list">
      {#if head}{@render head()}{/if}
      <div class="stack">{@render children()}</div>
    </div>
    {#if split}
      <Splitter
        label="Detail panel"
        controls="settings-detail"
        edge="end"
        spec={side.spec}
        max={side.max}
        width={side.width}
        collapsed={false}
        onchange={side.change}
        onreset={side.reset}
      />
    {/if}
    {#if detail !== null}<div
        class="side"
        id="settings-detail"
        bind:offsetWidth={side.measured}
      >
        {@render detail()}
      </div>{/if}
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
    min-width: 0;
    max-width: var(--settings-content-max);
  }

  .split .list {
    max-width: none;
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--panel-gap);
    min-width: 0;
  }

  .side {
    display: contents;
  }

  /* Half the gap on each side of the (zero-width) splitter. */
  .ws.split {
    gap: var(--space-3);
  }

  .split .side {
    position: sticky;
    top: calc(var(--header-stuck, 0px) + var(--space-7));
    display: block;
    flex: 0 0 var(--settings-detail-w, clamp(21.25rem, 38%, 26.25rem));
    min-width: 0;
  }
</style>
