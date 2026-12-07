<!-- The running turn as a constellation in the rail's "This turn": every step a star whose
     shape says its kind (a round star for a read, a sparkle for an edit, a six-point star
     for a new file, a diamond for a command, a ring for a search, a cross for the web, a
     speck for task-list bookkeeping, a red X when it failed), sized by the lines it changed,
     joined in time order by faint lines. The layout is seeded by the turn, so stars never
     jump as the turn grows (chat/starmap.ts). No labels are drawn: a step's card shows on
     hover, focus or tap.

     Zoom with the wheel, a pinch, the − and + buttons or the − and + keys; drag to pan;
     Shift-drag, the turn button or R to rotate; double-click, the reset button or 0 to fit
     it again. Expand opens it in a dialog with a legend. Arrow keys walk the stars in
     order. A visually hidden list says the same in words. SVG and CSS only: nothing runs
     while it is idle (a running step pulses in CSS; still under reduced motion). -->
<script lang="ts">
  import Dialog from "../../ui/Dialog.svelte";
  import DiffCount from "../../ui/DiffCount.svelte";
  import TruncatedText from "../../ui/TruncatedText.svelte";
  import { prefersReducedMotion } from "../../gl/palette";
  import {
    LEGEND,
    fitView,
    layoutStars,
    panBy,
    rotateAt,
    starRadius,
    starShape,
    starStatus,
    starWords,
    starsOf,
    toScreen,
    viewTransform,
    zoomAt,
    type Point,
    type Star,
    type ViewState,
  } from "../../chat/starmap";
  import type { ChatToolCall } from "../../ipc/chat-bindings/ChatToolCall";
  import TurnStars from "./TurnStars.svelte";

  interface Props {
    tools: readonly ChatToolCall[];
    /** The turn is still running. */
    live?: boolean;
    /** Seeds the layout: the same turn always draws the same picture. */
    seed: string;
    /** The large view inside the dialog. */
    expanded?: boolean;
  }

  const { tools, live = false, seed, expanded = false }: Props = $props();

  const uid = $props.id();
  const stars = $derived(starsOf(tools, live));
  const points = $derived(layoutStars(stars.length, seed));
  const latest = $derived(stars.length - 1);

  let width = $state(0);
  let height = $state(0);
  /** The user moved the view; until then it keeps fitting the turn as it grows. */
  let touched = $state(false);
  let view = $state<ViewState>({ zoom: 1, x: 0, y: 0, angle: 0 });
  let focused = $state<number | null>(null);
  let hovered = $state<number | null>(null);
  /** A star whose card stays open (tapped or pressed). */
  let pinned = $state<number | null>(null);
  let rover = $state(0);
  let open = $state(false);
  let frame = $state<HTMLDivElement | null>(null);

  const fitted = $derived(
    width > 0 && height > 0 ? fitView(points, width, height) : null,
  );
  $effect(() => {
    if (!touched && fitted !== null) view = fitted;
  });
  $effect(() => {
    // The newest star is the one Tab reaches first.
    if (focused === null) rover = Math.max(0, latest);
  });

  const shown = $derived(hovered ?? focused ?? pinned);
  const card = $derived.by(() => {
    if (shown === null) return null;
    const star = stars[shown];
    const point = points[shown];
    if (star === undefined || point === undefined) return null;
    return { star, at: toScreen(point, view) };
  });

  /** A star keeps about its size on screen as the view zooms; the spacing grows. */
  const starScale = $derived(
    Math.min(1.8, Math.max(0.7, view.zoom)) / view.zoom,
  );
  const degrees = $derived((view.angle * 180) / Math.PI);
  const trail = $derived(
    points.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" "),
  );

  const centre = (): Point => ({ x: width / 2, y: height / 2 });

  // Buttons and keys glide to their target in a few frames; reduced motion jumps.
  let glide = 0;
  function moveTo(target: ViewState): void {
    touched = true;
    cancelAnimationFrame(glide);
    if (prefersReducedMotion()) {
      view = target;
      return;
    }
    const from = view;
    const start = performance.now();
    const step = (now: number): void => {
      const t = Math.min(1, (now - start) / 180);
      const k = 1 - (1 - t) ** 3;
      view = {
        zoom: from.zoom + (target.zoom - from.zoom) * k,
        x: from.x + (target.x - from.x) * k,
        y: from.y + (target.y - from.y) * k,
        angle: from.angle + (target.angle - from.angle) * k,
      };
      if (t < 1) glide = requestAnimationFrame(step);
    };
    glide = requestAnimationFrame(step);
  }
  const zoomIn = (): void => {
    moveTo(zoomAt(view, 1.4, centre()));
  };
  const zoomOut = (): void => {
    moveTo(zoomAt(view, 1 / 1.4, centre()));
  };
  const turn = (): void => {
    moveTo(rotateAt(view, Math.PI / 8, centre()));
  };
  function reset(): void {
    if (fitted === null) return;
    moveTo(fitted);
    touched = false;
  }

  function focusStar(index: number): void {
    rover = Math.min(latest, Math.max(0, index));
    const star = frame?.querySelector(`[data-star="${String(rover)}"]`);
    if (star instanceof SVGGElement) star.focus();
  }

  /** Wheel, pinch, drag, Shift-drag, double-click and the view keys, on the frame. Bound
   * here rather than as attributes: the wheel must be able to stop the page scrolling. */
  function gestures(node: HTMLElement) {
    /** The pointers down on the frame, by id (two make a pinch). */
    let pointers: { id: number; at: Point }[] = [];
    const down_ = (): Point[] => pointers.map((p) => p.at);
    const hold = (id: number, at: Point): void => {
      pointers = [...pointers.filter((p) => p.id !== id), { id, at }];
    };
    let pinch: { distance: number } | null = null;
    const local = (e: { clientX: number; clientY: number }): Point => {
      const box = node.getBoundingClientRect();
      return { x: e.clientX - box.left, y: e.clientY - box.top };
    };
    const wheel = (e: WheelEvent): void => {
      e.preventDefault();
      touched = true;
      view = zoomAt(view, Math.exp(-e.deltaY * 0.0015), local(e));
    };
    const down = (e: PointerEvent): void => {
      if (e.button !== 0) return;
      // The buttons keep their clicks: capturing would send them to the frame.
      if (e.target instanceof Element && e.target.closest("button")) return;
      hold(e.pointerId, local(e));
      node.setPointerCapture(e.pointerId);
      const held = down_();
      const a = held[0];
      const b = held[1];
      if (held.length === 2 && a && b)
        pinch = { distance: Math.hypot(a.x - b.x, a.y - b.y) };
    };
    const move = (e: PointerEvent): void => {
      const before = pointers.find((p) => p.id === e.pointerId)?.at;
      if (before === undefined) return;
      const now = local(e);
      hold(e.pointerId, now);
      touched = true;
      const held = down_();
      if (held.length === 2 && pinch !== null) {
        const a = held[0];
        const b = held[1];
        if (!a || !b) return;
        const distance = Math.hypot(a.x - b.x, a.y - b.y);
        if (pinch.distance > 0)
          view = zoomAt(view, distance / pinch.distance, {
            x: (a.x + b.x) / 2,
            y: (a.y + b.y) / 2,
          });
        pinch = { distance };
        return;
      }
      if (e.shiftKey) {
        const c = centre();
        const a0 = Math.atan2(before.y - c.y, before.x - c.x);
        const a1 = Math.atan2(now.y - c.y, now.x - c.x);
        view = rotateAt(view, a1 - a0, c);
      } else view = panBy(view, now.x - before.x, now.y - before.y);
    };
    const up = (e: PointerEvent): void => {
      pointers = pointers.filter((p) => p.id !== e.pointerId);
      if (down_().length < 2) pinch = null;
    };
    const keys = (e: KeyboardEvent): void => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const at = focused ?? rover;
      const actions: Record<string, () => void> = {
        "+": zoomIn,
        "=": zoomIn,
        "-": zoomOut,
        r: turn,
        R: turn,
        "0": reset,
        ArrowRight: () => {
          focusStar(at + 1);
        },
        ArrowDown: () => {
          focusStar(at + 1);
        },
        ArrowLeft: () => {
          focusStar(at - 1);
        },
        ArrowUp: () => {
          focusStar(at - 1);
        },
        Home: () => {
          focusStar(0);
        },
        End: () => {
          focusStar(latest);
        },
      };
      const act = actions[e.key];
      if (act === undefined) return;
      e.preventDefault();
      act();
    };
    node.addEventListener("wheel", wheel, { passive: false });
    node.addEventListener("pointerdown", down);
    node.addEventListener("pointermove", move);
    node.addEventListener("pointerup", up);
    node.addEventListener("pointercancel", up);
    node.addEventListener("dblclick", reset);
    node.addEventListener("keydown", keys);
    return {
      destroy: () => {
        node.removeEventListener("wheel", wheel);
        node.removeEventListener("pointerdown", down);
        node.removeEventListener("pointermove", move);
        node.removeEventListener("pointerup", up);
        node.removeEventListener("pointercancel", up);
        node.removeEventListener("dblclick", reset);
        node.removeEventListener("keydown", keys);
        cancelAnimationFrame(glide);
      },
    };
  }

  /** Keeps `width` and `height` to the frame's size (nothing to measure without a
   * ResizeObserver, as in tests: the picture is then left out). */
  function measure(node: HTMLElement) {
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      width = node.clientWidth;
      height = node.clientHeight;
    });
    observer.observe(node);
    return {
      destroy: () => {
        observer.disconnect();
      },
    };
  }

  /** Puts the card beside its star, kept inside the frame (CSSOM: no style attribute). */
  function placeCard(node: HTMLElement, at: Point) {
    const set = (p: Point): void => {
      const box = node.parentElement;
      const w = node.offsetWidth;
      const h = node.offsetHeight;
      const maxX = (box?.clientWidth ?? 0) - w - 4;
      const below = p.y - h - 12 < 0;
      node.style.left = `${String(Math.max(4, Math.min(maxX, p.x - w / 2)))}px`;
      node.style.top = `${String(below ? p.y + 12 : p.y - h - 12)}px`;
    };
    set(at);
    return { update: set };
  }

  const shapeOf = (star: Star): string =>
    starShape(star.state === "failed" ? "failed" : star.kind, starRadius(star));
