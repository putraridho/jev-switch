// The splitter's rules (docs/ui-foundation.md, Splitter): how a drag, a key or the window
// changes a resizable panel's width. Pure: the component and the panels store call these.

import type { PanelSize } from "../ipc/bindings/PanelSize";
import type { PanelSizes } from "../ipc/bindings/PanelSizes";

/** A resizable panel, by its stored name. */
export type PanelKey = keyof PanelSizes;

/** A panel's limits in CSS px, and whether dragging past the minimum folds it away. */
export type PanelSpec = {
  min: number;
  max: number;
  collapsible: boolean;
};

/** Every resizable panel's limits. */
export const panelSpecs: Record<PanelKey, PanelSpec> = {
  chat_sidebar: { min: 200, max: 420, collapsible: true },
  chat_rail: { min: 240, max: 520, collapsible: true },
  settings_nav: { min: 176, max: 360, collapsible: true },
  settings_detail: { min: 300, max: 640, collapsible: false },
};

/** Every panel at the design's default width, shown (a fresh install). */
export const defaultPanelSizes: PanelSizes = {
  chat_sidebar: { width: null, collapsed: false },
  chat_rail: { width: null, collapsed: false },
  settings_nav: { width: null, collapsed: false },
  settings_detail: { width: null, collapsed: false },
};

/** The chat panel never gets narrower than this beside its side panels (the composer's
 *  one-row layout starts at 30rem; 25rem keeps the send row whole). */
export const CHAT_MIN = 400;
/** Settings' page content keeps this much beside its nav and detail. */
export const SETTINGS_CONTENT_MIN = 360;

/** ← / → move the splitter by this much; with Shift by `KEY_STEP_BIG`. */
export const KEY_STEP = 16;
export const KEY_STEP_BIG = 64;
/** How long after the last change the sizes are written (once for a burst of keys). */
export const PERSIST_DELAY_MS = 250;
/** How far past the minimum a drag must go before the panel folds away. */
export const COLLAPSE_PAST = 48;

/** `value` inside `[min, max]` (a max below the min yields the min). */
export function clampWidth(value: number, min: number, max: number): number {
  return Math.round(Math.max(min, Math.min(max, value)));
}

/** The widest the panel may be now: its own max, and no more than the room it has. */
export function maxNow(spec: PanelSpec, room: number): number {
  return Math.max(spec.min, Math.min(spec.max, Math.floor(room)));
}

/** The splitter's position as the panel's state: a width, or folded away. */
export type SplitState = { width: number; collapsed: boolean };

/** Which way the panel lies from its splitter: `start` (the splitter is on its right edge,
 *  moving it right grows the panel) or `end` (the splitter is on its left edge). */
export type PanelEdge = "start" | "end";

/** The panel's state while its splitter is dragged `delta` px (rightwards positive) from
 *  where the drag began. A drag that began collapsed starts from zero. */
export function dragTo(
  start: SplitState,
  delta: number,
  edge: PanelEdge,
  spec: PanelSpec,
  max: number,
): SplitState {
  const from = start.collapsed ? 0 : start.width;
  const raw = from + (edge === "start" ? delta : -delta);
  if (spec.collapsible && raw < spec.min - COLLAPSE_PAST)
    return { width: start.width, collapsed: true };
  return { width: clampWidth(raw, spec.min, max), collapsed: false };
}

/** A splitter key, as the keyboard sends it. */
export type SplitKey = {
  key: string;
  shiftKey: boolean;
};

/** The panel's state after a key on its splitter, or `null` when the key is not one of
 *  the splitter's (←/→ by 16 px, Shift by 64; Home and End; Enter folds and restores). */
export function keyTo(
  state: SplitState,
  event: SplitKey,
  edge: PanelEdge,
  spec: PanelSpec,
  max: number,
): SplitState | null {
  const step = event.shiftKey ? KEY_STEP_BIG : KEY_STEP;
  switch (event.key) {
    case "ArrowLeft":
    case "ArrowRight": {
      const right = event.key === "ArrowRight";
      const grow = right === (edge === "start");
      if (state.collapsed)
        return grow ? { width: spec.min, collapsed: false } : state;
      const next = state.width + (grow ? step : -step);
      return { width: clampWidth(next, spec.min, max), collapsed: false };
    }
    case "Home":
      return { width: spec.min, collapsed: false };
    case "End":
      return { width: clampWidth(max, spec.min, max), collapsed: false };
    case "Enter":
      if (!spec.collapsible) return null;
      return { width: state.width, collapsed: !state.collapsed };
    default:
      return null;
  }
}

/** The width a panel shows: its stored width brought inside its limits and the room it
 *  has now (the window may have shrunk since it was stored), or `null` for the design's
 *  default. The stored value is kept, so a wider window gets it back. */
export function shownWidth(
  size: PanelSize,
  spec: PanelSpec,
  room: number,
): number | null {
  if (size.width === null) return null;
  return clampWidth(size.width, spec.min, maxNow(spec, room));
}

/** The size to store after the splitter moved to `next`, from the stored `size` that
 *  showed `shown` px. Folding away or bringing back keeps the stored width (a default
 *  stays the default); only a new width replaces it. */
export function nextSize(
  size: PanelSize,
  shown: number,
  next: SplitState,
): PanelSize {
  const width =
    !next.collapsed && next.width !== shown ? next.width : size.width;
  return { width, collapsed: next.collapsed };
}
