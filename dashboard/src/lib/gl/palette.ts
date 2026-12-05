// The theme colours a 3D view draws with, read from the design tokens on the document, and
// a watch that tells a view when the theme or the motion preference changes.

import { parseColor, type Vec3 } from "./math";

export type Palette = {
  paper: Vec3;
  ink: Vec3;
  muted: Vec3;
  faint: Vec3;
  rule: Vec3;
  alert: Vec3;
  /** The desk behind panels: the night panel's ground. */
  desk: Vec3;
  /** Success: a worker or step that finished well. */
  added: Vec3;
};

/** The token each palette entry follows. */
const TOKENS: Record<keyof Palette, string> = {
  paper: "--color-paper",
  ink: "--color-ink",
  muted: "--color-muted",
  faint: "--color-faint",
  rule: "--color-rule",
  alert: "--color-critical-fill",
  desk: "--color-desk",
  added: "--color-added",
};

/** Light-theme values, for an engine that resolves no tokens. */
const FALLBACK: Palette = {
  paper: [0.98, 0.973, 0.957],
  ink: [0.149, 0.149, 0.165],
  muted: [0.384, 0.365, 0.329],
  faint: [0.541, 0.514, 0.467],
  rule: [0.867, 0.847, 0.804],
  alert: [0.851, 0.341, 0.227],
  desk: [0.945, 0.933, 0.906],
  added: [0.184, 0.42, 0.153],
};

/** The palette as the tokens resolve on `root` now (an element in a theme scope reads
 * that scope's palette). */
export function readPalette(root: HTMLElement): Palette {
  const style = getComputedStyle(root);
  const read = (key: keyof Palette): Vec3 =>
    parseColor(style.getPropertyValue(TOKENS[key])) ?? FALLBACK[key];
  return {
    paper: read("paper"),
    ink: read("ink"),
    muted: read("muted"),
    faint: read("faint"),
    rule: read("rule"),
    alert: read("alert"),
    desk: read("desk"),
    added: read("added"),
  };
}

export function prefersReducedMotion(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/** Calls `changed` when the theme (`<html data-theme>`, the system scheme) or the motion
 * preference changes. Returns the function that stops watching. */
export function watchLook(changed: () => void): () => void {
  const root = document.documentElement;
  const observer = new MutationObserver(changed);
  observer.observe(root, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
  const queries =
    typeof window.matchMedia === "function"
      ? [
          window.matchMedia("(prefers-color-scheme: dark)"),
          window.matchMedia("(prefers-reduced-motion: reduce)"),
        ]
      : [];
  for (const query of queries) query.addEventListener("change", changed);
  return () => {
    observer.disconnect();
    for (const query of queries) query.removeEventListener("change", changed);
  };
}
