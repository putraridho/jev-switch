<!-- Where a workspace detail or Add form opens (Settings v3, layout per width): an inline
     panel beside the list at wide+, a right drawer over a scrim at wide and medium, and a
     drill-in page at compact (the back bar says "‹ MCP servers"). Same body each time:
     title with ✕, content, and a footer with Remove… on the left in danger style and the
     other actions on the right. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import IconButton from "../../../lib/components/primitives/IconButton.svelte";
  import Drawer from "../../../lib/ui/Drawer.svelte";
  import { viewport } from "../../../lib/viewport.svelte";

  interface Props {
    title: string;
    /** A name (mono) rather than a sentence (serif at compact). */
    mono?: boolean;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
  }

  const { title, mono = true, onclose, children, footer }: Props = $props();

  const uid = $props.id();
  const mode = $derived(
    viewport.cls === "wideplus"
      ? "inline"
      : viewport.compact
        ? "page"
        : "drawer",
  );
</script>

{#snippet body()}
  <div class="body">{@render children()}</div>
  {#if footer}<div class="footer">{@render footer()}</div>{/if}
{/snippet}

{#snippet card()}
  <aside class="inline" aria-labelledby="{uid}-title">
    <div class="head">
      <h2 class="title" class:mono id="{uid}-title">{title}</h2>
      <IconButton label="Close" icon="close" quiet onclick={onclose} />
    </div>
    {@render body()}
  </aside>
{/snippet}

{#if mode === "inline"}
  {@render card()}
{:else if mode === "drawer"}
  <Drawer label={title} bare {onclose}>
    <div class="in-drawer">{@render card()}</div>
  </Drawer>
{:else}
  <div class="page">
    <h1 class="page-title" class:mono id="view-title" tabindex="-1">{title}</h1>
    <div class="page-panel">{@render children()}</div>
    {#if footer}<div class="footer stacked">{@render footer()}</div>{/if}
  </div>
{/if}

<style>
  .inline {
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  /* SettingsV3 DetailShell: 18 / 20 around the body, 18 between its blocks; the title
     18/600 (a name: mono 17/500) on a 24 line, ✕ 28 square at the right. */
  .head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2-5);
    padding: var(--space-4-5) var(--panel-pad) 0;
  }

  .head :global(button) {
    flex-shrink: 0;
    color: var(--color-muted);
    width: var(--control-sm-h);
    min-width: var(--control-sm-h);
    height: var(--control-sm-h);
    min-height: var(--control-sm-h);
  }

  .title {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: var(--text-18);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--space-6);
    overflow-wrap: anywhere;
  }

  .title.mono {
    font-family: var(--font-mono);
    font-size: var(--text-17);
    font-weight: var(--text-sm-weight-strong);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-4-5);
    padding: var(--space-4-5) var(--panel-pad) var(--panel-pad);
  }

  /* In a drawer the card fills the height, its footer at the bottom. */
  .in-drawer {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .in-drawer .inline {
    flex: 1;
    min-height: 0;
  }

  .in-drawer .body {
    flex: 1;
    overflow-y: auto;
  }

  .footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-3-5) var(--panel-pad);
    border-top: var(--rule) solid var(--color-rule);
  }

  .footer :global(.lead) {
    margin-inline-end: auto;
  }

  /* Compact drill-in: the title (a sentence in the serif at 28, a name in mono 20/500),
     14 below it, then the panel (18 above its first block, 16 under its last, 18
     between) and the footer under a rule. */
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .page-title {
    margin-bottom: calc(0.875rem - var(--space-4));
    font-family: var(--font-serif);
    font-size: var(--text-28);
    font-weight: var(--title-xl-weight);
    line-height: var(--line-drill);
    overflow-wrap: anywhere;
  }

  .page-title.mono {
    font-family: var(--font-mono);
    font-size: var(--text-20);
    font-weight: var(--text-sm-weight-strong);
  }

  .page-title:focus {
    outline: none;
  }

  .page-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-4-5);
    padding: var(--space-4-5) var(--panel-pad) var(--space-4);
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .stacked {
    flex-direction: column-reverse;
    padding: var(--space-4) 0 0;
  }

  .stacked :global(button) {
    width: 100%;
    min-height: var(--control-h);
  }

  .stacked :global(.lead) {
    margin-inline-end: 0;
  }
</style>
