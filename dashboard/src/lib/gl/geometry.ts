// What a 3D view hands the renderer: a Picture, an ordered list of mark passes. Every 3D
// view speaks the waffle's language (Usage's 10 × 10 meter): it is made of dots, filled
// ink dots and hollow ring dots, with one accent colour. A pass is a vertex list of
// camera-facing quads that the fragment shader shapes into a crisp dot or a ring; marks
// are drawn in the order given, so a view lays them out far to near. Builders for the
// shapes the views use. Pure.

import { add, scale, sub, type Vec3, type View } from "./math";

/** A colour and its opacity, 0..1 each. */
export type Rgba = readonly [number, number, number, number];

export const rgba = (c: Vec3, alpha: number): Rgba => [c[0], c[1], c[2], alpha];

/** `c` with its opacity scaled by `k`. */
export const fade = (c: Rgba, k: number): Rgba => [c[0], c[1], c[2], c[3] * k];

/** A list of marks, drawn in order over what came before. A `glow` pass adds its light to
 * what is under it instead of covering it, so dense dots build brightness on a dark ground
 * (the night panel in the dark theme); on a light ground every pass covers. */
export type Pass = { data: number[]; glow?: boolean };

/** One picture: the ground colour (null keeps the page behind) and the passes, in order. */
export type Picture = { ground: Vec3 | null; passes: Pass[] };

/** Floats per vertex: position(3), uv(2), rgba(4). */
export const SOFT_STRIDE = 9;

/** How far a hollow mark's uv is shifted along u: the shader reads it as "draw a ring". */
export const HOLLOW_SHIFT = 2;

export function pass(glow = false): Pass {
  return glow ? { data: [], glow } : { data: [] };
}

function corner(out: number[], p: Vec3, u: number, v: number, c: Rgba): void {
  out.push(p[0], p[1], p[2], u, v, c[0], c[1], c[2], c[3]);
}

/**
 * A mark of radius `size` at `p`, facing the camera: a filled dot, or with `hollow` a ring
 * (the waffle's empty cell). Two triangles.
 */
export function mark(
  out: number[],
  p: Vec3,
  size: number,
  view: View,
  colour: Rgba,
  hollow = false,
): void {
  if (size <= 0 || colour[3] <= 0) return;
  const r = scale(view.right, size);
  const u = scale(view.up, size);
  const s = hollow ? HOLLOW_SHIFT : 0;
  const a = sub(sub(p, r), u);
  const b = sub(add(p, r), u);
  const c = add(add(p, r), u);
  const d = add(sub(p, r), u);
  corner(out, a, s, 0, colour);
  corner(out, b, s + 1, 0, colour);
  corner(out, c, s + 1, 1, colour);
  corner(out, a, s, 0, colour);
  corner(out, c, s + 1, 1, colour);
  corner(out, d, s, 1, colour);
}

/** How many marks a pass holds. */
export function marks(p: Pass): number {
  return p.data.length / SOFT_STRIDE / 6;
}
