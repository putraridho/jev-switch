// The ambient backdrop's model (behind the top of Usage, Lunagraph "Flashboard · 3D v2",
// Porcelain): a bokeh field, soft out-of-focus discs at three depths (near ones large and
// soft, far ones small and crisp) drifting slowly. It warms toward the alert colour as the
// busiest plan fills, most near the top, and fades into the page toward the bottom so the
// meters under it keep their contrast. Pure.

import type { Snapshot } from "../ipc/bindings/Snapshot";
import { billboard, rgba, softPass, type Picture } from "./geometry";
import { clamp, mix, viewFrom, type Vec3, type View } from "./math";
import type { Palette } from "./palette";

/** Discs in the field. */
export const PARTICLES = 260;
/** The backdrop's frame interval while it moves: 30 fps is plenty for a slow drift. */
export const FRAME_MS = 33;
/** The moment a still frame shows (and motion starts from): the discs well spread. */
export const STILL_TIME = 8;

/** Fixed pseudo-random seeds in 0..1, the same on every launch so the field never jumps. */
export function seeds(count: number = PARTICLES): Vec3[] {
  return [...Array<number>(count).keys()].map((i): Vec3 => [
    ((i * 9301 + 49297) % 233280) / 233280,
    ((i * 4721 + 1013) % 9973) / 9973,
    ((i * 271) % 997) / 997,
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

/** How warm a disc at height `sy` (0 bottom, 1 top) is at `heatBp`, 0..1. */
export function warmth(heatBp: number, sy: number): number {
  return clamp((clamp(heatBp, 0, 10000) / 10000) * 1.5 - (1 - sy) * 0.6, 0, 1);
}

/** How much of a disc at height `sy` shows: it fades into the page toward the bottom. */
export function presence(sy: number): number {
  return clamp(sy * 2 - 0.55, 0, 1);
}

/** The fixed camera: straight on, a little back. */
export function backdropView(aspect: number): View {
  return viewFrom([0, 0, 30], [0, 0, 0], aspect, 0.8);
}

/** The three depths: how far forward, how large, how strong. Near discs are the blurred
 * ones, so they are large and faint; far ones are small and crisp. */
const LAYERS = [
  { z: 8, size: 1.6, alpha: 0.3 },
  { z: 0, size: 0.8, alpha: 0.38 },
  { z: -10, size: 0.2, alpha: 0.4 },
] as const;

/**
 * The field at time `t` seconds (a fixed time for a still frame), seen through `view` on a
 * canvas of `aspect` (width / height). On a dark page the discs add light.
 */
export function backdrop(
  field: readonly Vec3[],
  heatBp: number,
  palette: Palette,
  t: number,
  view: View,
  aspect: number,
): Picture {
  const dark = isDark(palette);
  const cool = dark ? palette.faint : mix(palette.faint, palette.paper, 0.5);
  const hot = dark ? palette.alert : mix(palette.alert, palette.paper, 0.2);
  const soft = softPass("glow", dark, false);
  const crisp = softPass("dot", dark, false);
  const spanX = 27 * aspect;
  field.forEach((seed, i) => {
    const layer = LAYERS[i % 3];
    if (layer === undefined) return;
    const far = i % 3 === 2;
    // Fewer crisp specks than soft discs, so the field never competes with dot meters.
    if (far && i % 2 === 1) return;
    const sx = seed[0];
    const sy = seed[1];
    const sz = seed[2];
    const phase = i * 1.7;
    const drift = 1.2 - (i % 3) * 0.35;
    const x =
      (sx - 0.5) * spanX * (1 + (8 - layer.z) * 0.03) +
      Math.sin(t * 0.07 + phase) * drift;
    const y = (sy - 0.5) * 22 + Math.cos(t * 0.09 + phase * 0.6) * drift * 0.5;
    const height = clamp((y + 11) / 22, 0, 1);
    const k = clamp(warmth(heatBp, height) + (sz - 0.5) * 0.5, 0, 1);
    billboard(
      (far ? crisp : soft).data,
      [x, y, layer.z],
      layer.size * (0.7 + sz * 0.7),
      view,
      rgba(mix(cool, hot, k), layer.alpha * presence(height)),
    );
  });
  return { ground: null, fog: palette.paper, passes: [soft, crisp] };
}

/** Whether a palette is the dark one: its paper is darker than its ink. */
export function isDark(palette: Palette): boolean {
  const light = (c: Vec3): number => c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
  return light(palette.paper) < light(palette.ink);
}
