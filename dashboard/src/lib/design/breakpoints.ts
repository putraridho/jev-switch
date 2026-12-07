// The layout breakpoints, in ONE place (system sheet 1, "Width classes"). Everything else
// reads them from here:
//
// - CSS writes `@media (--compact)`, `@media (--wide-up)` and so on. The names below are
//   custom media queries; `customMedia()` (a PostCSS plugin wired into both Vite configs)
//   replaces each one with the query it names at build time. No component writes a raw
//   `min-width`/`max-width` for layout.
// - Script reads the same queries through `viewport` (`src/lib/viewport.svelte.ts`).
//
// All values are in rem, so they follow the Zoom setting: at 200 % a 1024 px window is a
// medium window. Media-query rem is the browser's initial 16 px, not the root font size.

/** A width class: compact < 520, medium 520–899, wide 900–1279, wide+ ≥ 1280 (CSS px at 100 %). */
export type WidthClass = "compact" | "medium" | "wide" | "wideplus";

/** Where each class starts, in rem (compact starts at 0). */
export const BREAKPOINT_REM = {
  medium: 32.5, // 520
  wide: 56.25, // 900
  wideplus: 80, // 1280
} as const;

/** The short-window query: at most 35rem (560 px) tall. It applies on top of any class. */
export const SHORT_MAX_REM = 35;

const m = BREAKPOINT_REM.medium;
const w = BREAKPOINT_REM.wide;
const p = BREAKPOINT_REM.wideplus;

/**
 * Every custom media query the CSS may use, by name (without the leading `--`). The
 * exclusive ends use range syntax, so no class has a sub-pixel gap at fractional zoom.
 */
export const CUSTOM_MEDIA = {
  compact: `(width < ${String(m)}rem)`,
  medium: `(${String(m)}rem <= width < ${String(w)}rem)`,
  wide: `(${String(w)}rem <= width < ${String(p)}rem)`,
  wideplus: `(width >= ${String(p)}rem)`,
  "medium-up": `(width >= ${String(m)}rem)`,
  "wide-up": `(width >= ${String(w)}rem)`,
  "below-wide": `(width < ${String(w)}rem)`,
  "below-wideplus": `(width < ${String(p)}rem)`,
  /** The narrow end of compact (< 360): the Usage top line drops "Updated". */
  "compact-narrow": `(width < 22.5rem)`,
  /** The narrow end of medium (520–639): the header's freshness drops "Updated". */
  "medium-narrow": `(${String(m)}rem <= width < 40rem)`,
  /** The roomy end of medium (720–899): Chat's header spells out the warning legend. */
  "medium-roomy": `(45rem <= width < ${String(w)}rem)`,
  short: `(height <= ${String(SHORT_MAX_REM)}rem)`,
} as const;

/** A custom media name. */
export type CustomMediaName = keyof typeof CUSTOM_MEDIA;

/** The class a width (in CSS px at the default 16 px rem) falls in. */
export function widthClassOf(px: number, remPx = 16): WidthClass {
  const rem = px / remPx;
  if (rem < m) return "compact";
  if (rem < w) return "medium";
  if (rem < p) return "wide";
  return "wideplus";
}
