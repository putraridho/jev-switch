// The running turn as a constellation (the rail's "This turn"): every tool call is a star,
// its shape says what kind of step it was, its size how much it changed, and faint lines
// join the stars in the order they happened. The layout is a seeded random walk: each new
// star lands near the one before at a seeded angle, at a spot no other star is near, so the
// picture looks natural, nothing overlaps, and stars already placed never move as the turn
// grows. Plus the view maths for zooming, panning and turning it. Pure.

import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";
import {
  callStates,
  classify,
  editPath,
  exitCode,
  readTarget,
  splitSummary,
  type StepState,
} from "./steps";

/** What a star stands for; each kind has its own shape. */
export type StarKind =
  | "read"
  | "edit"
  | "create"
  | "command"
  | "search"
  | "web"
  | "bookkeeping"
  | "handoff"
  | "other";

export type Star = {
  index: number;
  kind: StarKind;
  state: StepState;
  /** "Read", "Edit", "Created", "Ran", "Searched", "Fetched", "Task list", … */
  verb: string;
  /** The file, command, pattern or brief, as the provider said it ("" when none). */
  target: string;
  added: number;
  removed: number;
  /** A command's exit code when known. */
  exit: number | null;
  /** 0…1: how much the step weighs (lines changed), for its size. */
  weight: number;
};

const WEB = /web|fetch|url/i;

/** The kind of star a call is. */
export function starKind(tool: ChatToolCall): StarKind {
  const what = classify(tool);
  const name = splitSummary(tool.summary).name.toLowerCase();
  switch (what.kind) {
    case "read":
      if (WEB.test(name)) return "web";
      return what.read === "search"
        ? "search"
        : what.read === "command"
          ? "command"
          : "read";
    case "edit": {
      const created =
        /^write|write_to_file|create/i.test(name) ||
        (tool.edit !== null &&
          tool.edit.removed.length === 0 &&
          tool.edit.added.length > 0);
      return created ? "create" : "edit";
    }
    case "command":
      return "command";
    case "bookkeeping":
      return "bookkeeping";
    case "handoff":
      return "handoff";
    case "other":
      return WEB.test(name) ? "web" : "other";
  }
}

const VERB: Record<StarKind, string> = {
  read: "Read",
  edit: "Edit",
  create: "Created",
  command: "Ran",
  search: "Searched",
  web: "Fetched",
  bookkeeping: "Task list",
  handoff: "Handed off",
  other: "Used",
};

/** The stars of a turn's calls, in order. */
export function starsOf(tools: readonly ChatToolCall[], live: boolean): Star[] {
  const states = callStates(tools, live);
  return tools.map((tool, index) => {
    const kind = starKind(tool);
    const added = tool.edit?.added.length ?? 0;
    const removed = tool.edit?.removed.length ?? 0;
    const target =
      kind === "edit" || kind === "create"
        ? (editPath(tool) ?? "")
        : kind === "other"
          ? tool.summary
          : kind === "bookkeeping"
            ? ""
            : readTarget(tool);
    return {
      index,
      kind,
      state: states[index] ?? "plain",
      verb: VERB[kind],
      target:
        target === splitSummary(tool.summary).name && kind !== "other"
          ? ""
          : target,
      added,
      removed,
      exit: kind === "command" && tool.ok !== null ? exitCode(tool) : null,
      weight: Math.min(1, Math.log10(1 + added + removed) / 2.5),
    };
  });
}

/** A star's radius in layout units: bookkeeping is a speck, heavier steps are larger. */
export function starRadius(star: Star): number {
  if (star.kind === "bookkeeping") return 1.8;
  return 4 + star.weight * 4;
}

