<!-- The routing constellation (Lunagraph "Flashboard · 3D v2", Night instrument): a dark
     panel set into the rail. Providers float as glowing orbs in a ring around you, sized by
     plan use and ringed by a gauge filled to it; each recent turn is a filament of light to
     the provider it routed to; while a turn runs a comet travels its arc and the orb
     breathes. Drawn with WebGL on the GPU.

     Orbs spring in once and the newest filament draws itself on; a drag turns the scene and
     settles with inertia. Otherwise it draws only when something changes, and moves only
     while a turn runs; under reduced motion it is the settled frame. Without WebGL the
     canvas is left out and the line of turn counts under it says the same thing. -->
<script lang="ts">
  import { providerName } from "../../copy";
  import { percent } from "../../format";
  import {
    FACING,
    SETTLED,
    YOU_ANCHOR,
    constellation,
    routeCounts,
    routingSummary,
    spreadLabels,
    type Star,
  } from "../../gl/constellation";
  import { orbitView, project, turn, type Orbit } from "../../gl/math";
  import {
    prefersReducedMotion,
    readPalette,
    watchLook,
  } from "../../gl/palette";
  import { Renderer, webglAvailable } from "../../gl/renderer";
  import type { ProviderKey } from "../../ipc/bindings/ProviderKey";

  interface Props {
    stars: readonly Star[];
    /** The providers recent turns routed to, oldest first. */
    routes: readonly ProviderKey[];
    /** The provider answering the turn in flight. */
    live: ProviderKey | null;
  }

  const { stars, routes, live }: Props = $props();

  /** Comet speed along the arc, in arcs per second. */
  const PULSE_SPEED = 0.55;
  /** How long the entrance takes, in seconds. */
  const INTRO_SECONDS = 2.4;
  /** A turn's speed under which inertia stops, in radians per frame. */
  const REST = 0.0005;
  /** A label's height and the width of one of its characters, roughly, in CSS pixels. */
  const LABEL_HEIGHT = 16;
  const CHAR_WIDTH = 6.4;

  let canvas = $state<HTMLCanvasElement | null>(null);
  let scene = $state<HTMLDivElement | null>(null);
  let drawn = $state(webglAvailable());
  let labels = $state<
    { provider: ProviderKey; x: number; y: number; below: boolean }[]
  >([]);
  let you = $state<{ x: number; y: number } | null>(null);
  let kick: (() => void) | null = null;

  const counts = $derived(routeCounts(routes));
  const summary = $derived(routingSummary(routes, live));
  const starOf = (key: ProviderKey): Star | undefined =>
    stars.find((s) => s.provider === key);
  /** What a label says after the name: the plan used, or that it isn't set up. */
  function tagDetail(key: ProviderKey): string {
    const star = starOf(key);
    if (star?.ready === false) return "not set up";
    return star?.usedBp == null ? "" : percent(star.usedBp);
  }
  const tagText = (key: ProviderKey): string =>
    `${providerName[key]} ${tagDetail(key)}`;

  // One renderer for the canvas's life; it reads the props when it draws.
  $effect(() => {
    const node = canvas;
    const panel = scene;
    if (node === null || panel === null) return;
    const renderer = Renderer.open(node, false);
    if (renderer === null) {
      drawn = false;
      return;
    }
    // The panel is a dark scope, so this reads the dark palette in either theme.
    let palette = readPalette(panel);
    let still = prefersReducedMotion();
    let orbit: Orbit = { yaw: FACING, pitch: 0.62, distance: 26 };
    let velocity = { yaw: 0, pitch: 0 };
    let drag: { x: number; y: number; at: number } | null = null;
    const started = performance.now();
    let last = started;
    let raf = 0;

    const frame = (now: number): void => {
      raf = 0;
      const elapsed = Math.max(0, now - started) / 1000;
      const dt = Math.min(0.05, Math.max(0, now - last) / 1000);
      last = now;
      // Inertia after a drag: the turn carries on and settles.
      const coasting =
        drag === null &&
        (Math.abs(velocity.yaw) > REST || Math.abs(velocity.pitch) > REST);
      if (coasting) {
        orbit = turn(orbit, velocity.yaw, velocity.pitch);
        velocity = {
          yaw: velocity.yaw * Math.pow(0.88, dt * 60),
          pitch: velocity.pitch * Math.pow(0.85, dt * 60),
        };
      }
      renderer.fit(node);
      const width = node.clientWidth;
      const height = node.clientHeight;
      if (width === 0 || height === 0) return;
      const view = orbitView(orbit, width / height, [0, 1.3, 0]);
      const built = constellation(stars, routes, live, palette, view, {
        intro: still ? SETTLED : elapsed,
        pulse: still ? 0.6 : (elapsed * PULSE_SPEED) % 1,
        breath: still ? 0.5 : 0.5 + 0.5 * Math.sin(elapsed * 2.6),
      });
      renderer.draw(built.picture, view);
      const placed = built.anchors.flatMap((a) => {
        const p = project(view.matrix, a.at, width, height);
        return p === null
          ? []
          : [{ provider: a.provider, x: p.x, y: p.y, below: a.below }];
      });
      // Keep labels from covering each other (an orb behind another can put two close).
      const tops = spreadLabels(
        placed.map((l) => ({
          x: l.x,
          top: l.below ? l.y : l.y - LABEL_HEIGHT,
          width: tagText(l.provider).length * CHAR_WIDTH,
          height: LABEL_HEIGHT,
        })),
      );
      labels = placed.map((l, i) => {
        const top = tops[i] ?? l.y;
        return { ...l, y: l.below ? top : top + LABEL_HEIGHT };
      });
      you = project(view.matrix, YOU_ANCHOR, width, height);
      const entering = !still && elapsed < INTRO_SECONDS;
      if (entering || coasting || (live !== null && !still))
        raf = requestAnimationFrame(frame);
    };
    const request = (): void => {
      if (raf === 0) raf = requestAnimationFrame(frame);
    };
    kick = request;

    const down = (event: PointerEvent): void => {
      drag = { x: event.clientX, y: event.clientY, at: performance.now() };
      velocity = { yaw: 0, pitch: 0 };
      node.setPointerCapture(event.pointerId);
    };
    const move = (event: PointerEvent): void => {
      if (drag === null) return;
      const dYaw = -(event.clientX - drag.x) * 0.009;
      const dPitch = (event.clientY - drag.y) * 0.006;
      orbit = turn(orbit, dYaw, dPitch);
      velocity = { yaw: dYaw, pitch: dPitch };
      drag = { x: event.clientX, y: event.clientY, at: performance.now() };
      request();
    };
    const up = (): void => {
      // A drag that stopped before letting go doesn't coast.
      if (drag !== null && performance.now() - drag.at > 80)
        velocity = { yaw: 0, pitch: 0 };
      if (still) velocity = { yaw: 0, pitch: 0 };
      drag = null;
      request();
    };
    node.addEventListener("pointerdown", down);
    node.addEventListener("pointermove", move);
    node.addEventListener("pointerup", up);
    node.addEventListener("pointercancel", up);
    const resized = new ResizeObserver(() => {
      request();
    });
    resized.observe(node);
    const unwatch = watchLook(() => {
      palette = readPalette(panel);
      still = prefersReducedMotion();
      request();
    });
    request();
    return () => {
      cancelAnimationFrame(raf);
      kick = null;
      resized.disconnect();
      unwatch();
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", up);
      renderer.dispose();
    };
  });

  /** Asks for a frame; its arguments are what the frame depends on, so an effect that
   * calls it runs again when any of them changes. */
  function redraw(
    _stars: readonly Star[],
    _routes: readonly ProviderKey[],
    _live: ProviderKey | null,
  ): void {
    kick?.();
  }

  // A new turn, a change of plan usage or a turn starting or ending: draw again.
  $effect(() => {
    redraw(stars, routes, live);
  });

  /** Places a label at a point on the canvas, kept inside its edges (through the CSSOM:
   * the CSP allows no style attribute). */
  function place(node: HTMLElement, at: { x: number; y: number }) {
    const set = (p: { x: number; y: number }): void => {
      const half = node.offsetWidth / 2 + 4;
      const width = node.parentElement?.clientWidth ?? 0;
      const x =
        width > 2 * half ? Math.min(width - half, Math.max(half, p.x)) : p.x;
      node.style.left = `${String(x)}px`;
      node.style.top = `${String(p.y)}px`;
    };
    set(at);
    return { update: set };
  }
