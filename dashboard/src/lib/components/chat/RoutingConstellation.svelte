<!-- The routing constellation (Lunagraph "Flashboard · 3D", C1 and C2): providers float as
     spheres in a ring around you, sized by plan use; each recent turn is an arc to the provider it routed
     to; while a turn runs a pulse travels its arc. Drawn with WebGL on the GPU.

     It draws only when something changes: a new turn, a drag, the theme. It moves only while
     a turn runs, and not at all under reduced motion. Without WebGL the canvas is left out
     and the line of turn counts under it says the same thing. -->
<script lang="ts">
  import { providerName } from "../../copy";
  import { percent } from "../../format";
  import {
    YOU_ANCHOR,
    constellation,
    routeCounts,
    routingSummary,
    type Star,
  } from "../../gl/constellation";
  import { orbitCamera, project, turn, type Orbit } from "../../gl/math";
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

  /** Pulse speed along the arc, in arcs per second. */
  const PULSE_SPEED = 0.6;

  let canvas = $state<HTMLCanvasElement | null>(null);
  let drawn = $state(webglAvailable());
  let labels = $state<{ provider: ProviderKey; x: number; y: number }[]>([]);
  let you = $state<{ x: number; y: number } | null>(null);
  let kick: (() => void) | null = null;

  const counts = $derived(routeCounts(routes));
  const summary = $derived(routingSummary(routes, live));
  const starOf = (key: ProviderKey): Star | undefined =>
    stars.find((s) => s.provider === key);

  // One renderer for the canvas's life; it reads the props when it draws.
  $effect(() => {
    const node = canvas;
    if (node === null) return;
    const renderer = Renderer.open(node, false);
    if (renderer === null) {
      drawn = false;
      return;
    }
    let palette = readPalette(document.documentElement);
    let still = prefersReducedMotion();
    let orbit: Orbit = { yaw: 0.35, pitch: 0.7, distance: 24 };
    const started = performance.now();
    let raf = 0;

    const frame = (now: number): void => {
      raf = 0;
      const ratio = renderer.fit(node);
      const width = node.clientWidth;
      const height = node.clientHeight;
      if (width === 0 || height === 0) return;
      const camera = orbitCamera(orbit, width / height, [0, 1, 0]);
      const pulse = still ? 0.55 : (((now - started) / 1000) * PULSE_SPEED) % 1;
      const scene = constellation(stars, routes, live, palette, pulse);
      renderer.draw(scene.frame, camera, palette.paper, ratio);
      labels = scene.anchors.flatMap((a) => {
        const p = project(camera, a.at, width, height);
        return p === null ? [] : [{ provider: a.provider, x: p.x, y: p.y }];
      });
      you = project(camera, YOU_ANCHOR, width, height);
      if (live !== null && !still) raf = requestAnimationFrame(frame);
    };
    const request = (): void => {
      if (raf === 0) raf = requestAnimationFrame(frame);
    };
    kick = request;

    let drag: { x: number; y: number } | null = null;
    const down = (event: PointerEvent): void => {
      drag = { x: event.clientX, y: event.clientY };
      node.setPointerCapture(event.pointerId);
    };
    const move = (event: PointerEvent): void => {
      if (drag === null) return;
      orbit = turn(
        orbit,
        -(event.clientX - drag.x) * 0.01,
        (event.clientY - drag.y) * 0.008,
      );
      drag = { x: event.clientX, y: event.clientY };
      request();
    };
    const up = (): void => {
      drag = null;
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
      palette = readPalette(document.documentElement);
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
    <div class="scene">
      <canvas bind:this={canvas} aria-hidden="true"></canvas>
      {#each labels as label (label.provider)}
        {@const star = starOf(label.provider)}
        <span
          class="tag"
          class:off={star?.ready === false}
          class:alert={star?.raised === true}
          aria-hidden="true"
          use:place={label}
          >{providerName[label.provider]}
          <span class="pct"
            >{star?.ready === false
              ? "off"
              : star?.usedBp == null
                ? ""
                : percent(star.usedBp)}</span
          ></span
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
  .scene {
    position: relative;
    height: calc(var(--space-12) * 4.5);
    margin-inline: calc(var(--space-2) * -1);
    overflow: hidden;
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
    translate: -50% -50%;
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
  .tag.off,
  .tag.you {
    color: var(--color-muted);
  }
  .pct {
    font-family: var(--font-mono);
    font-weight: var(--text-md-weight);
    color: var(--color-muted);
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