</script>

{#snippet legend()}
  <ul class="legend" aria-label="What the stars mean">
    {#each LEGEND as item (item.kind)}
      <li>
        <svg viewBox="-8 -8 16 16" width="16" height="16" aria-hidden="true"
          ><path
            class="glyph"
            data-kind={item.kind}
            d={starShape(item.kind, item.kind === "bookkeeping" ? 3 : 6)}
          /></svg
        >{item.label}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="stars" class:expanded>
  <div
    class="frame"
    role="group"
    aria-label={`This turn's ${String(stars.length)} steps as stars. Arrow keys move between steps, plus and minus zoom, R turns, 0 fits.`}
    aria-describedby="{uid}-list"
    bind:this={frame}
    use:measure
    use:gestures
  >
    {#if width > 0 && height > 0}
      <svg {width} {height} viewBox="0 0 {width} {height}" aria-hidden="false">
        <g transform={viewTransform(view)}>
          <polyline class="trail" points={trail} />
          {#each stars as star, i (i)}
            {@const p = points[i]}
            {#if p}
              <!-- A star is a button: it pins its card (a tap on a touch screen); focus walks
                   the stars (roving tabindex). -->
              <g
                class="star"
                class:latest={i === latest}
                data-kind={star.state === "failed" ? "failed" : star.kind}
                data-state={star.state}
                data-star={i}
                role="button"
                aria-label={starWords(star, stars.length)}
                aria-pressed={pinned === i}
                tabindex={i === rover ? 0 : -1}
                transform="translate({p.x.toFixed(1)} {p.y.toFixed(
                  1,
                )}) rotate({(-degrees).toFixed(2)}) scale({starScale.toFixed(
                  3,
                )})"
                onfocus={() => {
                  focused = i;
                  rover = i;
                }}
                onblur={() => {
                  focused = null;
                }}
                onpointerenter={() => {
                  hovered = i;
                }}
                onclick={() => {
                  pinned = pinned === i ? null : i;
                }}
                onkeydown={(e: KeyboardEvent) => {
                  if (e.key !== "Enter" && e.key !== " ") return;
                  e.preventDefault();
                  pinned = pinned === i ? null : i;
                }}
                onpointerleave={() => {
                  hovered = null;
                }}
              >
                <circle class="hit" r="9" />
                {#if i === latest}<circle
                    class="halo"
                    r={starRadius(star) + 4}
                  />{/if}
                <path d={shapeOf(star)} />
              </g>
            {/if}
          {/each}
        </g>
      </svg>
    {/if}
    {#if card}
      <div class="card" aria-hidden="true" use:placeCard={card.at}>
        <span class="card-head"
          ><strong>{card.star.verb}</strong><span class="step"
            >{card.star.index + 1}/{stars.length}</span
          ></span
        >
        {#if card.star.target}
          <span class="target"
            ><TruncatedText text={card.star.target} middle mono /></span
          >
        {/if}
        {#if card.star.added + card.star.removed > 0 || starStatus(card.star)}
          <span class="card-foot">
            {#if card.star.added + card.star.removed > 0}<DiffCount
                added={card.star.added}
                removed={card.star.removed}
              />{/if}
            {#if starStatus(card.star)}<span
                class="status"
                data-state={card.star.state}
                data-exit={card.star.exit}>{starStatus(card.star)}</span
              >{/if}
          </span>
        {/if}
      </div>
    {/if}
    <div class="controls">
      <button
        type="button"
        class="icon"
        aria-label="Zoom out"
        title="Zoom out (−)"
        onclick={zoomOut}>−</button
      >
      <button
        type="button"
        class="icon"
        aria-label="Zoom in"
        title="Zoom in (+)"
        onclick={zoomIn}>+</button
      >
      <button
        type="button"
        class="icon"
        aria-label="Turn"
        title="Turn (R, or Shift-drag)"
        onclick={turn}>⟳</button
      >
      <button
        type="button"
        class="icon"
        aria-label="Fit"
        title="Fit (0, or double-click)"
        onclick={reset}>⤢</button
      >
      {#if !expanded}
        <button
          type="button"
          class="icon"
          aria-label="Expand"
          title="Expand"
          onclick={() => {
            open = true;
          }}>⛶</button
        >
      {/if}
    </div>
  </div>
  {#if expanded}{@render legend()}{/if}
  <ol class="visually-hidden" id="{uid}-list">
    {#each stars as star, i (i)}
      <li>{starWords(star, stars.length)}</li>
    {/each}
  </ol>
</div>

{#if open}
  <div class="wide">
    <Dialog
      title="This turn"
      onclose={() => {
        open = false;
      }}
    >
      <TurnStars {tools} {live} {seed} expanded />
      {#snippet actions()}
        <button
          type="button"
          data-autofocus
          onclick={() => {
            open = false;
          }}>Close</button
        >
      {/snippet}
    </Dialog>
  </div>
{/if}

<style>
  .stars {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .frame {
    position: relative;
    height: calc(var(--space-12) * 3.6);
    margin-inline: calc(var(--space-2) * -1);
    overflow: hidden;
    background: var(--color-desk);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .frame:active {
    cursor: grabbing;
  }
  .expanded .frame {
    height: min(60vh, calc(var(--space-12) * 10));
    margin-inline: 0;
  }
  svg {
    display: block;
  }
  .trail {
    fill: none;
    stroke: var(--color-faint);
    stroke-width: 1;
    stroke-opacity: 0.45;
    vector-effect: non-scaling-stroke;
  }
  .star {
    outline: none;
    cursor: pointer;
  }
  .star path,
  .glyph {
    fill: var(--color-ink);
    fill-opacity: 0.72;
    fill-rule: evenodd;
  }
  .star.latest path {
    fill-opacity: 1;
  }
  .star[data-kind="read"] path,
  .glyph[data-kind="read"],
  .star[data-kind="search"] path,
  .glyph[data-kind="search"] {
    fill: var(--color-muted);
  }
  .star[data-kind="bookkeeping"] path,
  .glyph[data-kind="bookkeeping"] {
    fill: var(--color-faint);
  }
  .star[data-kind="failed"] path,
  .glyph[data-kind="failed"] {
    fill: var(--color-alert);
    fill-opacity: 1;
  }
  .star[data-state="done"][data-kind="command"] path {
    fill: var(--color-added);
  }
  .hit {
    fill: transparent;
  }
  .halo {
    fill: none;
    stroke: var(--color-ink);
    stroke-opacity: 0.35;
    stroke-width: 1;
  }
  .star:focus-visible .halo,
  .star:focus-visible .hit {
    stroke: var(--color-accent);
    stroke-width: 1.5;
    stroke-opacity: 1;
  }
  .star[data-state="running"] path {
    animation: twinkle var(--duration-slow) var(--ease) infinite alternate;
  }
  @keyframes twinkle {
    to {
      fill-opacity: 0.25;
    }
  }
  .card {
    position: absolute;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-width: min(18rem, calc(100% - var(--space-2)));
    padding: var(--space-2) var(--space-3);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
    background: var(--color-paper);
    box-shadow: var(--elev-menu);
    color: var(--color-ink);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    pointer-events: none;
  }
  .card-head {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .step {
    color: var(--color-muted);
    font-variant-numeric: tabular-nums;
  }
  .target {
    display: flex;
    min-width: 0;
  }
  .card-foot {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
  }
  .status {
    color: var(--color-muted);
    font-family: var(--font-mono);
  }
  .status[data-exit="0"] {
    color: var(--color-added);
  }
  .status[data-state="failed"] {
    color: var(--color-alert);
    font-weight: var(--text-sm-weight-strong);
  }
  .controls {
    position: absolute;
    inset-block-end: var(--space-1);
    inset-inline-end: var(--space-1);
    display: flex;
    gap: calc(var(--space-1) / 2);
    opacity: 0;
    transition: opacity var(--duration-fast) var(--ease);
  }
  .frame:hover .controls,
  .frame:focus-within .controls,
  .expanded .controls {
    opacity: 1;
  }
  .controls button {
    display: inline-grid;
    place-items: center;
    width: calc(var(--space-6) - var(--space-1));
    height: calc(var(--space-6) - var(--space-1));
    min-height: 0;
    padding: 0;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-small);
    background: var(--color-paper);
    color: var(--color-ink);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .legend li {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }
  .wide {
    --dialog-w: 48rem;
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    .star[data-state="running"] path {
      animation: none;
    }
  }
</style>
