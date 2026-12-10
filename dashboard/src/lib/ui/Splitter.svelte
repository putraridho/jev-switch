<!-- A draggable splitter between two panels (docs/ui-foundation.md, Splitter): a focusable
     window splitter (role="separator") that takes no width of its own. It sits in a zero
     track between the panels; its 8 px hit area straddles the boundary. Drag to resize,
     past the minimum to fold a collapsible panel away; double-click resets; ← / → move it
     16 px (Shift 64), Home and End go to the limits, Enter folds and restores. A folded
     panel leaves a tab on its edge: click it (or Enter) to bring the panel back.

       <Splitter label="Sessions column" controls="chat-sidebar" edge="start"
                 spec={panelSpecs.chat_sidebar} max={maxW} width={shown} {collapsed}
                 onchange={(next, persist) => …} onreset={() => …} /> -->
<script lang="ts">
  import {
    dragTo,
    keyTo,
    type PanelEdge,
    type PanelSpec,
    type SplitState,
  } from "./splitter";

  interface Props {
    /** The panel it resizes, e.g. "Sessions column" (named "Resize sessions column"). */
    label: string;
    /** The id of that panel. */
    controls: string;
    /** Which side of the splitter the panel is on. */
    edge: PanelEdge;
    spec: PanelSpec;
    /** The widest the panel may be now (its max, less what the window has no room for). */
    max: number;
    /** The width the panel shows, in CSS px. */
    width: number;
    collapsed: boolean;
    /** A new state; `persist` is false while a drag is still moving. */
    onchange: (next: SplitState, persist: boolean) => void;
    /** Double-click: back to the design's default width. */
    onreset: () => void;
  }

  const {
    label,
    controls,
    edge,
    spec,
    max,
    width,
    collapsed,
    onchange,
    onreset,
  }: Props = $props();

  let drag = $state<{
    x: number;
    start: SplitState;
    moved: boolean;
    last: SplitState;
  } | null>(null);

  const name = $derived(
    `Resize ${label.charAt(0).toLowerCase()}${label.slice(1)}`,
  );
  const valueText = $derived(
    collapsed
      ? `${label} hidden. Press Enter to show it.`
      : `${String(width)} pixels`,
  );

  function onpointerdown(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    const target = event.currentTarget;
    if (target instanceof HTMLElement) {
      target.setPointerCapture(event.pointerId);
      target.focus({ preventScroll: true });
    }
    const start = { width, collapsed };
    drag = { x: event.clientX, start, moved: false, last: start };
    document.documentElement.classList.add("fb-resizing");
  }

  function onpointermove(event: PointerEvent): void {
    if (drag === null) return;
    const delta = event.clientX - drag.x;
    if (!drag.moved && Math.abs(delta) < 3) return;
    drag.moved = true;
    drag.last = dragTo(drag.start, delta, edge, spec, max);
    onchange(drag.last, false);
  }

  function end(): void {
    if (drag === null) return;
    const { moved, last } = drag;
    drag = null;
    document.documentElement.classList.remove("fb-resizing");
    if (moved) onchange(last, true);
    else if (collapsed) onchange({ width, collapsed: false }, true);
  }

  function onkeydown(event: KeyboardEvent): void {
    const next = keyTo({ width, collapsed }, event, edge, spec, max);
    if (next === null) return;
    event.preventDefault();
    onchange(next, true);
  }

  // Svelte counts a separator as non-interactive, but a focusable window splitter is a
  // widget (WAI-ARIA): its focus and handlers are wired here.
  function wire(node: HTMLElement): { destroy: () => void } {
    node.tabIndex = 0;
    const reset = (): void => {
      onreset();
    };
    node.addEventListener("pointerdown", onpointerdown);
    node.addEventListener("pointermove", onpointermove);
    node.addEventListener("pointerup", end);
    node.addEventListener("pointercancel", end);
    node.addEventListener("lostpointercapture", end);
    node.addEventListener("dblclick", reset);
    node.addEventListener("keydown", onkeydown);
    return {
      destroy() {
        node.removeEventListener("pointerdown", onpointerdown);
        node.removeEventListener("pointermove", onpointermove);
        node.removeEventListener("pointerup", end);
        node.removeEventListener("pointercancel", end);
        node.removeEventListener("lostpointercapture", end);
        node.removeEventListener("dblclick", reset);
        node.removeEventListener("keydown", onkeydown);
      },
    };
  }
