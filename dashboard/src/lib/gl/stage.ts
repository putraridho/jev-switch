// The life of a night-panel canvas, shared by its scenes: one renderer, the palette read
// from the panel (the theme in use), an orbit camera a drag turns and that coasts to a
// stop, and frames only while something moves (the entrance, a coast, or work running),
// at most 30 a second: the dots move slowly, and the rail shares the frame with the chat.
// Under reduced motion every frame is the settled one.

import { orbitView, turn, type Orbit, type Vec3, type View } from "./math";
import { SETTLED, type Motion } from "./night";
import type { Picture } from "./geometry";
import {
  prefersReducedMotion,
  readPalette,
  watchLook,
  type Palette,
} from "./palette";
import { Renderer } from "./renderer";

/** How long a scene's entrance takes, in seconds. */
const INTRO_SECONDS = 2.4;
/** A turn's speed under which a coast stops, in radians per frame. */
const REST = 0.0005;
/** The running dot's speed along its path, in paths per second. */
const PULSE_SPEED = 0.55;
/** The shortest time between two frames that aren't a drag: 30 a second. */
const FRAME_MS = 33;

/** One frame's inputs. */
export type Moment = {
  view: View;
  motion: Motion;
  palette: Palette;
  width: number;
  height: number;
  /** Seconds since the stage opened, held at 0 under reduced motion. */
  elapsed: number;
  /** Seconds the scene has been moving (frames in a row, each counted at most 50 ms), so
   * what turns with it never jumps when motion resumes; 0 under reduced motion. */
  moving: number;
};

export type StageOptions = {
  orbit: Orbit;
  target: Vec3;
  /** Whether a drag turns the camera. */
  draggable: boolean;
  /** Whether work is running, so the scene keeps moving. */
  busy: () => boolean;
  /** Builds the picture for a moment (and places the scene's labels). */
  draw: (moment: Moment) => Picture;
};

export type Stage = { request: () => void; close: () => void };

/** Opens a stage on `canvas` inside `panel`, or returns null without WebGL. */
export function openStage(
  canvas: HTMLCanvasElement,
  panel: HTMLElement,
  options: StageOptions,
): Stage | null {
  // A context the GPU gives back after a reset draws again at once.
  const renderer = Renderer.open(canvas, false, () => {
    request();
  });
  if (renderer === null) return null;
  let palette = readPalette(panel);
  let still = prefersReducedMotion();
  let orbit = options.orbit;
  let velocity = { yaw: 0, pitch: 0 };
  let drag: { x: number; y: number; at: number } | null = null;
  const started = performance.now();
  let last = started - FRAME_MS;
  let moving = 0;
  let raf = 0;

  const frame = (now: number): void => {
    raf = 0;
    // A drag draws every frame; otherwise at most one frame per FRAME_MS.
    if (drag === null && now - last < FRAME_MS) {
      raf = requestAnimationFrame(frame);
      return;
    }
    const elapsed = still ? 0 : Math.max(0, now - started) / 1000;
    const dt = Math.min(0.05, Math.max(0, now - last) / 1000);
    last = now;
    if (!still) moving += dt;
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
    renderer.fit(canvas);
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    if (width === 0 || height === 0) return;
    const view = orbitView(orbit, width / height, options.target);
    const motion: Motion = {
      intro: still ? SETTLED : elapsed,
      pulse: still ? 0.6 : (elapsed * PULSE_SPEED) % 1,
      breath: still ? 0.5 : 0.5 + 0.5 * Math.sin(elapsed * 2.6),
    };
    renderer.draw(
      options.draw({ view, motion, palette, width, height, elapsed, moving }),
      view,
    );
    const entering = !still && elapsed < INTRO_SECONDS;
    if (entering || coasting || (options.busy() && !still))
      raf = requestAnimationFrame(frame);
  };
  const request = (): void => {
    if (raf === 0) raf = requestAnimationFrame(frame);
  };

  const down = (event: PointerEvent): void => {
    drag = { x: event.clientX, y: event.clientY, at: performance.now() };
    velocity = { yaw: 0, pitch: 0 };
    canvas.setPointerCapture(event.pointerId);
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
    // A drag that stopped before letting go doesn't coast; nothing coasts when still.
    if (still || (drag !== null && performance.now() - drag.at > 80))
      velocity = { yaw: 0, pitch: 0 };
    drag = null;
    request();
  };
  if (options.draggable) {
    canvas.addEventListener("pointerdown", down);
    canvas.addEventListener("pointermove", move);
    canvas.addEventListener("pointerup", up);
    canvas.addEventListener("pointercancel", up);
  }
  const resized = new ResizeObserver(() => {
    request();
  });
  resized.observe(canvas);
  const unwatch = watchLook(() => {
    palette = readPalette(panel);
    still = prefersReducedMotion();
    request();
  });
  request();
  return {
    request,
    close: () => {
      cancelAnimationFrame(raf);
      resized.disconnect();
      unwatch();
      canvas.removeEventListener("pointerdown", down);
      canvas.removeEventListener("pointermove", move);
      canvas.removeEventListener("pointerup", up);
      canvas.removeEventListener("pointercancel", up);
      renderer.dispose();
    },
  };
}
