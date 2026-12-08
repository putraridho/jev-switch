<!-- The ambient backdrop (Lunagraph "Flashboard · Dashboard", Usage): a deep tunnel of
     waffle dust behind the top of a page drifting toward you, with dotted threads and a
     dense knot at its heart. It warms toward the alert colour as the busiest plan fills and
     fades out before the content under it. Decorative only: hidden from assistive tech and from the pointer.

     It moves at 30 fps and only while it is on screen and the window is shown; under
     reduced motion it is one still frame; without WebGL it is not there at all. -->
<script lang="ts">
  import {
    FRAME_MS,
    STILL_TIME,
    backdrop,
    backdropView,
    seeds,
  } from "../../gl/backdrop";
  import {
    prefersReducedMotion,
    readPalette,
    watchLook,
  } from "../../gl/palette";
  import { Renderer, webglAvailable } from "../../gl/renderer";

  interface Props {
    /** The busiest plan window, in basis points. */
    heatBp: number;
  }

  const { heatBp }: Props = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let kick: (() => void) | null = null;
  const field = seeds();

  $effect(() => {
    const node = canvas;
    if (node === null) return;
    const renderer = Renderer.open(node, true);
    if (renderer === null) return;
    let palette = readPalette(document.documentElement);
    let still = prefersReducedMotion();
    let onScreen = true;
    const started = performance.now();
    let raf = 0;
    let last = 0;

    const moving = (): boolean =>
      !still && onScreen && document.visibilityState === "visible";
    const frame = (now: number): void => {
      raf = 0;
      if (moving() && now - last < FRAME_MS) {
        raf = requestAnimationFrame(frame);
        return;
      }
      last = now;
      renderer.fit(node);
      const width = node.clientWidth;
      const height = node.clientHeight;
      if (width === 0 || height === 0) return;
      const t = STILL_TIME + (still ? 0 : Math.max(0, now - started) / 1000);
      const aspect = width / height;
      const view = backdropView(aspect);
      renderer.draw(backdrop(field, heatBp, palette, t, view, aspect), view);
      if (moving()) raf = requestAnimationFrame(frame);
    };
    const request = (): void => {
      if (raf === 0) raf = requestAnimationFrame(frame);
    };
    kick = request;

    const seen = new IntersectionObserver((entries) => {
      onScreen = entries.some((e) => e.isIntersecting);
      request();
    });
    seen.observe(node);
    const resized = new ResizeObserver(() => {
      request();
    });
    resized.observe(node);
    const shown = (): void => {
      request();
    };
    document.addEventListener("visibilitychange", shown);
    const unwatch = watchLook(() => {
      palette = readPalette(document.documentElement);
      still = prefersReducedMotion();
      request();
    });
    request();
    return () => {
      cancelAnimationFrame(raf);
      kick = null;
      seen.disconnect();
      resized.disconnect();
      document.removeEventListener("visibilitychange", shown);
      unwatch();
      renderer.dispose();
    };
  });

  /** Asks for a frame; the argument is what the frame depends on, so the effect that calls
   * it runs again when the heat changes. */
  function redraw(_heatBp: number): void {
    kick?.();
  }

  // A new reading changes the heat: draw again (a still frame needs it).
  $effect(() => {
    redraw(heatBp);
  });
</script>

{#if webglAvailable()}
  <canvas class="backdrop" bind:this={canvas} aria-hidden="true"></canvas>
{/if}

<style>
  .backdrop {
    position: absolute;
    inset-inline: 0;
    inset-block-start: 0;
    z-index: -1;
    display: block;
    width: 100%;
    height: calc(var(--space-12) * 6);
    pointer-events: none;
    mask-image: linear-gradient(
      to bottom,
      var(--color-ink) 40%,
      transparent 100%
    );
  }
</style>
