<!-- The overflow menu (S38): a hairline box, 32 px items, separators, an optional key hint,
     a destructive item in the alert colour. Opens from its own button; arrows move, `Esc`
     and an outside click close, and focus returns to the button. -->
<script lang="ts">
  import { tick } from "svelte";
  import { pushEscape } from "../../escape";
  import type { MenuItem } from "./display";

  interface Props {
    /** The button's visible word. */
    label: string;
    items: readonly MenuItem[];
    /** Drawn in place of the word (e.g. "⋯"); the word stays the accessible name. */
    glyph?: string;
    /** Which edge the list lines up with. */
    align?: "start" | "end";
  }

  const { label, items, glyph, align = "start" }: Props = $props();

  const uid = $props.id();
  let open = $state(false);
  let button = $state<HTMLButtonElement | null>(null);
  let menu = $state<HTMLElement | null>(null);

  function entries(): readonly HTMLElement[] {
    const found: HTMLElement[] = [];
    for (const node of menu?.querySelectorAll('[role="menuitem"]') ?? []) {
      if (node instanceof HTMLElement) found.push(node);
    }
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
    if (!open) return;
    function outside(event: PointerEvent): void {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (menu?.contains(target) === true) return;
      if (button?.contains(target) === true) return;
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

<div class="menu">
  <button
    type="button"
    bind:this={button}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open ? uid : undefined}
    aria-label={glyph === undefined ? undefined : label}
    title={glyph === undefined ? undefined : label}
    class:glyph={glyph !== undefined}
    onclick={() => {
      if (open) close();
      else void show();
    }}
    >{#if glyph === undefined}{label}{:else}<span aria-hidden="true"
        >{glyph}</span
      >{/if}</button
  >
  {#if open}
    <!-- Compact: the menu is a bottom sheet over a scrim (system-menu-compact.png). -->
    <div class="sheet-scrim" aria-hidden="true"></div>
    <div
      class="box"
      class:end={align === "end"}
      role="menu"
      id={uid}
      aria-label={label}
      tabindex="-1"
      bind:this={menu}
      onkeydown={move}
    >
      <p class="sheet-label" aria-hidden="true">{label}</p>
      {#each items as item (item.label)}
        {#if item.separated}<div class="separator" role="separator"></div>{/if}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          class:destructive={item.destructive}
          onclick={() => {
            close();
            item.onselect();
          }}
        >
          <span>{item.label}</span>
          {#if item.shortcut !== undefined}<kbd aria-hidden="true"
              >{item.shortcut}</kbd
            >{/if}
        </button>
      {/each}
      <button type="button" class="cancel" tabindex="-1" onclick={close}
        >Cancel</button
      >
    </div>
  {/if}
</div>

<style>
  .menu {
    position: relative;
    display: inline-block;
  }

  .box {
    position: absolute;
    top: calc(100% + var(--space-1));
    left: 0;
    z-index: 3;
    width: min(var(--menu-w), calc(100vw - 2 * var(--space-4)));
    padding: var(--space-1);
    background: var(--color-paper);
    border: var(--outline) solid var(--color-rule);
    border-radius: var(--radius-dialog);
    box-shadow: var(--elev-menu);
  }

  .sheet-scrim,
  .sheet-label,
  .box .cancel {
    display: none;
  }

  .box.end {
    right: 0;
    left: auto;
  }

  .glyph {
    min-width: var(--hit-min);
    padding-inline: 0;
    border-color: transparent;
  }

  .box button {
    display: flex;
    justify-content: space-between;
    width: 100%;
    padding-inline: var(--space-3);
    border: 0;
    border-radius: var(--radius-small);
    font-weight: var(--text-sm-weight);
    text-align: left;
    scale: 1;
  }

  .box button:focus-visible {
    background: var(--color-hover);
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .destructive {
    color: var(--color-alert);
  }

  kbd {
    color: var(--color-text-2);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
  }

  .separator {
    height: var(--rule);
    margin-block: var(--space-1);
    background: var(--color-rule);
  }

  @media (--compact) {
    .sheet-scrim {
      position: fixed;
      inset: 0;
      z-index: 20;
      display: block;
      background: var(--color-scrim);
    }
    .box,
    .box.end {
      position: fixed;
      inset: auto 0 0;
      z-index: 21;
      width: auto;
      max-height: var(--sheet-max-h);
      overflow-y: auto;
      padding: var(--space-6) var(--space-2) var(--space-3);
      border: none;
      border-radius: var(--radius-panel) var(--radius-panel) 0 0;
      box-shadow: var(--elev-menu);
      animation: fb-slide-in-bottom var(--duration-spring-firm)
        var(--ease-spring-firm);
    }
    /* The handle. */
    .box::before {
      content: "";
      position: absolute;
      top: var(--space-2);
      left: 50%;
      width: var(--sheet-handle-w);
      height: var(--sheet-handle-h);
      translate: -50% 0;
      background: var(--color-rule);
      border-radius: var(--radius-pill);
    }
    .sheet-label {
      display: block;
      margin: 0;
      padding: 0 var(--space-3) var(--space-2);
      overflow: hidden;
      color: var(--color-muted);
      font-size: var(--text-micro);
      line-height: var(--text-micro-line);
      white-space: nowrap;
      text-overflow: ellipsis;
    }
    .box button {
      min-height: calc(var(--row-h) + var(--space-1));
      font-size: var(--text-md);
    }
    .separator {
      margin-inline: var(--space-3);
    }
    .box .cancel {
      display: flex;
      justify-content: center;
      margin-block-start: var(--space-2);
      border: var(--outline) solid var(--color-border-strong);
      border-radius: var(--radius-control);
      font-weight: var(--text-sm-weight-strong);
    }
  }

  @media (forced-colors: active) {
    .separator {
      border-top: var(--rule) solid currentColor;
    }
  }
</style>
