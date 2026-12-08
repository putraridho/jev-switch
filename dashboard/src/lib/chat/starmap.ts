// The running turn as a star map (the rail's "This turn", design A+B "atlas
// constellations"): a quiet printed plate holding one short constellation per phase.
// Consecutive steps of the same family merge into one mark sized by how many steps it
// holds: a circle to look (read, search, web, other tools), a square to write (edit, new
// file), a triangle to act (command, hand-off, task list). A failed step is a red triangle,
// the running step the only mark with a halo. Time runs left to right; phases alternate
// above and below a faint, undrawn curve. Everything is deterministic: the same turn always
// draws the same plate. Plus the view maths for zooming, panning and rotating it. Pure.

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

/* ------------------------------------------------------------------ steps */

/** What a step did, finer than its family: the card counts these. */
export type StepKind =
  | "read"
  | "search"
  | "web"
  | "other"
  | "edit"
  | "create"
  | "command"
  | "handoff"
  | "bookkeeping";

/** The three families a mark's shape tells apart. */
export type Family = "look" | "write" | "act";

/** What a mark is drawn as: a family, or one of the two special states. */
export type MarkKind = Family | "failed" | "running";

export const FAMILY: Record<StepKind, Family> = {
  read: "look",
  search: "look",
  web: "look",
  other: "look",
  edit: "write",
  create: "write",
  command: "act",
  handoff: "act",
  bookkeeping: "act",
};

export type Step = {
  index: number;
  kind: StepKind;
  state: StepState;
  /** The file, command, pattern or brief ("" when the provider named none). */
  target: string;
  added: number;
  removed: number;
  /** A command's exit code when known. */
  exit: number | null;
  /** The first line of what the tool said back, for a failure's card. */
  output: string;
};

const WEB = /web|fetch|url/i;