/** A small seeded random source (mulberry32) from a string. */
export function seeded(seed: string): () => number {
  let h = 1779033703 ^ seed.length;
  for (let i = 0; i < seed.length; i++) {
    h = Math.imul(h ^ seed.charCodeAt(i), 3432918353);
    h = (h << 13) | (h >>> 19);
  }
  let a = h >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export type Point = { x: number; y: number };

/** The usual distance from one star to the next, and the least between any two. */
export const STEP = 30;
export const GAP = 20;
/** How much wider than tall the field of stars grows. */
const ASPECT = 1.35;

/**
 * Where each of `count` stars goes. Star i depends only on the seed and the stars before
 * it, so adding stars never moves the ones already placed. Each lands one to two steps
 * from the star before, in any direction, inside a field that grows with the number of
 * stars (so the picture stays a cluster, not a line), at the first of 24 seeded tries that
 * keeps GAP from every star; if none does it reaches a little further and tries again.
 */
export function layoutStars(count: number, seed: string): Point[] {
  const random = seeded(seed);
  const points: Point[] = [];
  const clear = (p: Point): boolean =>
    points.every((q) => Math.hypot(p.x - q.x, p.y - q.y) >= GAP);
  for (let i = 0; i < count; i++) {
    const prev = points[i - 1];
    if (prev === undefined) {
      points.push({ x: 0, y: 0 });
      continue;
    }
    let placed: Point | null = null;
    for (let reach = 1; placed === null; reach *= 1.3) {
      const field = STEP * Math.sqrt(i + 3) * 0.95 * reach;
      for (let attempt = 0; attempt < 24 && placed === null; attempt++) {
        const angle = random() * Math.PI * 2;
        const distance = STEP * reach * (0.9 + random() * 0.9);
        const p = {
          x: prev.x + Math.cos(angle) * distance,
          y: prev.y + Math.sin(angle) * distance * 0.75,
        };
        // A field wider than tall, the shape of the rail's panel.
        if (Math.hypot(p.x / ASPECT, p.y * ASPECT) <= field && clear(p))
          placed = p;
      }
    }
    points.push(placed);
  }
  return points;
}

/** The box around some points, padded by `pad`. */
export function bounds(
  points: readonly Point[],
  pad: number,
): { x: number; y: number; width: number; height: number } {
  if (points.length === 0)
    return { x: -pad, y: -pad, width: 2 * pad, height: 2 * pad };
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const x = Math.min(...xs) - pad;
  const y = Math.min(...ys) - pad;
  return {
    x,
    y,
    width: Math.max(...xs) + pad - x,
    height: Math.max(...ys) + pad - y,
  };
}

/** How the picture sits in its panel: scale, offset (screen px) and turn (radians). */
export type ViewState = { zoom: number; x: number; y: number; angle: number };

export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 8;

/** The view that fits `points` into a `width` × `height` panel, centred and unturned. */
export function fitView(
  points: readonly Point[],
  width: number,
  height: number,
  pad = 14,
): ViewState {
  const box = bounds(points, pad);
  const zoom = clampZoom(Math.min(width / box.width, height / box.height, 2.5));
  const cx = box.x + box.width / 2;
  const cy = box.y + box.height / 2;
  return {
    zoom,
    x: width / 2 - cx * zoom,
    y: height / 2 - cy * zoom,
    angle: 0,
  };
}

export function clampZoom(zoom: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

/** Where a layout point lands on screen. */
export function toScreen(p: Point, v: ViewState): Point {
  const c = Math.cos(v.angle);
  const s = Math.sin(v.angle);
  return {
    x: (p.x * c - p.y * s) * v.zoom + v.x,
    y: (p.x * s + p.y * c) * v.zoom + v.y,
  };
}

/** The layout point under a screen point. */
export function fromScreen(p: Point, v: ViewState): Point {
  const c = Math.cos(v.angle);
  const s = Math.sin(v.angle);
  const x = (p.x - v.x) / v.zoom;
  const y = (p.y - v.y) / v.zoom;
  return { x: x * c + y * s, y: -x * s + y * c };
}

/** Zooms by `factor` keeping the layout point under `at` (screen px) where it is. */
export function zoomAt(v: ViewState, factor: number, at: Point): ViewState {
  const zoom = clampZoom(v.zoom * factor);
  const fixed = fromScreen(at, v);
  const moved = toScreen(fixed, { ...v, zoom });
  return { ...v, zoom, x: v.x + at.x - moved.x, y: v.y + at.y - moved.y };
}

/** Turns by `delta` radians about the screen point `at`. */
export function rotateAt(v: ViewState, delta: number, at: Point): ViewState {
  const fixed = fromScreen(at, v);
  const turned = { ...v, angle: v.angle + delta };
  const moved = toScreen(fixed, turned);
  return { ...turned, x: v.x + at.x - moved.x, y: v.y + at.y - moved.y };
}

/** Moves by a screen offset. */
export function panBy(v: ViewState, dx: number, dy: number): ViewState {
  return { ...v, x: v.x + dx, y: v.y + dy };
}

/** The SVG transform for a view. */
export function viewTransform(v: ViewState): string {
  const deg = (v.angle * 180) / Math.PI;
  return `translate(${v.x.toFixed(2)} ${v.y.toFixed(2)}) rotate(${deg.toFixed(3)}) scale(${v.zoom.toFixed(4)})`;
}

/** A star's outline, centred on 0,0 with radius `r`: each kind its own shape. */
export function starShape(kind: StarKind | "failed", r: number): string {
  const f = (n: number): string => n.toFixed(2);
  const poly = (pts: readonly Point[]): string =>
    `M${pts.map((p) => `${f(p.x)} ${f(p.y)}`).join("L")}Z`;
  const spikes = (n: number, inner: number, turn = -Math.PI / 2): string =>
    poly(
      [...Array(n * 2).keys()].map((k) => {
        const a = turn + (k * Math.PI) / n;
        const d = k % 2 === 0 ? r : r * inner;
        return { x: Math.cos(a) * d, y: Math.sin(a) * d };
      }),
    );
  const circle = (rr: number): string =>
    `M${f(-rr)} 0a${f(rr)} ${f(rr)} 0 1 0 ${f(2 * rr)} 0a${f(rr)} ${f(rr)} 0 1 0 ${f(-2 * rr)} 0Z`;
  switch (kind) {
    case "read":
    case "bookkeeping":
      return circle(r * 0.8);
    case "search":
      // A ring: the inner circle winds the other way, so it stays hollow.
      return `${circle(r * 0.85)}M${f(-r * 0.45)} 0a${f(r * 0.45)} ${f(r * 0.45)} 0 1 1 ${f(r * 0.9)} 0a${f(r * 0.45)} ${f(r * 0.45)} 0 1 1 ${f(-r * 0.9)} 0Z`;
    case "edit":
      return spikes(4, 0.32);
    case "create":
      return spikes(6, 0.5);
    case "handoff":
      return spikes(5, 0.45);
    case "command":
      return poly([
        { x: 0, y: -r },
        { x: r * 0.75, y: 0 },
        { x: 0, y: r },
        { x: -r * 0.75, y: 0 },
      ]);
    case "web": {
      const w = r * 0.3;
      return poly([
        { x: -w, y: -r },
        { x: w, y: -r },
        { x: w, y: -w },
        { x: r, y: -w },
        { x: r, y: w },
        { x: w, y: w },
        { x: w, y: r },
        { x: -w, y: r },
        { x: -w, y: w },
        { x: -r, y: w },
        { x: -r, y: -w },
        { x: -w, y: -w },
      ]);
    }
    case "other":
      return poly([
        { x: 0, y: -r },
        { x: r * 0.87, y: r * 0.5 },
        { x: -r * 0.87, y: r * 0.5 },
      ]);
    case "failed":
      return spikes(4, 0.22, -Math.PI / 4);
  }
}

/** The legend: each kind in words, in the order a turn usually meets them. */
export const LEGEND: readonly { kind: StarKind | "failed"; label: string }[] = [
  { kind: "read", label: "Read" },
  { kind: "search", label: "Search" },
  { kind: "web", label: "Web" },
  { kind: "edit", label: "Edit" },
  { kind: "create", label: "New file" },
  { kind: "command", label: "Command" },
  { kind: "handoff", label: "Hand-off" },
  { kind: "bookkeeping", label: "Task list" },
  { kind: "other", label: "Other tool" },
  { kind: "failed", label: "Failed" },
];

/** A star in words, for its tooltip and the list screen readers get. */
export function starWords(star: Star, total: number): string {
  const head = `Step ${String(star.index + 1)} of ${String(total)}: ${star.verb}`;
  const parts = [star.target ? `${head} ${star.target}` : head];
  if (star.added > 0) parts.push(`${String(star.added)} lines added`);
  if (star.removed > 0) parts.push(`${String(star.removed)} removed`);
  const status = starStatus(star);
  if (status) parts.push(status);
  return parts.join(", ");
}

/** "exit 0", "exit 2", "failed", "running", or "". */
export function starStatus(star: Star): string {
  if (star.state === "running") return "running";
  if (star.exit !== null) return `exit ${String(star.exit)}`;
  if (star.state === "failed") return "failed";
  return "";
}
