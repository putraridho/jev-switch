// Types and pure helpers of the data-display primitives. They live outside the .svelte
// files so that tsc and the type-checked lint rules can see them.

/** S15: one meter, four sizes. `mini` is solid dots only, no outline, no marker. `fluid`
 * is sized by its container's `--waffle-pitch` (the Usage screens' fluid rules). */
export type WaffleSize =
  "large" | "medium" | "small" | "rail" | "mini" | "fluid";

/** The waffle's drawing box in grid units: ten 24-unit cells plus 16 for the marker. */
export const WAFFLE_BOX = { width: 256, height: 240 } as const;

/** The narrowest fluid waffle (screen px) that still names its dots on hover: 12 px pitch. */
export const DOT_TOOLTIP_MIN_WIDTH = 128;

/** S41: a word with an icon, flat. Alert only past the mark; amber only for stale. */
export type StatusKind = "near_limit" | "stale" | "healthy" | "no_source";

export interface DetailRow {
  label: string;
  value: string;
  /** The value is past a threshold. */
  alert?: boolean;
}

/** S26: the reading's age in words; stale from 5 minutes 1 second. */
export function freshness(
  atMs: number,
  nowMs: number,
): { text: string; stale: boolean } {
  const seconds = Math.max(0, Math.floor((nowMs - atMs) / 1000));
  const amount =
    seconds < 60
      ? `${String(seconds)}\u2009s`
      : seconds < 3600
        ? `${String(Math.floor(seconds / 60))} min`
        : `${String(Math.floor(seconds / 3600))} h`;
  return { text: `Updated ${amount} ago`, stale: seconds > 300 };
}

/** The glyphs an `IconButton` can draw (S11). */
export type IconName = "refresh" | "close" | "back" | "more";

/** One entry of a `Menu` (S38). */
/** What a parent can do with a mounted Menu (through `bind:this`). */
export interface MenuHandle {
  /** Opens the menu as a context menu at a pointer position (window coordinates). */
  openAt: (x: number, y: number) => void;
}

export interface MenuItem {
  label: string;
  onselect: () => void;
  /** A key that does the same, drawn at the right. */
  shortcut?: string;
  destructive?: boolean;
  /** A separator above this item. */
  separated?: boolean;
}

/** A table column (S43). */
export interface TableColumn {
  label: string;
  /** Right aligned, in the mono face. */
  numeric?: boolean;
  /** How the column's cells read: the row's name is strong, secondary facts are muted. */
  tone?: "strong" | "muted";
}

/** One table cell; `alert` marks a figure past the warning mark. */
export interface TableCell {
  text: string;
  tone?: "alert" | "muted";
}

export type SortDirection = "ascending" | "descending";
