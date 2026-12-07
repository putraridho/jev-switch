<!-- A page's head (Settings v3): the serif title, its purpose, the folder it applies to on
     workspace pages, and on the right ✓ Saved and the page actions. Once the head scrolls
     away, a 52 px sticky bar keeps the title, ✓ Saved and the actions in reach. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { groupLabel, pages, type PageKey } from "../../lib/settings/pages";
  import { viewport } from "../../lib/viewport.svelte";
  import SavedTag from "./SavedTag.svelte";
  import ScopeLine from "./ScopeLine.svelte";

  interface Props {
    page: PageKey;
    scope?: boolean;
    actions?: Snippet;
  }

  const { page, scope = false, actions }: Props = $props();

  let head = $state<HTMLElement | null>(null);
  let condensed = $state(false);

  $effect(() => {
    if (head === null || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver((entries) => {
      const entry = entries[0];
      if (entry !== undefined)
        condensed = !entry.isIntersecting && entry.boundingClientRect.top < 0;
    });
    observer.observe(head);
    return () => {
      observer.disconnect();
    };
  });
</script>

{#if condensed && !viewport.compact}
  <div class="condensed">
    <span class="c-title" aria-hidden="true">{pages[page].title}</span>
    <span class="c-group" aria-hidden="true">in {groupLabel(page)}</span>
    <span class="grow"></span>
    <SavedTag />
    {#if actions}<span class="actions">{@render actions()}</span>{/if}
  </div>
{/if}
<header class="head" bind:this={head}>
  <div class="text">
    <h1 id="view-title" tabindex="-1">{pages[page].title}</h1>
    <p class="purpose">{pages[page].purpose}</p>
    {#if scope}<div class="scope"><ScopeLine lead /></div>{/if}
  </div>
  {#if !viewport.compact || actions}
    <div class="side">
      {#if !viewport.compact}<SavedTag />{/if}
      {#if actions}{@render actions()}{/if}
    </div>
  {/if}
</header>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-4);
    padding-bottom: var(--space-5);
  }

  .text {
    display: flex;
    flex: 1 1 15rem;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  /* 40 at wide and up, 34 at medium, 30 at compact and in a short window. */
  h1 {
    font-family: var(--font-serif);
    font-size: var(--settings-title);
    font-weight: var(--title-xl-weight);
    line-height: var(--line-title);
    letter-spacing: -0.0125rem;
  }

  h1:focus {
    outline: none;
  }

  h1:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
  }

  .purpose {
    color: var(--color-muted);
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }

  .scope {
    display: flex;
    min-width: 0;
    margin-top: var(--space-1);
  }

  .side {
    display: flex;
    flex-shrink: 0;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    max-width: 100%;
  }

  .condensed {
    position: sticky;
    top: var(--header-stuck, 0);
    z-index: 3;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: 3.25rem;
    margin-bottom: calc(-1 * 3.25rem);
    background: var(--color-desk);
    border-bottom: var(--rule) solid var(--color-rule);
    box-shadow: var(--elev-sticky);
    animation-name: fb-fade-in;
    animation-duration: var(--duration-base);
  }

  .c-title {
    font-size: var(--text-wordmark);
    font-weight: var(--text-wordmark-weight);
  }

  .c-group {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .grow {
    flex: 1;
  }

  .actions {
    display: flex;
    gap: var(--space-2);
  }

  @media (--compact) {
    .head {
      flex-wrap: nowrap;
      align-items: flex-start;
    }
    .text {
      flex-basis: 0;
    }
  }

  @media (--short) {
    .head {
      padding-bottom: var(--space-3-5);
    }
  }
</style>
