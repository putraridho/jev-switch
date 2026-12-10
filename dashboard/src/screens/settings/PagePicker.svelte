<!-- The page picker of Settings at medium (520–899): "Group / Page ▾" opens a grouped menu
     of the nine pages; search sits on the right. -->
<script lang="ts">
  import { tick } from "svelte";
  import { pushEscape } from "../../lib/escape";
  import {
    groupLabel,
    groups,
    pages,
    type PageKey,
  } from "../../lib/settings/pages";
  import { homeShort } from "../../lib/format";
  import { chat } from "../../lib/stores/chat.svelte";
  import Glyph from "./Glyph.svelte";
  import SearchField from "./SearchField.svelte";
  import { navMeta } from "./status.svelte";
  import StatusMark from "./StatusMark.svelte";

  interface Props {
    current: PageKey;
    ongo: (page: PageKey) => void;
  }

  const { current, ongo }: Props = $props();

  const uid = $props.id();
  const folder = $derived(homeShort(chat.state.workspace));
  let open = $state(false);
  let button = $state<HTMLButtonElement | null>(null);
  let menu = $state<HTMLElement | null>(null);

  function items(): HTMLElement[] {
    const found: HTMLElement[] = [];
    for (const node of menu?.querySelectorAll('[role="menuitemradio"]') ?? [])
      if (node instanceof HTMLElement) found.push(node);
    return found;
  }

  async function show(): Promise<void> {
    open = true;
    await tick();
    const list = items();
    (
      list.find((item) => item.getAttribute("aria-checked") === "true") ??
      list[0]
    )?.focus();
  }

  function close(): void {
    open = false;
    button?.focus();
  }

  function move(event: KeyboardEvent): void {
    const list = items();
    const at = list.findIndex((item) => item === document.activeElement);
    const last = list.length - 1;
    let next: number;
    if (event.key === "ArrowDown") next = at >= last ? 0 : at + 1;
    else if (event.key === "ArrowUp") next = at <= 0 ? last : at - 1;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = last;
    else {
      if (event.key === "Tab") open = false;
      return;
    }
    event.preventDefault();
    list[next]?.focus();
  }

  $effect(() => {
    if (!open) return;
    function outside(event: PointerEvent): void {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (menu?.contains(target) === true || button?.contains(target) === true)
        return;
      open = false;
    }
    window.addEventListener("pointerdown", outside);
    const pop = pushEscape("disclosure", () => {
      close();
      return true;
    });
    return () => {
      window.removeEventListener("pointerdown", outside);
      pop();
    };
  });
</script>

<div class="bar">
  <div class="picker">
    <button
      type="button"
      class="trigger"
      class:open
      bind:this={button}
      aria-haspopup="menu"
      aria-expanded={open}
      aria-controls={open ? uid : undefined}
      onclick={() => {
        if (open) close();
        else void show();
      }}
    >
      <Glyph page={current} />
      <span class="group">{groupLabel(current)}</span>
      <span class="slash" aria-hidden="true">/</span>
      <span class="page">{pages[current].title}</span>
      <span class="caret" aria-hidden="true">{open ? "▴" : "▾"}</span>
    </button>
    {#if open}
      <div
        class="menu"
        role="menu"
        id={uid}
        aria-label="Settings pages"
        tabindex="-1"
        bind:this={menu}
        onkeydown={move}
      >
        {#each groups as group (group.key)}
          <div class="menu-group" role="group" aria-label={group.label}>
            <span class="menu-label" aria-hidden="true">
              {group.label}{#if group.key === "workspace"}<span
                  class="menu-folder"
                >
                  {folder}
                </span>{/if}
            </span>
            {#each group.pages as page (page)}
              {@const meta = navMeta(page)}
              <button
                type="button"
                role="menuitemradio"
                aria-checked={page === current}
                tabindex="-1"
                class="menu-item"
                onclick={() => {
                  close();
                  ongo(page);
                }}
              >
                <Glyph {page} />
                <span class="name">{pages[page].title}</span>
                <span class="meta">
                  {#if meta.mark !== null}<StatusMark kind={meta.mark} />{/if}
                  {#if meta.count !== null}<span
                      class:mono={page === "diagnostics"}
                    >
                      {meta.count}
                    </span>{/if}
                </span>
              </button>
            {/each}
          </div>
        {/each}
      </div>
    {/if}
  </div>
  <div class="search"><SearchField hint={false} /></div>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding-bottom: var(--space-5);
  }

  .picker {
    position: relative;
    flex: 0 1 auto;
    min-width: 0;
  }

  .trigger {
    gap: var(--space-2-5);
    max-width: 100%;
    min-height: 2.25rem;
    padding-inline: var(--space-3);
    background: var(--color-paper);
    border-color: var(--color-rule);
    border-radius: var(--radius-tile);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
  }

  .trigger.open {
    border-color: var(--color-ink);
  }

  .group {
    flex-shrink: 0;
    color: var(--color-muted);
  }

  .slash {
    color: var(
      --color-border-strong
    ); /* a decorative glyph (aria-hidden), faint */
  }

  .page {
    min-width: 0;
    overflow: hidden;
    font-weight: var(--text-md-weight-strong);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .caret {
    margin-inline-start: var(--space-1);
    color: var(--color-muted);
    font-size: var(--text-axis);
  }

  .search {
    flex: 0 0 13.75rem;
    margin-inline-start: auto;
  }

  @media (--medium-narrow) {
    .search {
      flex-basis: 10rem;
    }
  }

  .menu {
    position: absolute;
    top: calc(100% + 0.375rem);
    left: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: var(--space-2-5);
    width: min(18.75rem, calc(100vw - 2 * var(--space-6)));
    padding: var(--space-2);
    background: var(--color-paper);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
    box-shadow: var(--elev-menu);
    animation-name: fb-fade-in;
    animation-duration: var(--duration-base);
  }

  .menu-group {
    display: flex;
    flex-direction: column;
    gap: var(--rule);
  }

  .menu-label {
    display: flex;
    gap: var(--space-2);
    padding: var(--space-half) var(--space-2) var(--space-1);
    line-height: var(--line-normal);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight-strong);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .menu-folder {
    font-family: var(--font-mono);
    font-weight: var(--text-md-weight);
  }

  .menu-item {
    justify-content: flex-start;
    gap: var(--space-2-5);
    min-height: var(--control-h);
    padding-inline: var(--space-2);
    border: 0;
    border-radius: var(--radius-control);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
  }

  .menu-item :global(.glyph) {
    color: var(--color-muted);
  }

  .menu-item[aria-checked="true"] {
    background: var(--color-selected);
    font-weight: var(--text-md-weight-strong);
  }

  .menu-item:focus-visible {
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .name {
    flex: 1;
    text-align: start;
  }

  .meta {
    display: inline-flex;
    gap: var(--space-1);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
</style>
