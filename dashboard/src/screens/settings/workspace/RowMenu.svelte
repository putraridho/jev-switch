<!-- A row's ⋯ menu (Settings v3 workspace rows): Reload, Copy command, Remove… A popover
     under the button, or a bottom sheet at compact. Arrows, Home and End move; Esc closes
     and focus goes back to ⋯. -->
<script lang="ts">
  import { tick } from "svelte";
  import type { MenuItem } from "../../../lib/components/primitives/display";
  import { pushEscape } from "../../../lib/escape";
  import BottomSheet from "../../../lib/ui/BottomSheet.svelte";
  import { viewport } from "../../../lib/viewport.svelte";

  interface Props {
    /** What the menu is for (a server, skill or rule name). */
    name: string;
    items: readonly MenuItem[];
    /** Shown in full (selected or hovered row), else faint until hover or focus. */
    strong?: boolean;
    /** Draw the ⋯ button. Compact rows end in › instead and open the sheet on a long
        press (the row's context menu); the drill-in page has the same actions. */
    trigger?: boolean;
    /** Whether the menu is open (bindable, so the row can open it). */
    open?: boolean;
  }

  let {
    name,
    items,
    strong = false,
    trigger = true,
    open = $bindable(false),
  }: Props = $props();

  const uid = $props.id();
  let button = $state<HTMLButtonElement | null>(null);
  let menu = $state<HTMLElement | null>(null);

  function entries(): HTMLElement[] {
    const found: HTMLElement[] = [];
    for (const node of menu?.querySelectorAll('[role="menuitem"]') ?? [])
      if (node instanceof HTMLElement) found.push(node);
    return found;
  }

  async function show(): Promise<void> {
    open = true;
    await tick();
    entries()[0]?.focus();
  }

  function close(): void {
    open = false;
    button?.focus();
  }

  function move(event: KeyboardEvent): void {
    const list = entries();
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
    if (!open || viewport.compact) return;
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

  function pick(item: MenuItem): void {
    open = false;
    button?.focus();
    item.onselect();
  }
</script>

<span class="wrap" hidden={!trigger}>
  <button
    type="button"
    class="more text"
    class:strong
    class:open
    bind:this={button}
    aria-label="More actions for {name}"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open && !viewport.compact ? uid : undefined}
    onclick={() => {
      if (open) close();
      else void show();
    }}
  >
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <circle cx="3.5" cy="8" r="1.2" /><circle cx="8" cy="8" r="1.2" /><circle
        cx="12.5"
        cy="8"
        r="1.2"
      />
    </svg>
  </button>
  {#if open && !viewport.compact}
    <div
      class="box"
      role="menu"
      id={uid}
      aria-label="Actions for {name}"
      tabindex="-1"
      bind:this={menu}
      onkeydown={move}
    >
      {#each items as item (item.label)}
        {#if item.separated}<div class="separator" role="separator"></div>{/if}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          class:destructive={item.destructive}
          onclick={() => {
            pick(item);
          }}
        >
          {item.label}
        </button>
      {/each}
    </div>
  {/if}
</span>
{#if open && viewport.compact}
  <BottomSheet v3 label={name} onclose={close}>
    <div class="sheet" role="menu" aria-label="Actions for {name}">
      {#each items as item, at (item.label)}
        <button
          type="button"
          role="menuitem"
          class:destructive={item.destructive}
          {...at === 0 ? { "data-autofocus": "" } : {}}
          onclick={() => {
            pick(item);
          }}
        >
          {item.label}
        </button>
      {/each}
    </div>
  </BottomSheet>
{/if}

<style>
  .wrap {
    position: relative;
    display: inline-flex;
  }

  .wrap[hidden] {
    display: none;
  }

  .more {
    min-width: var(--control-sm-h);
    min-height: var(--control-sm-h);
    padding: 0;
    color: var(--color-muted);
    opacity: 0.55;
  }

  .more svg {
    fill: currentColor;
  }

  .more.strong,
  .more.open,
  .more:focus-visible,
  :global(.item-row:hover) .more {
    opacity: 1;
  }

  .box {
    position: absolute;
    top: calc(100% + var(--space-1));
    right: 0;
    z-index: 5;
    width: min(13rem, calc(100vw - 2 * var(--space-4)));
    padding: var(--space-1);
    background: var(--color-paper);
    border: var(--outline) solid var(--color-rule);
    border-radius: var(--radius-tile);
    box-shadow: var(--elev-menu);
  }

  .box button {
    justify-content: flex-start;
    width: 100%;
    padding-inline: var(--space-3);
    border: 0;
    border-radius: var(--radius-small);
    font-weight: var(--text-md-weight);
    text-align: start;
    scale: 1;
  }

  .box button:focus-visible {
    background: var(--color-hover);
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .separator {
    height: var(--rule);
    margin-block: var(--space-1);
    background: var(--color-rule);
  }

  .sheet {
    display: flex;
    flex-direction: column;
  }

  .sheet button {
    justify-content: flex-start;
    min-height: var(--space-12);
    padding-inline: var(--space-3);
    border: 0;
    border-top: var(--rule) solid var(--color-rule);
    border-radius: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-md-weight);
  }

  .destructive {
    color: var(--color-alert);
  }
</style>
