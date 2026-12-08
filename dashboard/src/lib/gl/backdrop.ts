// The ambient backdrop's model (behind the top of Usage): a field of the waffle's own dots,
// filled and hollow, small and crisp, at three depths (near ones larger) drifting slowly.
// Dots turn to the accent colour as the busiest plan fills, most near the top, and fade
// into the page toward the bottom so the meters under it keep their contrast. Pure.

import type { Snapshot } from "../ipc/bindings/Snapshot";
import { mark, pass, rgba, type Picture } from "./geometry";
import { clamp, viewFrom, type Vec3, type View } from "./math";
import type { Palette } from "./palette";

/** Dots in the field. */
export const PARTICLES = 320;
/** The backdrop's frame interval while it moves: 30 fps is plenty for a slow drift. */
export const FRAME_MS = 33;
/** The moment a still frame shows (and motion starts from): the discs well spread. */
export const STILL_TIME = 8;

/** Fixed pseudo-random seeds in 0..1, the same on every launch so the field never jumps.
 * A sine hash, so the dots fall in no visible rows. */
export function seeds(count: number = PARTICLES): Vec3[] {
  const hash = (v: number): number => {
    const x = Math.sin(v) * 43758.5453;
    return x - Math.floor(x);
  };
  return [...Array<number>(count).keys()].map((i): Vec3 => [
    hash(i * 12.9898 + 1),
    hash(i * 78.233 + 2),
    hash(i * 39.425 + 3),
  ]);
}

/** The busiest window across every provider, in basis points; 0 with no reading. */
export function busiestBp(snapshot: Snapshot | null): number {
  let most = 0;
  for (const view of snapshot?.providers ?? []) {
    if (!view.enabled) continue;
    const u = view.usage;
    if (u.state !== "known" && u.state !== "stale") continue;
    for (const meter of u.reading.meters)
      if (meter.kind === "window") most = Math.max(most, meter.used_bp);
  }
  return most;
}

/** How warm a dot at height `sy` (0 bottom, 1 top) is at `heatBp`, 0..1. */
export function warmth(heatBp: number, sy: number): number {
  return clamp((clamp(heatBp, 0, 10000) / 10000) * 1.5 - (1 - sy) * 0.6, 0, 1);
}

/** How much of a dot at height `sy` shows: it fades into the page toward the bottom. */
export function presence(sy: number): number {
  return clamp(sy * 2 - 0.55, 0, 1);
}

/** The fixed camera: straight on, a little back. */
export function backdropView(aspect: number): View {
  return viewFrom([0, 0, 30], [0, 0, 0], aspect, 0.8);
}

/** The three depths: how far forward, how large, how strong. */
const LAYERS = [
  { z: 8, size: 0.2, alpha: 0.5 },
  { z: 0, size: 0.14, alpha: 0.55 },
  { z: -10, size: 0.12, alpha: 0.5 },
] as const;

/**
 * The field at time `t` seconds (a fixed time for a still frame), seen through `view` on a
 * canvas of `aspect` (width / height). One in three dots is hollow, like the waffle's
 * empty cells; a dot is either the faint tone or, as the plan warms, the accent.
 */
export function backdrop(
  field: readonly Vec3[],
  heatBp: number,
  palette: Palette,
  t: number,
  view: View,
  aspect: number,
): Picture {
  const dots = pass();
  const spanX = 27 * aspect;
  field.forEach((seed, i) => {
    const layer = LAYERS[i % 3];
    if (layer === undefined) return;
    const sx: number = seed[0];
    const sy: number = seed[1];
    const sz: number = seed[2];
    const phase = i * 1.7;
    const drift = 1.2 - (i % 3) * 0.35;
    const x =
      (sx - 0.5) * spanX * (1 + (8 - layer.z) * 0.03) +
      Math.sin(t * 0.07 + phase) * drift;
    const y = (sy - 0.5) * 22 + Math.cos(t * 0.09 + phase * 0.6) * drift * 0.5;
    const height = clamp((y + 11) / 22, 0, 1);
    // A dot is warm or not: no in-between tints, the waffle has two colours.
    const warm = warmth(heatBp, height) > 0.35 + sz * 0.6;
    mark(
      dots.data,
      [x, y, layer.z],
      layer.size * (0.75 + sz * 0.6),
      view,
      rgba(
        warm ? palette.alert : palette.faint,
        layer.alpha * presence(height),
      ),
      i % 3 === 1,
    );
  });
  return { ground: null, passes: [dots] };
}
