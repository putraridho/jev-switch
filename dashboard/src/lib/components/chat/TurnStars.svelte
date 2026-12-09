<!-- The running turn as a star map (design A+B, "atlas constellations"): a quiet paper
     plate in a faint frame, time running left to right. Consecutive steps of one family
     merge into one mark sized by how many steps it holds: a circle to look, a square to
     write, a triangle to act; a failed step is a red triangle, and the running step is the
     only mark with a soft pulsing halo. Each mark sits in a small cluster of dust sized by
     its steps, and exactly one dotted line links each mark to the next in time, across
     phases too ("lines are links", DESIGN: Flashboard 3D, locked 8 Dec 2026), with a soft
     pulse moving toward now while the turn runs and the link into the running step in red.
     Phases alternate above and below an undrawn curve. Hovering a mark swells its cluster,
     lights its two links and its phase name, and fades everything else to about a third
     over 0.3 s. Deterministic: the same turn always draws the same plate (chat/starmap.ts).

     A card shows on hover, keyboard focus or tap. Zoom with the wheel, a pinch, the − and +
     buttons or the − and + keys; drag to pan; Shift-drag, the rotate button or R to rotate;
     double-click, the reset button or 0 to reset. Arrow keys walk the marks in time order,
     Home and End jump to the first and the running mark. A visually hidden list says the
     same in words. SVG and CSS only: nothing runs while it is idle (the running mark's pulse
     is a CSS animation, still under reduced motion). -->