</script>

<section class="routing" aria-labelledby="routing-title">
  <div class="label-row">
    <h2 class="label" id="routing-title">Routing</h2>
    {#if live !== null}
      <span class="live"
        ><span aria-hidden="true">●</span> {providerName[live]} answering</span
      >
    {:else if drawn}
      <span class="hint">Drag to turn</span>
    {/if}
  </div>
  {#if drawn}
    <div class="scene" data-theme-scope="dark" bind:this={scene}>
      <canvas bind:this={canvas} aria-hidden="true"></canvas>
      {#each labels as label (label.provider)}
        {@const star = starOf(label.provider)}
        <span
          class="tag"
          class:off={star?.ready === false}
          class:alert={star?.raised === true}
          class:below={label.below}
          aria-hidden="true"
          use:place={label}
          >{providerName[label.provider]}
          <span class="pct">{tagDetail(label.provider)}</span></span
        >
      {/each}
      {#if you}
        <span class="tag you" aria-hidden="true" use:place={you}>you</span>
      {/if}
    </div>
  {/if}
  <p class="counts">
    <span class="visually-hidden">{summary}</span>
    <span aria-hidden="true"
      >{#if counts.length === 0}No turns yet{:else}Last {routes.length}
        {routes.length === 1 ? "turn" : "turns"}: {counts
          .map((c) => `${providerName[c.provider]} ${String(c.count)}`)
          .join(" · ")}{/if}</span
    >
  </p>
</section>

<style>
  .routing {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .label-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .label {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .hint {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .live {
    color: var(--color-alert);
    font-size: var(--text-micro);
  }
  /* An instrument set into the rail: dark in both themes (its tokens come from the dark
     scope), so the glow reads. */
  .scene {
    position: relative;
    height: calc(var(--space-12) * 5.2);
    margin-inline: calc(var(--space-2) * -1);
    overflow: hidden;
    background: var(--color-desk);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
  }
  canvas:active {
    cursor: grabbing;
  }
  .tag {
    position: absolute;
    translate: -50% -100%;
    pointer-events: none;
    white-space: nowrap;
    color: var(--color-ink);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
  }
  .tag.alert {
    color: var(--color-alert);
  }
  .tag.below,
  .tag.you {
    translate: -50% 0;
  }
  .tag.off,
  .tag.you {
    color: var(--color-muted);
  }
  .tag.you {
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .pct {
    font-family: var(--font-mono);
    font-weight: var(--text-md-weight);
    color: var(--color-muted);
  }
  .tag.alert .pct {
    color: var(--color-alert);
  }
  .tag.off .pct {
    font-family: inherit;
    font-style: italic;
  }
  .counts {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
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
    canvas {
      cursor: default;
    }
  }
</style>