/** The kind of step a call is. */
export function stepKind(tool: ChatToolCall): StepKind {
  const what = classify(tool);
  const name = splitSummary(tool.summary).name.toLowerCase();
  switch (what.kind) {
    case "read":
      if (WEB.test(name)) return "web";
      // A command that only looks (rg, cat, ls) is a search, not an act.
      return what.read === "file" ? "read" : "search";
    case "edit": {
      // Only a tool that writes a whole file makes a new one: an edit that only adds
      // lines is still an edit.
      const created = /^write|write_to_file|create/i.test(name);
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

/** The steps of a turn's calls, in order. Only the latest call can be running. */
export function stepsOf(tools: readonly ChatToolCall[], live: boolean): Step[] {
  const states = callStates(tools, live);
  const last = tools.length - 1;
  return tools.map((tool, index) => {
    const kind = stepKind(tool);
    const raw = states[index] ?? "plain";
    const state: StepState =
      raw === "running" && (index !== last || !live) ? "plain" : raw;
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
      state,
      target:
        target === splitSummary(tool.summary).name && kind !== "other"
          ? ""
          : target,
      added: tool.edit?.added.length ?? 0,
      removed: tool.edit?.removed.length ?? 0,
      exit: kind === "command" && tool.ok !== null ? exitCode(tool) : null,
      output:
        (tool.output_preview ?? "")
          .split("\n")
          .map((line) => line.trim())
          .find((line) => line !== "" && !/^exit/i.test(line)) ?? "",
    };
  });
}

/* ----------------------------------------------------------------- phases */

export type Phase = {
  index: number;
  name: string;
  /** The steps it holds, in order. */
  steps: readonly Step[];
};

/** The most runs one constellation holds before a long phase splits. */
export const MAX_PHASE_RUNS = 8;

/**
 * A turn's phases. A provider updating its task list closes the phase it was working in
 * (a task-list update before any work joins the phase it opens). A phase of more than
 * MAX_PHASE_RUNS runs splits into even parts at run boundaries, so a turn whose provider
 * keeps no task list still reads as short constellations.
 */
export function phasesOf(steps: readonly Step[]): Phase[] {
  const parts: Step[][] = [];
  let current: Step[] = [];
  let worked = false;
  for (const step of steps) {
    current.push(step);
    if (step.kind !== "bookkeeping") worked = true;
    else if (worked) {
      parts.push(current);
      current = [];
      worked = false;
    }
  }
  if (current.length > 0) {
    // Trailing task-list updates with no work after them stay with the phase before.
    const prev = parts.at(-1);
    if (!worked && prev) prev.push(...current);
    else parts.push(current);
  }
  const split = parts.flatMap((part) => {
    const runs = splitRuns(part);
    if (runs.length <= MAX_PHASE_RUNS) return [part];
    const pieces = Math.ceil(runs.length / MAX_PHASE_RUNS);
    const per = Math.ceil(runs.length / pieces);
    const out: Step[][] = [];
    for (let k = 0; k < runs.length; k += per)
      out.push(runs.slice(k, k + per).flat());
    return out;
  });
  return split.map((part, index) => ({
    index,
    name: phaseName(part),
    steps: part,
  }));
}

const DOING: Record<Family, string> = {
  look: "Reading",
  write: "Editing",
  act: "Running",
};

/** The last part of a path ("src/lib/a.ts" → "a.ts"). */
function basename(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/** A command's program and its subcommand: "./node_modules/.bin/vitest run x" → "vitest
 * run", "cargo clippy --all" → "cargo clippy". */
function program(command: string): string {
  const words = command.split(/\s+/);
  const name = basename(words[0] ?? "");
  const second = words[1];
  return second && /^[a-z][\w-]*$/i.test(second) ? `${name} ${second}` : name;
}

/** The value that comes up most often (the first on a tie), or null. */
function commonest<T>(values: readonly T[]): T | null {
  const counts = new Map<T, number>();
  let best: T | null = null;
  for (const v of values) {
    const n = (counts.get(v) ?? 0) + 1;
    counts.set(v, n);
    if (best === null || n > (counts.get(best) ?? 0)) best = v;
  }
  return best;
}

/**
 * A short name for a phase from what it did most: "Reading store.ts", "Editing index.ts",
 * "Running pnpm test", "Searching". Task-list updates do not count.
 */
export function phaseName(steps: readonly Step[]): string {
  const work = steps.filter((s) => s.kind !== "bookkeeping");
  const family = commonest(work.map((s) => FAMILY[s.kind])) ?? "act";
  const mine = work.filter((s) => FAMILY[s.kind] === family);
  if (family === "act") {
    const command = commonest(
      mine
        .filter((s) => s.kind === "command" && s.target !== "")
        .map((s) => program(s.target)),
    );
    if (command !== null) return `Running ${command}`;
    return mine.some((s) => s.kind === "handoff") ? "Handing off" : "Planning";
  }
  // A file counts once per read, and once per line changed by an edit, so a phase is
  // named for the file it reshaped most rather than the first it touched.
  const files = mine
    .filter(
      (s) => s.kind === "read" || s.kind === "edit" || s.kind === "create",
    )
    .filter((s) => s.target !== "")
    .flatMap((s) =>
      Array<string>(Math.max(1, s.added + s.removed)).fill(basename(s.target)),
    );
  const file = commonest(files);
  if (file !== null) return `${DOING[family]} ${file}`;
  return family === "look" ? "Searching" : "Editing";
}

/* ------------------------------------------------------------ runs, marks */

/** The family a step's mark takes (failed and running are their own). */
export function markKindOf(step: Step): MarkKind {
  if (step.state === "failed") return "failed";
  if (step.state === "running") return "running";
  return FAMILY[step.kind];
}

/** Steps cut into runs of one mark kind; failed and running steps stand alone. */
function splitRuns(steps: readonly Step[]): Step[][] {
  const out: Step[][] = [];
  for (const step of steps) {
    const kind = markKindOf(step);
    const last = out.at(-1);
    const first = last?.[0];
    if (
      last &&
      first &&
      markKindOf(first) === kind &&
      kind !== "failed" &&
      kind !== "running"
    )
      last.push(step);
    else out.push([step]);
  }
  return out;
}

/** One mark on the plate: a run (expanded) or a group of runs (rail). */
export type Mark = {
  /** Its place in time order (and the key the keyboard walks by). */
  index: number;
  kind: MarkKind;
  phase: number;
  steps: readonly Step[];
  /** Where it would sit with nothing in its way, in plate units. */
  tx: number;
  ty: number;
};

/** The runs of a turn: maximal sequences of one family within one phase. */
export function runsOf(phases: readonly Phase[]): Omit<Mark, "tx" | "ty">[] {
  const out: Omit<Mark, "tx" | "ty">[] = [];
  for (const phase of phases)
    for (const run of splitRuns(phase.steps)) {
      const first = run[0];
      if (!first) continue;
      out.push({
        index: out.length,
        kind: markKindOf(first),
        phase: phase.index,
        steps: run,
      });
    }
  return out;
}

/* ----------------------------------------------------------------- layout */

/** The reference plate every layout is made on. */
export const PLATE_W = 720;
export const PLATE_H = 480;
const PAD = 56;
const GAP = 1.4;
const BOW = 34;
const LIFT = [-104, 112, -50, 128, -112, 96, -36] as const;
const ANG = [-38, 32, -52, 22, -28, 46, -18] as const;
const STEP = 34;
const ITERATIONS = 300;

export type Mode = "rail" | "expanded";

/** Rail canvas the reference scale is made for; the layout never changes with size. */
const RAIL_REF = { w: 280, h: 170 };

/** How plate units map to screen px in a canvas of this size. */
export function plateScale(mode: Mode, width: number, height: number): number {
  const fit = Math.min(width / PLATE_W, height / PLATE_H);
  return mode === "rail" ? fit * 0.94 : fit;
}

/** The fixed scale the collision rule is measured at (0.333 in the rail, 1 expanded). */
export const REF_SCALE: Record<Mode, number> = {
  rail: plateScale("rail", RAIL_REF.w, RAIL_REF.h),
  expanded: 1,
};

const cycle = (list: readonly number[], i: number): number =>
  list[i % list.length] ?? 0;

/** The faint upward bow the phases sit along (never drawn). */
export function baseY(x: number): number {
  return PLATE_H / 2 + 8 - BOW * (1 - ((x - PLATE_W / 2) / (PLATE_W / 2)) ** 2);
}

/** Each phase's centre on the plate, by its share of the runs. */
export function phaseCentres(runsPerPhase: readonly number[]): Point[] {
  const total =
    runsPerPhase.reduce((a, n) => a + n, 0) +
    Math.max(0, runsPerPhase.length - 1) * GAP;
  let acc = 0;
  return runsPerPhase.map((n, p) => {
    const mid = acc + n / 2;
    acc += n + GAP;
    const x = PAD + ((PLATE_W - 2 * PAD) * mid) / (total || 1);
    return { x, y: baseY(x) + cycle(LIFT, p) };
  });
}

/** Where every run would sit: one short line per phase, at its phase's angle. */
export function runTargets(
  runs: readonly Omit<Mark, "tx" | "ty">[],
  phaseCount: number,
): Mark[] {
  const byPhase = [...Array(phaseCount).keys()].map((p) =>
    runs.filter((r) => r.phase === p),
  );
  const centres = phaseCentres(byPhase.map((rs) => rs.length));
  return runs.map((run) => {
    const mine = byPhase[run.phase] ?? [];
    const k = mine.indexOf(run);
    const n = mine.length;
    const p = run.phase;
    const a = (cycle(ANG, p) * Math.PI) / 180;
    const t = (k - (n - 1) / 2) * STEP;
    const wig = Math.sin(1.9 * k + p) * 9;
    const c = centres[p] ?? { x: PLATE_W / 2, y: PLATE_H / 2 };
    return {
      ...run,
      tx: c.x + Math.cos(a) * t - Math.sin(a) * wig,
      ty: c.y + Math.sin(a) * t + Math.cos(a) * wig,
    };
  });
}

/** The rail's marks: every run of one (phase, family) as one mark at their mean target;
 * failed and running stay their own. */
export function railGroups(runs: readonly Mark[]): Mark[] {
  const groups = new Map<
    string,
    { mark: Mark; steps: Step[]; x: number; y: number; k: number }
  >();
  for (const run of runs) {
    const key =
      run.kind === "failed" || run.kind === "running"
        ? `x${String(run.index)}`
        : `${String(run.phase)}:${run.kind}`;
    const g = groups.get(key);
    if (g) {
      g.steps.push(...run.steps);
      g.x += run.tx;
      g.y += run.ty;
      g.k += 1;
    } else
      groups.set(key, {
        mark: run,
        steps: [...run.steps],
        x: run.tx,
        y: run.ty,
        k: 1,
      });
  }
  return [...groups.values()]
    .map((g) => ({
      ...g.mark,
      steps: g.steps,
      tx: g.x / g.k,
      ty: g.y / g.k,
    }))
    .sort((a, b) => (a.steps[0]?.index ?? 0) - (b.steps[0]?.index ?? 0))
    .map((m, index) => ({ ...m, index }));
}

/** A mark's size in screen px (before zoom): by step count, failed and running fixed. */
export function markRadius(
  mark: Pick<Mark, "kind" | "steps">,
  mode: Mode,
): number {
  const rail = mode === "rail";
  if (mark.kind === "failed") return rail ? 4.2 : 6.2;
  if (mark.kind === "running") return rail ? 2.8 : 4;
  const n = Math.max(1, mark.steps.length);
  return rail ? 2.6 + 1.15 * Math.sqrt(n - 1) : 3.6 + 1.7 * Math.sqrt(n - 1);
}

/** How far a mark's ink reaches from its centre, for radius `r`. */
export function markExtent(kind: MarkKind, r: number): number {
  switch (kind) {
    case "look":
      return r;
    case "write":
      return r * 1.13;
    case "act":
    case "failed":
      return r * 1.35;
    case "running":
      return r + runningGap(r) + 1.1;
  }
}

/** The running mark's gap between its core and its outline. */
export function runningGap(r: number): number {
  return Math.max(3, 0.9 * r);
}

/** A mark placed on the plate. */
export type Placed = Mark & {
  /** Plate units. */
  x: number;
  y: number;
  /** Screen px at zoom 1. */
  r: number;
  ext: number;
};

/** Pulls each mark toward its target and pushes overlapping pairs apart (300 rounds),
 * kept inside the plate's margin. Deterministic. */
function relax(
  points: { x: number; y: number; tx: number; ty: number; rc: number }[],
  margin: number,
): void {
  for (let it = 0; it < ITERATIONS; it++) {
    for (let a = 0; a < points.length; a++) {
      const p = points[a];
      if (!p) continue;
      p.x += (p.tx - p.x) * 0.02;
      p.y += (p.ty - p.y) * 0.02;
      for (let b = a + 1; b < points.length; b++) {
        const q = points[b];
        if (!q) continue;
        const dx = q.x - p.x;
        const dy = q.y - p.y;
        const d = Math.hypot(dx, dy) || 0.01;
        const m = p.rc + q.rc;
        if (d < m) {
          const k = ((m - d) / d) * 0.5;
          p.x -= dx * k;
          p.y -= dy * k;
          q.x += dx * k;
          q.y += dy * k;
        }
      }
      p.x = Math.max(margin + p.rc, Math.min(PLATE_W - margin - p.rc, p.x));
      p.y = Math.max(margin + p.rc, Math.min(PLATE_H - margin - p.rc, p.y));
    }
  }
}

/** Collision padding (screen px) and plate margin per mode. */
const COLLIDE = {
  rail: { pad: 5, margin: 26 },
  expanded: { pad: 9, margin: 30 },
} as const;

/** The collision radius of a placed mark, in plate units. */
export function collisionRadius(ext: number, mode: Mode): number {
  return (ext + COLLIDE[mode].pad) / REF_SCALE[mode];
}

/** Lays a turn's steps out as marks on the plate. */
export function layoutMarks(
  steps: readonly Step[],
  mode: Mode,
): { phases: Phase[]; marks: Placed[] } {
  const phases = phasesOf(steps);
  const runs = runTargets(runsOf(phases), phases.length);
  const marks = mode === "rail" ? railGroups(runs) : runs;
  const placed = marks.map((m) => {
    const r = markRadius(m, mode);
    const ext = markExtent(m.kind, r);
    return { ...m, r, ext, x: m.tx, y: m.ty, rc: collisionRadius(ext, mode) };
  });
  relax(placed, COLLIDE[mode].margin);
  return {
    phases,
    marks: placed.map((m): Placed => ({
      index: m.index,
      kind: m.kind,
      phase: m.phase,
      steps: m.steps,
      tx: m.tx,
      ty: m.ty,
      x: m.x,
      y: m.y,
      r: m.r,
      ext: m.ext,
    })),
  };
}

/* ------------------------------------------------------------------ shapes */

const f = (n: number): string => n.toFixed(2);

/** A mark's outline as a path centred on 0,0: circle, rounded square or triangle. */
export function markPath(kind: MarkKind, r: number): string {
  if (kind === "write") {
    const s = 1.6 * r;
    const c = 0.14 * s;
    const h = s / 2;
    return (
      `M${f(-h + c)} ${f(-h)}H${f(h - c)}Q${f(h)} ${f(-h)} ${f(h)} ${f(-h + c)}` +
      `V${f(h - c)}Q${f(h)} ${f(h)} ${f(h - c)} ${f(h)}H${f(-h + c)}` +
      `Q${f(-h)} ${f(h)} ${f(-h)} ${f(h - c)}V${f(-h + c)}Q${f(-h)} ${f(-h)} ${f(-h + c)} ${f(-h)}Z`
    );
  }
  if (kind === "act" || kind === "failed") {
    const R = 1.3 * r;
    const pts = [-90, 30, 150].map((d) => {
      const a = (d * Math.PI) / 180;
      return `${f(R * Math.cos(a))} ${f(R * Math.sin(a) + R * 0.13)}`;
    });
    return `M${pts.join("L")}Z`;
  }
  return `M${f(-r)} 0a${f(r)} ${f(r)} 0 1 0 ${f(2 * r)} 0a${f(r)} ${f(r)} 0 1 0 ${f(-2 * r)} 0Z`;
}

/** The legend: one entry per mark kind. */
export const LEGEND: readonly { kind: MarkKind; label: string }[] = [
  { kind: "look", label: "Look" },
  { kind: "write", label: "Write" },
  { kind: "act", label: "Act" },
  { kind: "failed", label: "Failed" },
  { kind: "running", label: "Running" },
];

/* --------------------------------------------------- lines, labels (screen) */

export type Point = { x: number; y: number };

/** A mark as drawn: screen position and screen extent. */
export type Drawn = { mark: Placed; at: Point; ext: number };

/** A link between two marks next to each other in time: a quadratic curve from (x1, y1)
 * through the control point (cx, cy) to (x2, y2). `from` and `to` are the marks' indexes;
 * `into` is the link into the running mark; `cross` joins two phases. */
export type Link = {
  x1: number;
  y1: number;
  cx: number;
  cy: number;
  x2: number;
  y2: number;
  from: number;
  to: number;
  into: boolean;
  cross: boolean;
};

/** A point `u` (0..1) along a link's curve. */
export function linkPoint(l: Link, u: number): Point {
  const k = 1 - u;
  return {
    x: k * k * l.x1 + 2 * k * u * l.cx + u * u * l.x2,
    y: k * k * l.y1 + 2 * k * u * l.cy + u * u * l.y2,
  };
}

/** How many marks other than its own ends a link's curve runs through. */
function crossings(l: Link, drawn: readonly Drawn[]): number {
  let n = 0;
  for (const d of drawn) {
    if (d.mark.index === l.from || d.mark.index === l.to) continue;
    for (let s = 1; s < 16; s++) {
      const p = linkPoint(l, s / 16);
      if (Math.hypot(p.x - d.at.x, p.y - d.at.y) <= d.ext + 1) {
        n++;
        break;
      }
    }
  }
  return n;
}

/** The turn as one flow (DESIGN: Flashboard 3D, locked 8 Dec 2026; "lines are links"):
 * exactly one link between each pair of marks next to each other in time, across phases
 * too, trimmed `ext + 5` clear of both ends. A link within a phase is straight; one between
 * phases bows a little, to whichever side runs through the fewest other marks. Too short a
 * link is left out. */
export function constellationLines(drawn: readonly Drawn[]): Link[] {
  const order = [...drawn].sort((a, b) => a.mark.index - b.mark.index);
  const out: Link[] = [];
  for (let k = 0; k < order.length - 1; k++) {
    const a = order[k];
    const b = order[k + 1];
    if (!a || !b) continue;
    const dx = b.at.x - a.at.x;
    const dy = b.at.y - a.at.y;
    const d = Math.hypot(dx, dy);
    const ga = a.ext + 5;
    const gb = b.ext + 5;
    if (d < ga + gb + 3) continue;
    const ux = dx / d;
    const uy = dy / d;
    const x1 = a.at.x + ux * ga;
    const y1 = a.at.y + uy * ga;
    const x2 = b.at.x - ux * gb;
    const y2 = b.at.y - uy * gb;
    const cross = a.mark.phase !== b.mark.phase;
    const base = {
      x1,
      y1,
      x2,
      y2,
      from: a.mark.index,
      to: b.mark.index,
      into: b.mark.kind === "running",
      cross,
    };
    const bows = cross ? [0.22, -0.22, 0.4, -0.4, 0] : [0];
    const links = bows.map((bow): Link => ({
      ...base,
      cx: (x1 + x2) / 2 - uy * bow * d,
      cy: (y1 + y2) / 2 + ux * bow * d,
    }));
    const best = links.reduce((m, l) =>
      crossings(l, drawn) < crossings(m, drawn) ? l : m,
    );
    out.push(best);
  }
  return out;
}

/** The marks next to `index` in time (and itself): what a hover lights. */
export function neighbours(index: number): Set<number> {
  return new Set([index - 1, index, index + 1]);
}

/** A cluster of dust round each mark, more specks the more steps it holds: `mark` is the
 * mark's index, (dx, dy) the offset from its centre in units of its extent. The same every
 * time. */
export function clusters(
  drawn: readonly Drawn[],
): { mark: number; dx: number; dy: number; r: number }[] {
  const hash = (v: number): number => {
    const x = Math.sin(v) * 43758.5453;
    return x - Math.floor(x);
  };
  return drawn.flatMap((d) => {
    const n = Math.min(36, 5 + d.mark.steps.length * 3);
    return [...Array<number>(n).keys()].map((i) => {
      const seed = d.mark.index * 97 + i * 13.37;
      const a = hash(seed) * Math.PI * 2;
      const k = 1.5 + Math.abs(hash(seed + 1) - hash(seed + 2)) * 2.4;
      return {
        mark: d.mark.index,
        dx: Math.cos(a) * k,
        dy: Math.sin(a) * k,
        r: 0.35 + hash(seed + 3) * 0.5,
      };
    });
  });
}

/** A box on screen (a card the label must keep clear of). */
export type Box = { x0: number; y0: number; x1: number; y1: number };

/** Where a phase's name goes: below its marks, else above, at small x offsets, clear of
 * every mark by `ext + 4`, of every box in `avoid` and inside the canvas; null when
 * nowhere fits. */
export function labelSpot(
  name: string,
  phase: number,
  drawn: readonly Drawn[],
  width: number,
  height: number,
  avoid: readonly Box[] = [],
): Point | null {
  const mine = drawn.filter((d) => d.mark.phase === phase);
  if (mine.length === 0) return null;
  const cx = mine.reduce((a, d) => a + d.at.x, 0) / mine.length;
  const top = Math.min(...mine.map((d) => d.at.y - d.ext));
  const bottom = Math.max(...mine.map((d) => d.at.y + d.ext));
  const w = name.length * 6.4 + 6;
  const h = 14;
  for (let dy = 0; dy < 40; dy += 5)
    for (const dx of [0, 18, -18, 36, -36])
      for (const spot of [
        { x: cx + dx, y: bottom + 16 + dy },
        { x: cx + dx, y: top - 12 - dy },
      ]) {
        const x = spot.x;
        const y = spot.y;
        const box = {
          x0: x - w / 2,
          x1: x + w / 2,
          y0: y - h / 2,
          y1: y + h / 2,
        };
        if (
          box.x0 < 6 ||
          box.x1 > width - 6 ||
          box.y0 < 6 ||
          box.y1 > height - 6
        )
          continue;
        const hit = drawn.some((d) => {
          const nx = Math.max(box.x0, Math.min(d.at.x, box.x1));
          const ny = Math.max(box.y0, Math.min(d.at.y, box.y1));
          return Math.hypot(nx - d.at.x, ny - d.at.y) < d.ext + 4;
        });
        const covered = avoid.some(
          (a) =>
            box.x0 < a.x1 && box.x1 > a.x0 && box.y0 < a.y1 && box.y1 > a.y0,
        );
        if (!hit && !covered) return { x, y };
      }
  return null;
}

/**
 * Where a card of `w` × `h` goes beside a mark at `at` (extent `ext`) in a `width` ×
 * `height` canvas: 14 px right of the mark, else left of it, vertically centred and kept
 * 8 px inside. When neither side has room (a narrow rail) it goes below the mark, or above
 * it in the lower half, and may reach past the canvas. It never covers the mark.
 */
export function cardSpot(
  at: Point,
  ext: number,
  w: number,
  h: number,
  width: number,
  height: number,
): Point {
  const y = Math.max(8, Math.min(height - h - 8, at.y - h / 2));
  const right = at.x + ext + 14;
  if (right + w <= width - 8) return { x: right, y };
  const left = at.x - ext - 14 - w;
  if (left >= 8) return { x: left, y };
  const x = Math.max(8, Math.min(width - w - 8, at.x - w / 2));
  return at.y < height / 2
    ? { x, y: at.y + ext + 10 }
    : { x, y: at.y - ext - 10 - h };
}

/** The mark under a screen point: the nearest whose edge is within 12 px. */
export function hitTest(drawn: readonly Drawn[], at: Point): number | null {
  let best: number | null = null;
  let bestD = Infinity;
  for (const d of drawn) {
    const gap = Math.hypot(d.at.x - at.x, d.at.y - at.y) - d.ext;
    if (gap < bestD) {
      bestD = gap;
      best = d.mark.index;
    }
  }
  return bestD < 12 ? best : null;
}

/* ------------------------------------------------------------------- words */

const NOUN: Record<StepKind, [string, string]> = {
  read: ["read", "reads"],
  search: ["search", "searches"],
  web: ["web fetch", "web fetches"],
  other: ["tool", "tools"],
  edit: ["edit", "edits"],
  create: ["new file", "new files"],
  command: ["command", "commands"],
  handoff: ["hand-off", "hand-offs"],
  bookkeeping: ["task update", "task updates"],
};

const LABEL: Record<Family, string> = {
  look: "Look",
  write: "Write",
  act: "Act",
};

const ING: Record<StepKind, string> = {
  read: "reading",
  search: "searching",
  web: "fetching",
  other: "using",
  edit: "editing",
  create: "writing",
  command: "running",
  handoff: "handing off",
  bookkeeping: "updating the task list",
};

const KIND_TITLE: Record<StepKind, string> = {
  read: "Read",
  search: "Search",
  web: "Web fetch",
  other: "Tool",
  edit: "Edit",
  create: "New file",
  command: "Command",
  handoff: "Hand-off",
  bookkeeping: "Task update",
};

const n = (k: number, [one, many]: [string, string]): string =>
  `${String(k)} ${k === 1 ? one : many}`;

/** What a mark's card says. */
export type Card = {
  title: string;
  /** "2–13 / 81". */
  range: string;
  /** The latest step's file, command or query ("" when none). */
  detail: string;
  /** "7 searches · 4 reads", or a failure's or running step's result. */
  meta: string;
  added: number;
  removed: number;
  phase: string;
};

/** A mark's card. */
export function cardOf(
  mark: Pick<Mark, "kind" | "phase" | "steps">,
  phases: readonly Phase[],
  total: number,
): Card {
  const steps = mark.steps;
  const first = steps[0];
  const last = steps.at(-1);
  const a = (first?.index ?? 0) + 1;
  const b = (last?.index ?? 0) + 1;
  const range = `${a === b ? String(a) : `${String(a)}–${String(b)}`} / ${String(total)}`;
  const phase = phases[mark.phase]?.name ?? "";
  const edits = steps.filter((s) => FAMILY[s.kind] === "write");
  const added = edits.reduce((x, s) => x + s.added, 0);
  const removed = edits.reduce((x, s) => x + s.removed, 0);
  const detail = last?.target ?? "";
  if (mark.kind === "failed" && last) {
    const exit = last.exit !== null ? `exit ${String(last.exit)}` : "failed";
    const why = last.output ? ` · ${last.output}` : "";
    return {
      title: `${KIND_TITLE[last.kind]} failed`,
      range,
      detail,
      meta: exit + why,
      added,
      removed,
      phase,
    };
  }
  if (mark.kind === "running" && last) {
    return {
      title: `Running · ${NOUN[last.kind][0]}`,
      range,
      detail,
      meta: "running",
      added,
      removed,
      phase,
    };
  }
  const family =
    mark.kind === "failed" || mark.kind === "running" ? "act" : mark.kind;
  return {
    title: `${LABEL[family]} · ${n(steps.length, ["step", "steps"])}`,
    range,
    detail,
    meta: breakdown(steps),
    added,
    removed,
    phase,
  };
}

/** "7 searches · 4 reads · 1 web fetch": kinds, largest count first. */
export function breakdown(steps: readonly Step[]): string {
  const counts = new Map<StepKind, number>();
  for (const s of steps) counts.set(s.kind, (counts.get(s.kind) ?? 0) + 1);
  return [...counts.entries()]
    .sort((x, y) => y[1] - x[1])
    .map(([k, c]) => n(c, NOUN[k]))
    .join(" · ");
}

/** A card in one line, for screen readers. */
export function cardWords(card: Card): string {
  const diff =
    card.added + card.removed > 0
      ? `, ${String(card.added)} lines added, ${String(card.removed)} removed`
      : "";
  const detail = card.detail ? `, ${card.detail}` : "";
  return `${card.title}, steps ${card.range.replace(" / ", " of ")}${detail}, ${card.meta}${diff}, ${card.phase}`;
}

/** "now searching CHANGELOG.md", or "" when nothing runs. */
export function nowWords(steps: readonly Step[]): string {
  const running = steps.find((s) => s.state === "running");
  if (!running) return "";
  return `${ING[running.kind]}${running.target ? ` ${basename(running.target)}` : ""}`;
}

/** The plate's summary: "This turn: 81 steps in 7 phases, now searching CHANGELOG.md,
 * 1 failed command". */
export function summaryOf(
  steps: readonly Step[],
  phases: readonly Phase[],
): string {
  const parts = [
    `This turn: ${n(steps.length, ["step", "steps"])} in ${n(phases.length, ["phase", "phases"])}`,
  ];
  const now = nowWords(steps);
  if (now) parts.push(`now ${now}`);
  const failed = steps.filter((s) => s.state === "failed");
  if (failed.length > 0) {
    const commands = failed.every((s) => s.kind === "command");
    parts.push(
      n(
        failed.length,
        commands
          ? ["failed command", "failed commands"]
          : ["failed step", "failed steps"],
      ),
    );
  }
  return parts.join(", ");
}

/* -------------------------------------------------------------------- view */

/** How the plate sits in its canvas: scale, offset (screen px) and turn (radians). */
export type ViewState = { zoom: number; x: number; y: number; angle: number };

/** Zoom limits, relative to the fitted view. */
export const MIN_ZOOM = 0.5;
export const MAX_ZOOM = 6;

/** The view that fits the plate into a `width` × `height` canvas, centred, unturned. */
export function fitView(mode: Mode, width: number, height: number): ViewState {
  const zoom = plateScale(mode, width, height);
  return {
    zoom,
    x: (width - PLATE_W * zoom) / 2,
    y: (height - PLATE_H * zoom) / 2,
    angle: 0,
  };
}

/** How much closer than the whole plate a fit may come when a turn has few marks. */
export const FIT_CLOSER = 1.8;
/** Room kept around the marks when fitting them, in plate units. */
const FIT_MARGIN = 70;

/**
 * The view that fits the marks themselves: early in a turn, when a few marks sit in one
 * corner of the plate, it comes closer (at most FIT_CLOSER × the whole-plate fit) and
 * centres them, so the plate never shows three dots in an empty frame. With no marks it is
 * the whole-plate fit.
 */
export function fitMarks(
  mode: Mode,
  width: number,
  height: number,
  marks: readonly Pick<Placed, "x" | "y">[],
): ViewState {
  const whole = fitView(mode, width, height);
  if (marks.length === 0) return whole;
  const xs = marks.map((m) => m.x);
  const ys = marks.map((m) => m.y);
  const x0 = Math.min(...xs) - FIT_MARGIN;
  const x1 = Math.max(...xs) + FIT_MARGIN;
  const y0 = Math.min(...ys) - FIT_MARGIN;
  const y1 = Math.max(...ys) + FIT_MARGIN;
  const zoom = Math.max(
    whole.zoom,
    Math.min(
      whole.zoom * FIT_CLOSER,
      (width * 0.94) / (x1 - x0),
      (height * 0.94) / (y1 - y0),
    ),
  );
  return {
    zoom,
    x: width / 2 - ((x0 + x1) / 2) * zoom,
    y: height / 2 - ((y0 + y1) / 2) * zoom,
    angle: 0,
  };
}

/** A phase's name on the plate, with how many steps it holds. */
export type PhaseLabel = {
  phase: number;
  name: string;
  count: number;
  at: Point;
};

/** Every phase's name (cut to `maxChars` with an ellipsis), placed clear of the marks and
 * of each other; a name that finds no room is left out (the card and the list still say
 * it). */
export function phaseLabels(
  phases: readonly Phase[],
  drawn: readonly Drawn[],
  width: number,
  height: number,
  maxChars = 40,
): PhaseLabel[] {
  const taken: Box[] = [];
  return phases.flatMap((phase): PhaseLabel[] => {
    const count = phase.steps.length;
    const name =
      phase.name.length > maxChars
        ? `${phase.name.slice(0, maxChars - 1).trimEnd()}…`
        : phase.name;
    const text = `${name} ${String(count)}`;
    const at = labelSpot(text, phase.index, drawn, width, height, taken);
    if (at === null) return [];
    const w = text.length * 6.4 + 6;
    taken.push({
      x0: at.x - w / 2,
      x1: at.x + w / 2,
      y0: at.y - 9,
      y1: at.y + 9,
    });
    return [{ phase: phase.index, name, count, at }];
  });
}

/** Faint background specks for a `width` × `height` plate: the same every time. */
export function dust(width: number, height: number): (Point & { r: number })[] {
  const n = Math.round((width * height) / 1400);
  const hash = (v: number): number => {
    const x = Math.sin(v) * 43758.5453;
    return x - Math.floor(x);
  };
  return [...Array<number>(n).keys()].map((i) => ({
    x: hash(i * 12.9898 + 1) * width,
    y: hash(i * 78.233 + 2) * height,
    r: 0.45 + hash(i * 39.425 + 3) * 0.55,
  }));
}

/** Keeps a zoom within MIN_ZOOM…MAX_ZOOM of the fitted scale `fit`. */
export function clampZoom(zoom: number, fit: number): number {
  return Math.min(fit * MAX_ZOOM, Math.max(fit * MIN_ZOOM, zoom));
}

/** Where a plate point lands on screen. */
export function toScreen(p: Point, v: ViewState): Point {
  const c = Math.cos(v.angle);
  const s = Math.sin(v.angle);
  return {
    x: (p.x * c - p.y * s) * v.zoom + v.x,
    y: (p.x * s + p.y * c) * v.zoom + v.y,
  };
}

/** The plate point under a screen point. */
export function fromScreen(p: Point, v: ViewState): Point {
  const c = Math.cos(v.angle);
  const s = Math.sin(v.angle);
  const x = (p.x - v.x) / v.zoom;
  const y = (p.y - v.y) / v.zoom;
  return { x: x * c + y * s, y: -x * s + y * c };
}

/** Zooms by `factor` (clamped against the fitted scale `fit`) keeping the plate point
 * under `at` where it is. */
export function zoomAt(
  v: ViewState,
  factor: number,
  at: Point,
  fit: number,
): ViewState {
  const zoom = clampZoom(v.zoom * factor, fit);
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

/** A point between two views, `k` of the way (0…1). */
export function mixView(a: ViewState, b: ViewState, k: number): ViewState {
  return {
    zoom: a.zoom + (b.zoom - a.zoom) * k,
    x: a.x + (b.x - a.x) * k,
    y: a.y + (b.y - a.y) * k,
    angle: a.angle + (b.angle - a.angle) * k,
  };
}

/** How big marks draw at a zoom `u` relative to the fitted view: they shrink with the
 * plate when zoomed out and grow more slowly than the spacing when zoomed in, so they
 * never come to overlap. */
export function markScale(u: number): number {
  return u < 1 ? u : Math.min(2, Math.sqrt(u));
}
