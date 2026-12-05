// The ambient backdrop's model (behind the top of Usage): a slow field of particles that
// warms from ink toward the alert colour as the busiest plan fills, most near the top, and
// fades into the page toward the bottom so the meters under it keep their contrast. Pure.

import type { Snapshot } from "../ipc/bindings/Snapshot";
import { emptyFrame, vertex, type Frame } from "./geometry";
import {
  clamp,
  lookAt,
  mix,
  multiply,
  perspective,
  type Mat4,
  type Vec3,
} from "./math";
import type { Palette } from "./palette";

/** Particles at full density. */
export const PARTICLES = 1100;
/** The backdrop's frame interval while it moves: 30 fps is plenty for a slow drift. */
export const FRAME_MS = 33;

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

/** How warm a particle at height `sy` (0 bottom, 1 top) is at `heatBp`, 0..1. */
export function warmth(heatBp: number, sy: number): number {
  return clamp((clamp(heatBp, 0, 10000) / 10000) * 1.5 - (1 - sy) * 0.9, 0, 1);
}

/** How much of a particle at height `sy` shows: it fades into the page toward the bottom. */
export function presence(sy: number): number {
  return clamp(sy * 1.6 - 0.15, 0, 1);
}

/** The fixed camera: straight on, a little back. */
export function backdropCamera(aspect: number): Mat4 {
  return multiply(
    perspective(0.9, aspect, 0.5, 200),
    lookAt([0, 0, 26], [0, 0, 0]),
  );
}

/**
 * The field at time `t` seconds (0 for a still frame), for a canvas of `aspect`
 * (width / height). `dark` draws the points a little larger and stronger, since a dark
 * ground swallows small ones.
 */
export function backdrop(
  field: readonly Vec3[],
  heatBp: number,
  palette: Palette,
  t: number,
  aspect: number,
  dark: boolean,
): Frame {
  const frame = emptyFrame();
  frame.pointSize = dark ? 5 : 4;
  frame.pointAlpha = dark ? 0.85 : 0.55;
  const cool = mix(palette.faint, palette.ink, 0.35);
  const spanX = 22 * aspect;
  field.forEach((seed, i) => {
    const sx = seed[0];
    const sy = seed[1];
    const sz = seed[2];
    const x = (sx - 0.5) * spanX + Math.sin(t * 0.12 + i) * 1.2;
    const y = (sy - 0.5) * 20 + Math.cos(t * 0.17 + i * 0.7) * 0.8;
    const z = (sz - 0.5) * 24;
    const colour = mix(
      palette.paper,
      mix(cool, palette.alert, warmth(heatBp, sy)),
      presence(sy),
    );
    vertex(frame.points, [x, y, z], colour);
  });
  return frame;
}

/** Whether a palette is the dark one: its paper is darker than its ink. */
export function isDark(palette: Palette): boolean {
  const light = (c: Vec3): number => c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
  return light(palette.paper) < light(palette.ink);
}
