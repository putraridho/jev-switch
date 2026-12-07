// Every setting row of Settings, by id: the page it is on and the words search looks
// through. The rows themselves are drawn by `SettingItem.svelte` from the same ids, so a
// search result is the real row with its live control.

import { providerHint, providerName, providerOrder } from "../copy";
import type { PageKey } from "./pages";

/** The keys of the shortcut list, split into the two panels of the Keyboard page. */
export type Shortcut = {
  /** Keycaps; "to" between two is drawn as a word ("1 to 5"). */
  keys: readonly string[];
  /** What a key's glyph is called, when it is a symbol (",", "?"). */
  spoken?: string;
  does: string;
  single: boolean;
};

export const shortcuts: readonly Shortcut[] = [
  { keys: ["R"], does: "Refresh every provider", single: true },
  { keys: [","], spoken: "comma", does: "Open Settings", single: true },
  {
    keys: ["?"],
    spoken: "question mark",
    does: "Open this list",
    single: true,
  },
  {
    keys: ["1", "to", "5"],
    does: "Open Claude, Codex, DeepSeek, Antigravity, Grok",
    single: true,
  },
  { keys: ["Esc"], does: "Close, else go back", single: false },
  { keys: ["Ctrl", "+"], spoken: "plus", does: "Zoom in", single: false },
  { keys: ["Ctrl", "−"], spoken: "minus", does: "Zoom out", single: false },
  { keys: ["Ctrl", "0"], does: "Reset zoom", single: false },
];

/** A row of Settings. */
export type RowId =
  | `provider-${(typeof providerOrder)[number]}`
  | "live-check"
  | "marks"
  | "notifications"
  | "notify-warn"
  | "notify-critical"
  | "notify-chat"
  | "theme"
  | "zoom"
  | "clock"
  | "autostart"
  | "tray"
  | "shortcuts"
  | `key-${string}`
  | "version"
  | "updates"
  | "auto-update"
  | "history"
  | "sources"
  | "tray-available";

/** One searchable row. */
export type CatalogRow = {
  id: RowId;
  page: PageKey;
  label: string;
  helper: string;
};

export const catalog: readonly CatalogRow[] = [
  ...providerOrder.map((provider): CatalogRow => ({
    id: `provider-${provider}`,
    page: "providers",
    label: providerName[provider],
    helper: providerHint[provider],
  })),
  {
    id: "live-check",
    page: "providers",
    label: "Check Claude live",
    helper:
      "Uses one small request per check, so a little of your plan. Flashboard asks before turning it on.",
  },
  {
    id: "marks",
    page: "limits",
    label: "Warning and critical marks",
    helper:
      "Meters turn red past the warning mark. Critical stays above warning.",
  },
  {
    id: "notifications",
    page: "limits",
    label: "Send notifications",
    helper: "Each alert comes once per window, never repeated.",
  },
  {
    id: "notify-warn",
    page: "limits",
    label: "When a provider passes the warning mark",
    helper: "",
  },
  {
    id: "notify-critical",
    page: "limits",
    label: "When a provider passes the critical mark",
    helper: "",
  },
  {
    id: "notify-chat",
    page: "limits",
    label: "Tell me when Chat is waiting for me",
    helper: "An approval or a question, only while the window is hidden.",
  },
  {
    id: "theme",
    page: "appearance",
    label: "Theme",
    helper: "System, light or dark.",
  },
  {
    id: "zoom",
    page: "appearance",
    label: "Zoom",
    helper: "Ctrl and + or − also works; Ctrl and 0 resets.",
  },
  {
    id: "clock",
    page: "appearance",
    label: "Clock",
    helper: "12-hour, 24-hour or Auto, how times are written.",
  },
  {
    id: "autostart",
    page: "startup",
    label: "Start at login",
    helper: "Opens quietly and waits in the tray.",
  },
  {
    id: "tray",
    page: "startup",
    label: "Keep running in the tray when the window closes",
    helper: "Closing the window hides it; quit from the tray menu.",
  },
  {
    id: "shortcuts",
    page: "keyboard",
    label: "Single-key shortcuts",
    helper: "R, comma, ? and the digits work on their own.",
  },
  ...shortcuts.map((key, at): CatalogRow => ({
    id: `key-${String(at)}`,
    page: "keyboard",
    label: key.does,
    helper: "",
  })),
  { id: "version", page: "diagnostics", label: "Version", helper: "" },
  {
    id: "updates",
    page: "diagnostics",
    label: "Updates",
    helper: "Check for a newer Flashboard release and install it.",
  },
  {
    id: "auto-update",
    page: "diagnostics",
    label: "Check for updates automatically",
    helper:
      "Checks once after startup for a newer Flashboard release. Off by default.",
  },
  {
    id: "history",
    page: "diagnostics",
    label: "History",
    helper: "Kept on this computer only.",
  },
  {
    id: "sources",
    page: "diagnostics",
    label: "Sources",
    helper: "Where each number comes from, and when it was last read.",
  },
  {
    id: "tray-available",
    page: "diagnostics",
    label: "Tray",
    helper: "Needed to keep running when the window closes.",
  },
];

/** The catalog row of an id (every id has one). */
export function catalogRow(id: RowId): CatalogRow | undefined {
  return catalog.find((row) => row.id === id);
}

/** The shortcut a `key-N` row stands for. */
export function shortcutOf(id: RowId): Shortcut | undefined {
  const match = /^key-(\d+)$/.exec(id);
  return match === null ? undefined : shortcuts[Number(match[1])];
}
