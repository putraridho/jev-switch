// Which palette the document uses (UI-04). The stored Settings › Theme decides: `system`
// follows `prefers-color-scheme`, `light` and `dark` set `<html data-theme>`. A `theme=`
// in the URL fragment (screen tests, fixtures, the gallery) overrides the stored choice
// until the user picks a theme in this session.
//
// Plain module, no runes: `boot.ts` applies the URL override before anything renders.

import type { Theme } from "./ipc/bindings/Theme";
import { hashParams } from "./hash";

/** A palette forced on the document; `null` follows the system. */
export type ForcedTheme = "light" | "dark" | null;

/** The theme a URL fragment forces, if any. */
export function themeFromHash(hash: string): ForcedTheme {
  const theme = hashParams(hash).get("theme");
  return theme === "light" || theme === "dark" ? theme : null;
}

/** What the document shows for a stored setting and an override. */
export function resolveTheme(
  setting: Theme,
  override: ForcedTheme,
): ForcedTheme {
  if (override !== null) return override;
  return setting === "system" ? null : setting;
}

/** Writes a forced theme to `<html data-theme>`, or removes it to follow the system. */
export function writeTheme(theme: ForcedTheme, root: HTMLElement): void {
  if (theme === null) delete root.dataset["theme"];
  else root.dataset["theme"] = theme;
}

/** Keeps the document's theme in step with the stored setting. */
export function createThemeSync(
  override: ForcedTheme,
  root: HTMLElement,
): (setting: Theme, loaded: boolean) => void {
  let forced = override;
  let last: Theme | null = null;
  writeTheme(forced, root);
  return (setting, loaded) => {
    if (!loaded) return;
    // A choice made now beats the URL: the user is looking at the result.
    if (last !== null && last !== setting) forced = null;
    last = setting;
    writeTheme(resolveTheme(setting, forced), root);
  };
}
