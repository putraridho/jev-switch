<!-- The overflow menu (S38): a hairline box, 32 px items, separators, an optional key hint,
     a destructive item in the alert colour. Opens from its own button, or at the pointer as a
     context menu (`openAt`). It floats above every panel, kept inside the window. Arrows move,
     an item's key runs it, `Esc`, an outside click or a scroll close it, and focus returns to
     the button. -->
<script lang="ts">
  import { tick } from "svelte";
  import { pushEscape } from "../../escape";
  import { cssVars } from "../../ui/css-vars";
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
  /** Where the box sits in the window, once measured. */
  let at = $state<{ top: number; left: number } | null>(null);
  /** The pointer a context menu opened at; `null` when it opened from the button. */
  let point: { x: number; y: number } | null = null;

  /** Pixels kept between the box and the window's edge, and between the box and its button. */
  const EDGE = 8;
  const GAP = 4;

  function entries(): readonly HTMLElement[] {
    const found: HTMLElement[] = [];
    for (const node of menu?.querySelectorAll('[role="menuitem"]') ?? []) {
      if (node instanceof HTMLElement) found.push(node);
    }
    return found;
  }

  /** The popover API is there (not in jsdom, nor in an old WebKitGTK, where the fixed layer
   * still escapes the list's clipping). */
  const topLayerAvailable = "popover" in HTMLElement.prototype;

  /** Lifts the menu into the top layer, above every panel's clipping and stacking. */
  function topLayer(node: HTMLElement): void {
    if (topLayerAvailable) node.showPopover();
  }

  function clamp(value: number, size: number, room: number): number {
    return Math.max(EDGE, Math.min(value, room - size - EDGE));
  }

  function place(): void {
    if (menu === null) return;
    const width = menu.offsetWidth;
    const height = menu.offsetHeight;
    let left: number;
    let top: number;
    if (point !== null) {
      left =
        point.x + width > window.innerWidth - EDGE ? point.x - width : point.x;
      top =
        point.y + height > window.innerHeight - EDGE
          ? point.y - height
          : point.y;
    } else if (button !== null) {
      const rect = button.getBoundingClientRect();
      left = align === "end" ? rect.right - width : rect.left;
      // No room to the left (a narrow column at the window's edge): open rightwards instead.
      if (left < EDGE) left = rect.left;
      top = rect.bottom + GAP;
      if (top + height > window.innerHeight - EDGE)
        top = rect.top - GAP - height;
    } else {
      return;
    }
    at = {
      top: clamp(top, height, window.innerHeight),
      left: clamp(left, width, window.innerWidth),
    };
  }

  /** Opens the list; the first item takes focus only when a key opened it. */
  async function show(
    fromKeyboard: boolean,
    from: { x: number; y: number } | null = null,
  ): Promise<void> {
    point = from;
    at = null;
    open = true;
    await tick();
    place();
    // A hidden box cannot take focus: wait for it to be shown where it belongs.
    await tick();
    if (fromKeyboard) entries()[0]?.focus();
    else menu?.focus();
  }

  /** Opens the menu as a context menu at a pointer position (window coordinates). */
  export function openAt(x: number, y: number): void {
    void show(false, { x, y });
  }

  function byKey(key: string): MenuItem | undefined {
    if (key.length !== 1) return undefined;
    const wanted = key.toLowerCase();
    return items.find((item) => item.shortcut?.toLowerCase() === wanted);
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
    else if (
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey &&
      byKey(event.key)
    ) {
      event.preventDefault();
      const item = byKey(event.key);
      close();
      item?.onselect();
      return;
    } else {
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
    function dismiss(event: Event): void {
      const target = event.target;
      if (target instanceof Node && menu?.contains(target) === true) return;
      open = false;
    }
    window.addEventListener("pointerdown", outside);
    window.addEventListener("scroll", dismiss, true);
    window.addEventListener("resize", dismiss);
    const pop = pushEscape("disclosure", () => {
      close();
      return true;
    });
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("scroll", dismiss, true);
      window.removeEventListener("resize", dismiss);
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
    onclick={(event) => {
      if (open) close();
      else void show(event.detail === 0);
    }}
  >
    {#if glyph === undefined}{label}{:else}<span aria-hidden="true">
        {glyph}
      </span>{/if}
  </button>
  {#if open}
    <div
      class="layer"
      popover={topLayerAvailable ? "manual" : undefined}
      use:topLayer
    >
      <!-- Compact: the menu is a bottom sheet over a scrim (system-menu-compact.png). -->
      <div class="sheet-scrim" aria-hidden="true"></div>
      <div
        class="box"
        class:placed={at !== null}
        use:cssVars={{
          "--menu-top": at === null ? undefined : `${String(at.top)}px`,
          "--menu-left": at === null ? undefined : `${String(at.left)}px`,
        }}
        role="menu"
        id={uid}
        aria-label={label}
        tabindex="-1"
        bind:this={menu}
        onkeydown={move}
      >
        <p class="sheet-label" aria-hidden="true">{label}</p>
        {#each items as item (item.label)}
          {#if item.separated}<div
              class="separator"
              role="separator"
            ></div>{/if}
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
            {#if item.shortcut !== undefined}<kbd aria-hidden="true">
                {item.shortcut}
              </kbd>{/if}
          </button>
        {/each}
        <button type="button" class="cancel" tabindex="-1" onclick={close}>
          Cancel
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .menu {
    position: relative;
    display: inline-block;
  }

  /* The top-layer host: invisible and click-through; only the box and the scrim take input. */
  .layer {
    position: fixed;
    inset: 0;
    width: auto;
    height: auto;
    margin: 0;
    padding: 0;
    overflow: visible;
    background: transparent;
    border: 0;
    pointer-events: none;
  }

  .layer > * {
    pointer-events: auto;
  }

  .box {
    position: fixed;
    top: var(--menu-top, 0);
    left: var(--menu-left, 0);
    z-index: 30;
    visibility: hidden;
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

  .box.placed {
    visibility: visible;
  }

  .box:focus {
    outline: none;
  }

  .glyph[aria-expanded="true"] {
    background: var(--color-hover);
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
    .box {
      position: fixed;
      inset: auto 0 0;
      z-index: 21;
      visibility: visible;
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
