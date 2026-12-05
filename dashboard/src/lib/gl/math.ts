// The little linear algebra the 3D views need: vectors, column-major 4×4 matrices, a
// perspective camera that orbits a target, and projection back to screen pixels. Pure.

export type Vec3 = readonly [number, number, number];
/** A column-major 4×4 matrix, as WebGL takes it. */
export type Mat4 = readonly number[];

export const clamp = (value: number, low: number, high: number): number =>
  Math.min(high, Math.max(low, value));

export function sub(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

export function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export function scale(a: Vec3, k: number): Vec3 {
  return [a[0] * k, a[1] * k, a[2] * k];
}

export function cross(a: Vec3, b: Vec3): Vec3 {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

export function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

export function normalize(v: Vec3): Vec3 {
  const length = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / length, v[1] / length, v[2] / length];
}

/** Linear blend of two colours or points. */
export function mix(a: Vec3, b: Vec3, t: number): Vec3 {
  return [
    a[0] + (b[0] - a[0]) * t,
    a[1] + (b[1] - a[1]) * t,
    a[2] + (b[2] - a[2]) * t,
  ];
}

/** Eases a 0..1 progress out (fast start, soft landing). */
export function easeOut(x: number): number {
  return 1 - Math.pow(1 - clamp(x, 0, 1), 3);
}

/** A settling spring for an entrance: 0 at 0, one soft overshoot, 1 from 1.6 on. */
export function spring(x: number): number {
  if (x <= 0) return 0;
  if (x >= 1.6) return 1;
  return 1 - Math.exp(-5.5 * x) * Math.cos(8 * x);
}

/** A perspective projection; `fov` is the vertical field of view in radians. */
export function perspective(
  fov: number,
  aspect: number,
  near: number,
  far: number,
): Mat4 {
  const f = 1 / Math.tan(fov / 2);
  return [
    f / aspect,
    0,
    0,
    0,
    0,
    f,
    0,
    0,
    0,
    0,
    (far + near) / (near - far),
    -1,
    0,
    0,
    (2 * far * near) / (near - far),
    0,
  ];
}

/** The view from `eye` toward `target`, with +y up. */
export function lookAt(eye: Vec3, target: Vec3): Mat4 {
  const z = normalize(sub(eye, target));
  const x = normalize(cross([0, 1, 0], z));
  const y = cross(z, x);
  return [
    x[0],
    y[0],
    z[0],
    0,
    x[1],
    y[1],
    z[1],
    0,
    x[2],
    y[2],
    z[2],
    0,
    -dot(x, eye),
    -dot(y, eye),
    -dot(z, eye),
    1,
  ];
}

export function multiply(a: Mat4, b: Mat4): Mat4 {
  const out: number[] = new Array<number>(16).fill(0);
  for (let col = 0; col < 4; col++)
    for (let row = 0; row < 4; row++) {
      let sum = 0;
      for (let k = 0; k < 4; k++)
        sum += (a[k * 4 + row] ?? 0) * (b[col * 4 + k] ?? 0);
      out[col * 4 + row] = sum;
    }
  return out;
}

/** Where the camera sits around its target: yaw and pitch in radians, distance in units. */
export type Orbit = { yaw: number; pitch: number; distance: number };

/** The pitch range: never under the floor, never straight down. */
export const PITCH = { min: 0.1, max: 1.4 } as const;

/** Turns an orbit by a drag or a key press, keeping the pitch in range. */
export function turn(orbit: Orbit, dYaw: number, dPitch: number): Orbit {
  return {
    ...orbit,
    yaw: orbit.yaw + dYaw,
    pitch: clamp(orbit.pitch + dPitch, PITCH.min, PITCH.max),
  };
}

/** A camera: its projection-times-view matrix, where it is, and its screen axes in the
 * scene (billboards and ribbons face it along them). */
export type View = { matrix: Mat4; eye: Vec3; right: Vec3; up: Vec3 };

/** The camera at `eye` looking at `target`; `fov` is vertical, in radians. */
export function viewFrom(
  eye: Vec3,
  target: Vec3,
  aspect: number,
  fov: number,
): View {
  const z = normalize(sub(eye, target));
  const right = normalize(cross([0, 1, 0], z));
  return {
    matrix: multiply(perspective(fov, aspect, 0.5, 300), lookAt(eye, target)),
    eye,
    right,
    up: cross(z, right),
  };
}

/** The camera for an orbit around `target`. */
export function orbitView(
  orbit: Orbit,
  aspect: number,
  target: Vec3 = [0, 0, 0],
  fov = 0.62,
): View {
  const yaw = orbit.yaw;
  const pitch = orbit.pitch;
  const distance = orbit.distance;
  const eye: Vec3 = [
    target[0] + distance * Math.cos(pitch) * Math.sin(yaw),
    target[1] + distance * Math.sin(pitch),
    target[2] + distance * Math.cos(pitch) * Math.cos(yaw),
  ];
  return viewFrom(eye, target, aspect, fov);
}

/** Where a point lands on a canvas `width` × `height` CSS pixels; null behind the camera. */
export function project(
  m: Mat4,
  p: Vec3,
  width: number,
  height: number,
): { x: number; y: number } | null {
  const at = (i: number): number => m[i] ?? 0;
  const cx = at(0) * p[0] + at(4) * p[1] + at(8) * p[2] + at(12);
  const cy = at(1) * p[0] + at(5) * p[1] + at(9) * p[2] + at(13);
  const cw = at(3) * p[0] + at(7) * p[1] + at(11) * p[2] + at(15);
  if (cw <= 0) return null;
  return {
    x: ((cx / cw) * 0.5 + 0.5) * width,
    y: (1 - ((cy / cw) * 0.5 + 0.5)) * height,
  };
}

/** Parses a colour as a token resolves to (`#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`) into
 * 0..1 channels; null for anything else. */
export function parseColor(text: string): Vec3 | null {
  const value = text.trim().toLowerCase();
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/.exec(value);
  if (hex !== null) {
    const digits = hex[1] ?? "";
    const full =
      digits.length === 3 ? digits.replace(/./g, "$&$&") : digits.slice(0, 6);
    const channel = (at: number): number =>
      parseInt(full.slice(at, at + 2), 16) / 255;
    return [channel(0), channel(2), channel(4)];
  }
  const rgb = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)/.exec(value);
  if (rgb !== null) {
    const channel = (part: string | undefined): number =>
      Math.min(255, Number(part)) / 255;
    return [channel(rgb[1]), channel(rgb[2]), channel(rgb[3])];
  }
  return null;
}
