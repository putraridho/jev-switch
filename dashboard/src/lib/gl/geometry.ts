// What a 3D view hands the renderer: flat vertex lists, every vertex position(3), normal(3)
// and colour(3). Builders for the shapes the views use. Pure.

import type { Vec3 } from "./math";

/** Floats per vertex: position, normal, colour. */
export const STRIDE = 9;

/** One picture: lit triangles, unlit lines and round soft points. */
export type Frame = {
  triangles: number[];
  lines: number[];
  points: number[];
  /** Point diameter in CSS pixels. */
  pointSize: number;
  /** Point opacity, 0..1. */
  pointAlpha: number;
};

export function emptyFrame(): Frame {
  return {
    triangles: [],
    lines: [],
    points: [],
    pointSize: 4,
    pointAlpha: 1,
  };
}

const UP: Vec3 = [0, 1, 0];

/** Adds one vertex (lines and points have no real normal: they are drawn unlit). */
export function vertex(
  out: number[],
  p: Vec3,
  colour: Vec3,
  normal: Vec3 = UP,
): void {
  out.push(...p, ...normal, ...colour);
}

/** A curve sampled at `segments` steps as line pairs. */
export function polyline(
  out: number[],
  at: (u: number) => Vec3,
  segments: number,
  colour: Vec3,
): void {
  for (let s = 0; s < segments; s++) {
    vertex(out, at(s / segments), colour);
    vertex(out, at((s + 1) / segments), colour);
  }
}

/** Rings and segments of a sphere: smooth enough at rail size, small enough to rebuild. */
const SPHERE_RINGS = 14;
const SPHERE_SEGMENTS = 20;

/** The point at latitude step `r` and longitude step `s` on the unit sphere. */
function onSphere(r: number, s: number): Vec3 {
  const lat = (r / SPHERE_RINGS) * Math.PI;
  const lon = (s / SPHERE_SEGMENTS) * Math.PI * 2;
  return [
    Math.sin(lat) * Math.cos(lon),
    Math.cos(lat),
    Math.sin(lat) * Math.sin(lon),
  ];
}

/** A smooth sphere of `radius` at `centre`: each vertex's normal is its direction, so it
 * shades round. */
export function sphere(
  out: number[],
  centre: Vec3,
  radius: number,
  colour: Vec3,
): void {
  const at = (n: Vec3): Vec3 => [
    centre[0] + n[0] * radius,
    centre[1] + n[1] * radius,
    centre[2] + n[2] * radius,
  ];
  for (let r = 0; r < SPHERE_RINGS; r++)
    for (let s = 0; s < SPHERE_SEGMENTS; s++) {
      const a = onSphere(r, s);
      const b = onSphere(r + 1, s);
      const c = onSphere(r + 1, s + 1);
      const d = onSphere(r, s + 1);
      for (const n of [a, b, c, a, c, d]) vertex(out, at(n), colour, n);
    }
}

/** Vertices one `sphere` call adds. */
export const SPHERE_VERTICES = SPHERE_RINGS * SPHERE_SEGMENTS * 6;

/** A sphere drawn as three rings (equator and two meridians), as line pairs. */
export function sphereRings(
  out: number[],
  centre: Vec3,
  radius: number,
  colour: Vec3,
): void {
  const circles: readonly ((a: number) => Vec3)[] = [
    (a) => [Math.cos(a), 0, Math.sin(a)],
    (a) => [Math.cos(a), Math.sin(a), 0],
    (a) => [0, Math.sin(a), Math.cos(a)],
  ];
  for (const circle of circles)
    polyline(
      out,
      (u) => {
        const n = circle(u * Math.PI * 2);
        return [
          centre[0] + n[0] * radius,
          centre[1] + n[1] * radius,
          centre[2] + n[2] * radius,
        ];
      },
      SPHERE_SEGMENTS * 2,
      colour,
    );
}