<script lang="ts">
  import { untrack } from "svelte";
  import Dialog from "../../ui/Dialog.svelte";
  import { prefersReducedMotion } from "../../gl/palette";
  import {
    LEGEND,
    REF_SCALE,
    cardOf,
    cardSpot,
    cardWords,
    clusters,
    constellationLines,
    dust,
    neighbours,
    fitMarks,
    hitTest,
    phaseLabels,
    layoutMarks,
    markPath,
    markScale,
    mixView,
    nowWords,
    panBy,
    phasesOf,
    rotateAt,
    runningGap,
    runsOf,
    stepsOf,
    summaryOf,
    toScreen,
    zoomAt,
    type Box,
    type Drawn,
    type Mark,
    type MarkKind,
    type Point,
    type ViewState,
  } from "../../chat/starmap";
  import type { ChatToolCall } from "../../ipc/chat-bindings/ChatToolCall";
  import TurnStars from "./TurnStars.svelte";

  interface Props {
    tools: readonly ChatToolCall[];
    /** The turn is still running. */
    live?: boolean;
    /** How long the turn has run ("4m 12s"), for the dialog's subtitle. */
    time?: string;
    /** The large view inside the dialog. */
    expanded?: boolean;
  }

  const { tools, live = false, time = "", expanded = false }: Props = $props();

  const uid = $props.id();
  const mode = $derived(expanded ? "expanded" : "rail");
  const steps = $derived(stepsOf(tools, live));
  const layout = $derived(layoutMarks(steps, mode));
  const runs = $derived(runsOf(phasesOf(steps)));
  const summary = $derived(summaryOf(steps, layout.phases));
  const now = $derived(nowWords(steps));

  let width = $state(0);
  let height = $state(0);
  /** The user moved the view; until then it keeps fitting the canvas. */
  let touched = $state(false);
  let view = $state<ViewState>({ zoom: 1, x: 0, y: 0, angle: 0 });
  /** The mark the keyboard is on (by mark index), the one under the pointer, and one a tap
   * pinned open. */
  let focused = $state<number | null>(null);
  let hovered = $state<number | null>(null);
  let pinned = $state<number | null>(null);
  let open = $state(false);
  /** The plate, and where the card sits on it (the phase name keeps clear of it). */
  let plate = $state<HTMLElement>();
  let cardBox = $state<Box | null>(null);

  /* The view fits the marks (closer while a turn has few) and follows them as steps
     land, gliding there unless the user has moved it. */
  const fitted = $derived(
    width > 0 && height > 0
      ? fitMarks(mode, width, height, layout.marks)
      : null,
  );
  let placedOnce = false;
  $effect(() => {
    const target = fitted;
    if (touched || target === null) return;
    untrack(() => {
      if (!placedOnce || prefersReducedMotion()) {
        placedOnce = true;
        view = target;
      } else glideTo(target);
    });
  });

  /* New steps: marks ease to their new places (300 ms, ease-out); new marks fade in. */
  const keyOf = (m: Mark): number => m.steps[0]?.index ?? m.index;
  let settle = $state(1);
  let origin = $state.raw(new Map<number, Point>());
  let fresh = $state.raw(new Set<number>());
  let lastMarks: readonly (Mark & Point)[] = [];
  let settling = 0;
  const ease = (t: number): number => 1 - (1 - t) ** 3;
  const lerp = (a: Point, b: Point, k: number): Point => ({
    x: a.x + (b.x - a.x) * k,
    y: a.y + (b.y - a.y) * k,
  });
  $effect(() => {
    const marks = layout.marks;
    untrack(() => {
      const k = ease(settle);
      const shown = new Map(
        lastMarks.map((m) => [keyOf(m), lerp(origin.get(keyOf(m)) ?? m, m, k)]),
      );
      lastMarks = marks;
      cancelAnimationFrame(settling);
      if (shown.size === 0 || prefersReducedMotion()) {
        origin = new Map();
        fresh = new Set();
        settle = 1;
        return;
      }
      origin = shown;
      fresh = new Set(marks.map(keyOf).filter((key) => !shown.has(key)));
      settle = 0;
      const start = performance.now();
      const tick = (t: number): void => {
        settle = Math.min(1, (t - start) / 300);
        if (settle < 1) settling = requestAnimationFrame(tick);
      };
      settling = requestAnimationFrame(tick);
    });
  });

  /** Marks keep their size while the plate is fitted; zoomed out they shrink with it, and
   * zoomed in they grow more slowly than the spacing, so nothing ever overlaps. */
  const sizeScale = $derived(
    fitted === null
      ? 1
      : markScale(view.zoom / fitted.zoom) *
          Math.min(1, fitted.zoom / REF_SCALE[mode]),
  );
  const drawn = $derived<Drawn[]>(
    layout.marks.map((m) => {
      const target = { x: m.x, y: m.y };
      const from = origin.get(keyOf(m)) ?? target;
      return {
        mark: m,
        at: toScreen(lerp(from, target, ease(settle)), view),
        ext: m.ext * sizeScale,
      };
    }),
  );
  const lines = $derived(constellationLines(drawn));
  const specksOf = $derived(clusters(drawn));
  /** The frame's inset from the plate's edge. */
  const m = $derived(expanded ? 14 : 7);
  const specks = $derived(dust(width, height));
  const running = $derived(drawn.find((d) => d.mark.kind === "running"));

  const shown = $derived(hovered ?? focused ?? pinned);
  const active = $derived(
    shown === null ? undefined : drawn.find((d) => d.mark.index === shown),
  );
  const card = $derived(
    active ? cardOf(active.mark, layout.phases, steps.length) : null,
  );
  /** What a hover lights: the active mark and the marks either side of it in time. */
  const lit = $derived(
    active === undefined ? null : neighbours(active.mark.index),
  );
  const dim = (index: number): boolean => lit !== null && !lit.has(index);
  const names = $derived(
    phaseLabels(layout.phases, drawn, width, height, expanded ? 40 : 18),
  );
  /** What the live region says: the focused mark's card. */
  const spoken = $derived(focused !== null && card ? cardWords(card) : "");

  const centre = (): Point => ({ x: width / 2, y: height / 2 });

  // Buttons and keys glide to their target in a few frames; reduced motion jumps.
  let glide = 0;
  function moveTo(target: ViewState): void {
    touched = true;
    glideTo(target);
  }
  function glideTo(target: ViewState): void {
    cancelAnimationFrame(glide);
    if (prefersReducedMotion()) {
      view = target;
      return;
    }
    const from = view;
    const start = performance.now();
    const step = (t: number): void => {
      const k = Math.min(1, (t - start) / 180);
      view = mixView(from, target, ease(k));
      if (k < 1) glide = requestAnimationFrame(step);
    };
    glide = requestAnimationFrame(step);
  }
  const fit = (): number => fitted?.zoom ?? 1;
  const zoomIn = (): void => {
    moveTo(zoomAt(view, 1.4, centre(), fit()));
  };
  const zoomOut = (): void => {
    moveTo(zoomAt(view, 1 / 1.4, centre(), fit()));
  };
  const rotate = (): void => {
    moveTo(rotateAt(view, Math.PI / 12, centre()));
  };
  function reset(): void {
    if (fitted === null) return;
    moveTo(fitted);
    touched = false;
  }
  const expand = (): void => {
    open = true;
  };

  function focusMark(index: number): void {
    const last = layout.marks.length - 1;
    focused = Math.min(last, Math.max(0, index));
    pinned = null;
  }

  /** Wheel, pinch, drag, Shift-drag, tap, double-click and the keys, on the plate. Bound
   * here rather than as attributes: the wheel must be able to stop the page scrolling. */
  function gestures(node: HTMLElement) {
    /** The pointers down on the plate, by id (two make a pinch). */
    let pointers: { id: number; at: Point }[] = [];
    let pinch: { distance: number } | null = null;
    /** Where the press began and whether it has moved enough to be a drag. */
    let press: { at: Point; moved: boolean } | null = null;
    let opening: ReturnType<typeof setTimeout> | undefined;
    const local = (e: { clientX: number; clientY: number }): Point => {
      const box = node.getBoundingClientRect();
      return { x: e.clientX - box.left, y: e.clientY - box.top };
    };
    const onControl = (e: Event): boolean =>
      e.target instanceof Element && e.target.closest("button") !== null;
    const wheel = (e: WheelEvent): void => {
      if (onControl(e)) return;
      e.preventDefault();
      touched = true;
      cancelAnimationFrame(glide);
      view = zoomAt(view, Math.exp(-e.deltaY * 0.0015), local(e), fit());
    };
    const down = (e: PointerEvent): void => {
      if (e.button !== 0 || onControl(e)) return;
      const at = local(e);
      pointers = [
        ...pointers.filter((p) => p.id !== e.pointerId),
        { id: e.pointerId, at },
      ];
      node.setPointerCapture(e.pointerId);
      press = pointers.length === 1 ? { at, moved: false } : null;
      const [a, b] = pointers;
      if (pointers.length === 2 && a && b)
        pinch = { distance: Math.hypot(a.at.x - b.at.x, a.at.y - b.at.y) };
    };
    const move = (e: PointerEvent): void => {
      const now = local(e);
      const before = pointers.find((p) => p.id === e.pointerId)?.at;
      if (before === undefined) {
        // Hover: the nearest mark within 12 px of its edge.
        if (e.pointerType === "mouse") hovered = hitTest(drawn, now);
        return;
      }
      pointers = pointers.map((p) =>
        p.id === e.pointerId ? { id: p.id, at: now } : p,
      );
      if (press && !press.moved) {
        if (Math.hypot(now.x - press.at.x, now.y - press.at.y) < 4) return;
        press.moved = true;
      }
      touched = true;
      cancelAnimationFrame(glide);
      hovered = null;
      const [a, b] = pointers;
      if (pointers.length === 2 && pinch !== null && a && b) {
        const distance = Math.hypot(a.at.x - b.at.x, a.at.y - b.at.y);
        if (pinch.distance > 0)
          view = zoomAt(
            view,
            distance / pinch.distance,
            { x: (a.at.x + b.at.x) / 2, y: (a.at.y + b.at.y) / 2 },
            fit(),
          );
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
      const tapped = press !== null && !press.moved && pointers.length === 1;
      pointers = pointers.filter((p) => p.id !== e.pointerId);
      if (pointers.length < 2) pinch = null;
      if (e.type !== "pointerup" || !tapped) {
        press = null;
        return;
      }
      press = null;
      const hit = hitTest(drawn, local(e));
      // A tap on a mark pins its card; a click elsewhere on the rail opens the larger map.
      if (hit !== null && (expanded || e.pointerType !== "mouse"))
        pinned = pinned === hit ? null : hit;
      else if (!expanded) {
        // Wait out a double-click (which resets the view) before opening.
        clearTimeout(opening);
        opening = setTimeout(expand, 250);
      } else pinned = null;
    };
    const leave = (): void => {
      hovered = null;
    };
    const double = (): void => {
      clearTimeout(opening);
      reset();
    };
    const keys = (e: KeyboardEvent): void => {
      if (e.ctrlKey || e.metaKey || e.altKey || onControl(e)) return;
      const at = focused ?? -1;
      const runningIndex = running?.mark.index ?? layout.marks.length - 1;
      const actions: Record<string, () => void> = {
        "+": zoomIn,
        "=": zoomIn,
        "-": zoomOut,
        r: rotate,
        R: rotate,
        "0": reset,
        ArrowRight: () => {
          focusMark(at + 1);
        },
        ArrowDown: () => {
          focusMark(at + 1);
        },
        ArrowLeft: () => {
          focusMark(at < 0 ? layout.marks.length - 1 : at - 1);
        },
        ArrowUp: () => {
          focusMark(at < 0 ? layout.marks.length - 1 : at - 1);
        },
        Home: () => {
          focusMark(0);
        },
        End: () => {
          focusMark(runningIndex);
        },
      };
      if (!expanded) {
        actions["Enter"] = expand;
        actions[" "] = expand;
      }
      const act = actions[e.key];
      if (act === undefined) return;
      e.preventDefault();
      act();
    };
    const blur = (): void => {
      focused = null;
    };
    node.addEventListener("wheel", wheel, { passive: false });
    node.addEventListener("pointerdown", down);
    node.addEventListener("pointermove", move);
    node.addEventListener("pointerup", up);
    node.addEventListener("pointercancel", up);
    node.addEventListener("pointerleave", leave);
    node.addEventListener("dblclick", double);
    node.addEventListener("keydown", keys);
    node.addEventListener("blur", blur);
    return {
      destroy: () => {
        node.removeEventListener("wheel", wheel);
        node.removeEventListener("pointerdown", down);
        node.removeEventListener("pointermove", move);
        node.removeEventListener("pointerup", up);
        node.removeEventListener("pointercancel", up);
        node.removeEventListener("pointerleave", leave);
        node.removeEventListener("dblclick", double);
        clearTimeout(opening);
        node.removeEventListener("keydown", keys);
        node.removeEventListener("blur", blur);
        cancelAnimationFrame(glide);
        cancelAnimationFrame(settling);
      },
    };
  }

  /** Keeps `width` and `height` to the canvas's size (nothing to measure without a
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

  /** Puts the card beside its mark (`cardSpot`), measured once it has drawn (CSSOM: no
   * style attribute). */
  function placeCard(node: HTMLElement, at: { p: Point; ext: number }) {
    const set = (a: { p: Point; ext: number }): void => {
      const spot = cardSpot(
        a.p,
        a.ext,
        node.offsetWidth,
        node.offsetHeight,
        width,
        height,
      );
      node.style.left = `${String(spot.x)}px`;
      node.style.top = `${String(spot.y)}px`;
      const card = node.getBoundingClientRect();
      const origin = plate?.getBoundingClientRect();
      const next =
        origin === undefined
          ? null
          : {
              x0: card.left - origin.left - 4,
              y0: card.top - origin.top - 4,
              x1: card.right - origin.left + 4,
              y1: card.bottom - origin.top + 4,
            };
      if (JSON.stringify(next) !== JSON.stringify(cardBox)) cardBox = next;
    };
    set(at);
    return {
      update: set,
      destroy: () => {
        cardBox = null;
      },
    };
  }

  const f = (n: number): string => n.toFixed(2);
  const markTransform = (d: Drawn): string =>
    `translate(${f(d.at.x)} ${f(d.at.y)}) scale(${sizeScale.toFixed(3)})`;
  const outline = $derived(expanded ? 1.1 : 0.9);
  const subtitle = $derived(
    [
      `${String(steps.length)} step${steps.length === 1 ? "" : "s"}`,
      time,
      now ? `now: ${now}` : "",
    ]
      .filter(Boolean)
      .join(" · "),
  );
</script>

{#snippet glyph(kind: MarkKind, r: number)}
  {#if kind === "running"}
    <circle class="core" {r} />
    <circle
      class="outline"
      r={r + runningGap(r)}
      stroke-width={outline}
      vector-effect="non-scaling-stroke"
    />
  {:else}
    <path d={markPath(kind, r)} />
  {/if}
{/snippet}

{#snippet legendMark(kind: MarkKind)}
  {@const box = kind === "running" ? 18 : 14}
  <svg
    class="legend-mark"
    data-kind={kind}
    viewBox="{-box / 2} {-box / 2} {box} {box}"
    width={box}
    height={box}
    aria-hidden="true">{@render glyph(kind, kind === "running" ? 2.6 : 4)}</svg
  >
{/snippet}

{#snippet controls()}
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
      aria-label="Rotate"
      title="Rotate (R, or Shift-drag)"
      onclick={rotate}>↻</button
    >
    <button
      type="button"
      class="icon"
      aria-label="Reset view"
      title="Reset (0, or double-click)"
      onclick={reset}>⟲</button
    >
    {#if !expanded}
      <button
        type="button"
        class="icon"
        aria-label={`Open turn map, ${String(steps.length)} steps`}
        title="Open the larger map"
        onclick={expand}>⤢</button
      >
    {/if}
  </div>
{/snippet}

<div class="stars" class:expanded>
  <div class="canvas">
    <!-- The plate is one tab stop, a slider over the marks in time order: arrow keys walk
         them; its other keys move the view. -->
    <div
      class="plate"
      role="slider"
      tabindex="0"
      aria-label={expanded
        ? "Turn map"
        : "Turn map, Enter opens the larger map"}
      aria-roledescription="turn map"
      aria-valuemin={layout.marks.length > 0 ? 1 : 0}
      aria-valuemax={layout.marks.length}
      aria-valuenow={(focused ?? -1) + 1}
      aria-valuetext={focused === null
        ? `${String(layout.marks.length)} marks`
        : `Mark ${String(focused + 1)} of ${String(layout.marks.length)}`}
      aria-describedby="{uid}-summary {uid}-keys"
      bind:this={plate}
      use:measure
      use:gestures
    >
      {#if width > 0 && height > 0}
        <svg {width} {height} viewBox="0 0 {width} {height}" aria-hidden="true">
          <defs>
            <radialGradient id="{uid}-halo">
              <stop offset="0" class="halo-in" />
              <stop offset="1" class="halo-out" />
            </radialGradient>
          </defs>
          <g class="dust" class:live>
            {#each specks as speck, i (i)}
              <circle cx={f(speck.x)} cy={f(speck.y)} r={f(speck.r)} />
            {/each}
          </g>
          <rect
            class="frame"
            class:rail={!expanded}
            x={m}
            y={m}
            width={width - 2 * m}
            height={height - 2 * m}
          />
          <text class="end" class:rail={!expanded} x={m + 8} y={height - m - 7}
            >start</text
          >
          <text
            class="end"
            class:rail={!expanded}
            class:live
            x={width - m - 8}
            y={height - m - 7}
            text-anchor="end">now</text
          >
          <g class="clusters" class:live>
            {#each drawn as d (keyOf(d.mark))}
              <g transform="translate({f(d.at.x)} {f(d.at.y)})"
                ><g
                  class="cluster"
                  class:hot={d.mark.kind === "running" ||
                    d.mark.kind === "failed"}
                  class:dim={dim(d.mark.index)}
                  class:swell={active?.mark.index === d.mark.index}
                >
                  {#each specksOf.filter((c) => c.mark === d.mark.index) as c, i (i)}
                    <circle
                      cx={f(c.dx * d.ext * 0.9)}
                      cy={f(c.dy * d.ext * 0.9)}
                      r={f(c.r * (expanded ? 1.2 : 1))}
                    />
                  {/each}
                </g></g
              >
            {/each}
          </g>
          <g class="lines" class:rail={!expanded} class:live>
            {#each lines as line (`${String(line.from)}:${String(line.to)}`)}
              <path
                d="M{f(line.x1)} {f(line.y1)} Q{f(line.cx)} {f(line.cy)} {f(
                  line.x2,
                )} {f(line.y2)}"
                class:into={line.into}
                class:on={active !== undefined &&
                  (line.from === active.mark.index ||
                    line.to === active.mark.index)}
                class:dim={active !== undefined &&
                  line.from !== active.mark.index &&
                  line.to !== active.mark.index}
              />
            {/each}
          </g>
          {#each names as name (name.phase)}
            <text
              class="phase"
              class:rail={!expanded}
              class:on={active?.mark.phase === name.phase}
              class:dim={active !== undefined &&
                active.mark.phase !== name.phase}
              x={f(name.at.x)}
              y={f(name.at.y + 4)}
              text-anchor="middle"
              >{name.name}<tspan class="count" dx="4">{name.count}</tspan></text
            >
          {/each}
          {#if running}
            <circle
              class="halo"
              cx={f(running.at.x)}
              cy={f(running.at.y)}
              r={f(running.ext * (expanded ? 3.4 : 3))}
              fill="url(#{uid}-halo)"
            />
          {/if}
          {#each drawn as d (keyOf(d.mark))}
            <g
              class="mark"
              class:fresh={fresh.has(keyOf(d.mark))}
              class:dim={dim(d.mark.index)}
              data-kind={d.mark.kind}
              data-mark={d.mark.index}
              transform={markTransform(d)}
              >{@render glyph(d.mark.kind, d.mark.r)}</g
            >
            {#if d.mark.steps.length >= 3 && d.mark.kind !== "running"}
              <text
                class="count"
                class:rail={!expanded}
                x={f(d.at.x + d.ext + 2)}
                y={f(d.at.y - d.ext + 3)}>{d.mark.steps.length}</text
              >
            {/if}
          {/each}
          {#if active}
            <circle
              class="ring"
              cx={f(active.at.x)}
              cy={f(active.at.y)}
              r={f(active.ext + 5)}
            />
          {/if}
        </svg>
      {/if}
    </div>
    {#if !expanded}{@render controls()}{/if}
  </div>
  {#if card && active}
    <div
      class="card"
      aria-hidden="true"
      use:placeCard={{ p: active.at, ext: active.ext }}
    >
      <div class="card-head">
        <span class="card-title"
          >{@render legendMark(active.mark.kind)}{card.title}</span
        ><span class="range">{card.range}</span>
      </div>
      {#if card.detail}<div class="detail">{card.detail}</div>{/if}
      <div class="meta">
        {#if card.added + card.removed > 0}{`${card.meta} · `}<span
            class="added">{`+${String(card.added)} `}</span
          ><span class="removed">−{card.removed}</span>{:else}{card.meta}{/if}
      </div>
      <div class="meta">{card.phase}</div>
    </div>
  {/if}
  {#if !expanded && layout.marks.length > 0}
    <ul class="legend rail" aria-label="What the marks mean">
      {#each LEGEND as item (item.kind)}
        <!-- The rail says "Now" for the running mark, so the legend keeps to one line. -->
        <li>
          {@render legendMark(item.kind)}{item.kind === "running"
            ? "Now"
            : item.label}
        </li>
      {/each}
    </ul>
  {/if}
  {#if expanded}
    <div class="under">
      <ul class="legend" aria-label="What the marks mean">
        {#each LEGEND as item (item.kind)}
          <li>{@render legendMark(item.kind)}{item.label}</li>
        {/each}
      </ul>
      {@render controls()}
    </div>
  {/if}
  <p class="visually-hidden" id="{uid}-summary">{summary}</p>
  <p class="visually-hidden" id="{uid}-keys">
    Arrow keys move between marks, Home and End go to the first and the running
    mark; plus and minus zoom, R rotates, 0 resets the view; drag to pan.
  </p>
  <p class="visually-hidden" aria-live="polite">{spoken}</p>
  <ol class="visually-hidden" aria-label="Steps of this turn">
    {#each runs as run (run.index)}
      <li>{cardWords(cardOf(run, layout.phases, steps.length))}</li>
    {/each}
  </ol>
</div>

{#if open}
  <div class="wide">
    <Dialog
      title="This turn"
      meta={subtitle}
      onclose={() => {
        open = false;
      }}
    >
      <TurnStars {tools} {live} {time} expanded />
      {#snippet actions()}
        <p class="hint">One mark per run of steps. Hover for detail.</p>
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
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .canvas {
    position: relative;
    height: 170px;
    overflow: hidden;
    background: var(--color-paper);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }
  .plate {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .plate:active {
    cursor: grabbing;
  }
  .plate:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: -2px;
  }
  .expanded .canvas {
    height: clamp(15rem, calc(100vh - 20rem), 480px);
    border-radius: calc(var(--radius-panel) + 2px);
  }
  svg {
    display: block;
  }
  .frame {
    fill: none;
    stroke: var(--color-rule);
    stroke-width: 1;
  }
  .frame.rail {
    stroke-width: 0.75;
  }
  .end {
    fill: var(--color-faint);
    font-family: var(--font-serif);
    font-size: var(--text-sm);
    font-style: italic;
  }
  .end.rail {
    font-size: var(--text-axis);
  }
  .end.live {
    fill: var(--color-alert);
  }
  /* Star dust: faint specks behind the plate; they twinkle only while the turn runs. */
  .dust circle {
    fill: var(--color-faint);
    opacity: 0.28;
  }
  .dust.live circle {
    animation: twinkle 3.2s ease-in-out infinite;
  }
  .dust.live circle:nth-child(3n + 1) {
    animation-delay: -1.1s;
  }
  .dust.live circle:nth-child(3n + 2) {
    animation-delay: -2.2s;
  }
  @keyframes twinkle {
    50% {
      opacity: 0.06;
    }
  }
  .phase {
    fill: var(--color-muted);
    font-family: var(--font-serif);
    font-size: calc(var(--text-md) + 1px);
    font-style: italic;
    transition: fill var(--duration-fast) var(--ease);
    animation: fb-fade-in var(--duration-base) var(--ease) both;
  }
  .phase.rail {
    font-size: var(--text-sm);
  }
  .phase.on {
    fill: var(--color-ink);
  }
  .count {
    fill: var(--color-faint);
    font-family: var(--font-mono);
    font-size: var(--text-axis);
    font-style: normal;
  }
  .count.rail {
    font-size: var(--text-tiny);
  }
  /* Links: one dotted line from each mark to the next, fading in when it appears; while
     the turn runs a soft pulse moves along them toward now. The link into the running
     step is the accent. */
  .lines path {
    fill: none;
    stroke: var(--color-ink);
    stroke-opacity: 0.42;
    stroke-width: 1.3;
    stroke-linecap: round;
    stroke-dasharray: 0.01 3.4;
    transition:
      stroke-opacity 300ms var(--ease),
      opacity 300ms var(--ease);
    animation: fb-fade-in var(--duration-slow) var(--ease) both;
  }
  .lines.rail path {
    stroke-width: 1.1;
    stroke-dasharray: 0.01 2.8;
  }
  .lines.live path {
    animation:
      fb-fade-in var(--duration-slow) var(--ease) both,
      flow 2.6s linear infinite;
  }
  .lines path.into {
    stroke: var(--color-alert);
    stroke-opacity: 0.9;
    stroke-width: 1.6;
  }
  .lines path.on {
    stroke-opacity: 0.95;
  }
  @keyframes flow {
    to {
      stroke-dashoffset: -13.6;
    }
  }
  /* Clusters: a little dust round every mark; the running and the failed ones warm. */
  .cluster {
    transform-box: view-box;
    transform-origin: 0 0;
    transition:
      opacity 300ms var(--ease),
      transform 300ms var(--ease);
  }
  .cluster circle {
    fill: var(--color-ink);
    opacity: 0.32;
  }
  .cluster.hot circle {
    fill: var(--color-alert);
    opacity: 0.55;
  }
  .cluster.swell {
    transform: scale(1.35);
  }
  .clusters.live .cluster circle:nth-child(3n + 1) {
    animation: twinkle 3.2s ease-in-out infinite;
  }
  /* Hover: what is not the hovered mark, its two links or its phase fades to a third. */
  .dim,
  .lines path.dim {
    opacity: 0.32;
  }
  .mark,
  .phase {
    transition: opacity 300ms var(--ease);
  }
  .mark[data-kind="look"] path,
  .legend-mark[data-kind="look"] path {
    fill: var(--color-muted);
  }
  .mark[data-kind="write"] path,
  .legend-mark[data-kind="write"] path {
    fill: var(--color-ink);
  }
  .mark[data-kind="act"] path,
  .legend-mark[data-kind="act"] path {
    fill: var(--color-ink);
  }
  .mark[data-kind="failed"] path,
  .legend-mark[data-kind="failed"] path {
    fill: var(--color-alert);
  }
  path {
    stroke-linejoin: round;
  }
  .core {
    fill: var(--color-ink);
  }
  .outline {
    fill: none;
    stroke: var(--color-alert);
    opacity: 0.9;
  }
  .mark .outline,
  .halo {
    animation: pulse 2.4s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 0.9;
    }
    50% {
      opacity: 0.35;
    }
  }
  .halo-in {
    stop-color: var(--color-ink);
    stop-opacity: 0.14;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme="light"])) .halo-in {
      stop-opacity: 0.32;
    }
    :global(:root:not([data-theme="light"])) .lines path:not(.into, .on) {
      stroke-opacity: 0.5;
    }
  }
  :global(:root[data-theme="dark"]) .halo-in {
    stop-opacity: 0.32;
  }
  :global(:root[data-theme="dark"]) .lines path:not(.into, .on) {
    stroke-opacity: 0.5;
  }
  .halo-out {
    stop-color: var(--color-ink);
    stop-opacity: 0;
  }
  .fresh {
    animation: fb-fade-in var(--duration-base) var(--ease);
  }
  .ring {
    fill: none;
    stroke: var(--color-ink);
    stroke-width: 0.8;
    stroke-dasharray: 2 2;
  }
  .card {
    position: absolute;
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: calc(var(--space-1) + 1px);
    min-width: min(220px, calc(100% - 16px));
    max-width: min(300px, calc(100% - 16px));
    padding: calc(var(--space-2) + 2px) var(--space-3)
      calc(var(--space-3) - 1px);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
    background: var(--color-paper);
    box-shadow: var(--elev-menu);
    color: var(--color-ink);
    font-size: calc(var(--text-sm) - 0.5px);
    line-height: var(--text-micro-line);
    pointer-events: none;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme="light"])) .card {
      background: var(--color-chip);
    }
  }
  :global(:root[data-theme="dark"]) .card {
    background: var(--color-chip);
  }
  .card-head {
    display: flex;
    gap: calc(var(--space-2) - 1px);
    align-items: center;
    justify-content: space-between;
  }
  .card-title {
    display: flex;
    gap: calc(var(--space-2) - 1px);
    align-items: center;
    font-weight: var(--text-sm-weight-strong);
  }
  .range {
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .detail {
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    word-break: break-all;
  }
  .meta {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .added {
    color: var(--color-added);
  }
  .removed {
    color: var(--color-alert);
  }
  .under {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
    align-items: center;
    justify-content: space-between;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) calc(var(--space-6) + 2px);
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--color-muted);
    font-size: calc(var(--text-sm) - 0.5px);
  }
  .legend.rail {
    gap: var(--space-1) var(--space-2-5);
    margin-top: calc(var(--space-2) * -1);
    font-size: var(--text-axis);
  }
  .legend li {
    display: inline-flex;
    gap: calc(var(--space-2) - 1px);
    align-items: center;
  }
  .controls {
    display: flex;
    gap: calc(var(--space-1) / 2);
  }
  .canvas .controls {
    position: absolute;
    inset-block-start: 4px;
    inset-inline-end: 4px;
    opacity: 0;
    transition: opacity var(--duration-fast) var(--ease);
  }
  .canvas:hover .controls,
  .canvas:focus-within .controls {
    opacity: 1;
  }
  .controls button {
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    min-height: 0;
    padding: 0;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-small);
    background: var(--color-paper);
    color: var(--color-ink);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .expanded .controls button {
    width: 28px;
    height: 28px;
  }
  .wide {
    --dialog-w: calc(720px + 2 * var(--space-8) + 2px);
  }
  @media (--medium-up) {
    .wide :global(dialog .box) {
      padding: calc(var(--space-6) + 2px) var(--space-8)
        calc(var(--space-6) - 2px);
    }
  }
  .wide :global(.body) {
    max-height: none;
  }
  .wide :global(.actions) {
    align-items: center;
    padding-top: var(--space-3);
    border-top: var(--rule) solid var(--color-rule);
    margin-top: var(--space-4);
  }
  .hint {
    margin: 0 auto 0 0;
    color: var(--color-muted);
    font-size: calc(var(--text-sm) - 0.5px);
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
    .mark .outline,
    .halo,
    .phase,
    .fresh,
    .dust circle,
    .lines path,
    .lines.live path,
    .clusters.live .cluster circle:nth-child(3n + 1) {
      animation: none;
    }
    .cluster,
    .mark,
    .phase,
    .lines path {
      transition: none;
    }
  }
  /* Forced colours: marks in CanvasText, a failure in Mark, lines and frame in GrayText,
     no halo. */
  @media (forced-colors: active) {
    .stars {
      --color-muted: CanvasText;
      --color-stale: CanvasText;
      --color-ink: CanvasText;
      --color-alert: Mark;
      --color-rule: GrayText;
      --color-faint: GrayText;
    }
    .lines path {
      stroke: var(--color-rule);
      stroke-opacity: 1;
    }
    .cluster {
      display: none;
    }
    .halo {
      display: none;
    }
  }
</style>
