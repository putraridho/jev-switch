// The width class and the short flag for script, from the same queries the CSS uses
// (`src/lib/design/breakpoints.ts`). Prefer CSS (`@media (--compact)`) for layout; use this
// only when the markup itself changes with the class (a menu that becomes a bottom sheet,
// a waffle size passed as a prop).

import {
  CUSTOM_MEDIA,
  type CustomMediaName,
  type WidthClass,
} from "./design/breakpoints";

function watch(name: CustomMediaName, set: (on: boolean) => void): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function")
    return false;
  const media = window.matchMedia(CUSTOM_MEDIA[name]);
  media.addEventListener("change", (event) => {
    set(event.matches);
  });
  return media.matches;
}

let medium = $state(false);
let wide = $state(false);
let wideplus = $state(false);
let short = $state(false);

medium = watch("medium-up", (on) => {
  medium = on;
});
wide = watch("wide-up", (on) => {
  wide = on;
});
wideplus = watch("wideplus", (on) => {
  wideplus = on;
});
short = watch("short", (on) => {
  short = on;
});

export const viewport = {
  /** compact < 520, medium 520–899, wide 900–1279, wideplus ≥ 1280 (CSS px at 100 % zoom). */
  get cls(): WidthClass {
    if (wideplus) return "wideplus";
    if (wide) return "wide";
    if (medium) return "medium";
    return "compact";
  },
  /** The window is at most 560 px tall (applies on top of any class). */
  get short(): boolean {
    return short;
  },
  /** The class is wide or wide+ (at least 900 px): the large waffle (S15, S51). */
  get wide(): boolean {
    return wide;
  },
  /** The class is compact (below 520 px): menus become bottom sheets, dialogs go full width. */
  get compact(): boolean {
    return !medium;
  },
};