</script>

<div
  class="splitter"
  class:collapsed
  class:dragging={drag !== null}
  data-edge={edge}
  role="separator"
  use:wire
  aria-label={name}
  aria-controls={controls}
  aria-orientation="vertical"
  aria-valuenow={collapsed ? 0 : width}
  aria-valuemin={spec.collapsible ? 0 : spec.min}
  aria-valuemax={max}
  aria-valuetext={valueText}
  title={collapsed ? `Show ${label.toLowerCase()}` : undefined}
>
  <span class="line" aria-hidden="true"></span>
  <span class="grip" aria-hidden="true">
    {#if collapsed}
      <svg viewBox="0 0 8 12" class="chevron">
        <path d="M2.5 2 6 6l-3.5 4" />
      </svg>
    {/if}
  </span>
</div>

<style>
  /* The element is the hit area; the parent gives it a zero-width track. */
  .splitter {
    --hit: var(--space-2);
    position: relative;
    z-index: 2;
    align-self: stretch;
    width: var(--hit);
    min-height: 0;
    margin-inline: calc(var(--hit) / -2);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    cursor: col-resize;
    touch-action: none;
    user-select: none;
  }

  .splitter:focus {
    outline: none;
  }

  /* The hairline that lights up on hover, focus and while dragging. */
  .line {
    position: absolute;
    inset-block: 0;
    inset-inline-start: calc(50% - 1px);
    width: 2px;
    background: transparent;
    transition: background-color var(--duration-fast) var(--ease);
  }

  .grip {
    position: sticky;
    top: var(--space-6);
    display: flex;
    align-items: center;
    justify-content: center;
    width: 4px;
    height: var(--space-8);
    border-radius: var(--radius-pill);
    background: transparent;
    transition: background-color var(--duration-fast) var(--ease);
  }

  /* Hover appears after a beat, so passing the mouse over the edge does not flash it. */
  .splitter:hover .line {
    background: var(--color-rule);
    transition-delay: var(--duration-fast);
  }
  .splitter:hover .grip {
    background: var(--color-faint);
    transition-delay: var(--duration-fast);
  }

  .splitter:focus-visible .line,
  .splitter.dragging .line {
    background: var(--color-accent);
    transition-delay: 0ms;
  }
  .splitter:focus-visible .grip,
  .splitter.dragging .grip {
    background: var(--color-accent);
    transition-delay: 0ms;
  }

  /* Folded away: a tab on the edge says the panel is there to bring back. It lies on the
     side away from the (hidden) panel, so it never leaves the window. */
  .splitter.collapsed {
    --hit: var(--space-4);
    justify-content: flex-start;
    margin-inline: 0;
    padding-block-start: var(--space-6);
    cursor: pointer;
  }
  .splitter.collapsed[data-edge="end"] {
    margin-inline-start: calc(var(--hit) * -1);
  }
  .splitter.collapsed[data-edge="start"] {
    margin-inline-end: calc(var(--hit) * -1);
  }
  .splitter.collapsed .grip {
    width: var(--hit);
    height: calc(var(--space-8) + var(--space-2));
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-small);
    background: var(--color-paper);
    color: var(--color-muted);
  }
  .splitter.collapsed[data-edge="start"] .grip {
    border-inline-start: 0;
    border-start-start-radius: 0;
    border-end-start-radius: 0;
  }
  .splitter.collapsed[data-edge="end"] .grip {
    border-inline-end: 0;
    border-start-end-radius: 0;
    border-end-end-radius: 0;
  }
  .splitter.collapsed[data-edge="end"] .chevron {
    transform: scaleX(-1);
  }
  .splitter.collapsed:hover .grip {
    background: var(--color-hover);
    color: var(--color-ink);
  }
  .splitter.collapsed:focus-visible .grip {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: 1px;
    background: var(--color-paper);
    color: var(--color-ink);
  }
  .splitter.collapsed .line {
    display: none;
  }

  .chevron {
    width: 8px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: 1.5;
  }
</style>
