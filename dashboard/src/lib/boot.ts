// The first import of the entry module (DESIGN 9.7): set the theme on <html> from the URL
// fragment before anything renders, so a dark override never flashes the light theme. The
// stored Settings › Theme takes over once settings load (`theme.ts`, `App.svelte`).
import { createThemeSync, themeFromHash } from "./theme";

export const syncTheme =
  typeof document !== "undefined" && typeof window !== "undefined"
    ? createThemeSync(
        themeFromHash(window.location.hash),
        document.documentElement,
      )
    : (): void => undefined;
