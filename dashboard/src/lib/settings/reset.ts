// "Reset to defaults…" (Settings v3, Danger zone): what each page's reset changes, the
// sentence that says so, and the old → new rows its confirmation lists.

import { providerName } from "../copy";
import type { Patch, Values } from "./edits.svelte";
import type { PageKey } from "./pages";

/** A page with a reset zone. */
export type ResetArea = "providers" | "limits" | "appearance" | "startup";

export type ResetInfo = {
  /** "Reset limits & alerts". */
  title: string;
  /** What changes, in one sentence. */
  what: string;
  /** What is not touched. */
  untouched: string;
  defaults: Patch;
};

export const resets: Record<ResetArea, ResetInfo> = {
  providers: {
    title: "Reset providers",
    what: "Shows every provider again and turns the live check off.",
    untouched: "Limits, appearance and workspace settings aren't touched.",
    defaults: { hidden_providers: [], claude_live_check: false },
  },
  limits: {
    title: "Reset limits & alerts",
    what: "Warning back to 80%, critical to 95%, and every notification on.",
    untouched: "Providers, appearance and workspace settings aren't touched.",
    defaults: {
      warn_bp: 8000,
      critical_bp: 9500,
      notifications: true,
      notify_warn: true,
      notify_critical: true,
      notify_chat_waiting: true,
    },
  },
  appearance: {
    title: "Reset appearance",
    what: "Theme back to System, zoom to 100% and the clock to Auto.",
    untouched: "Providers, limits and workspace settings aren't touched.",
    defaults: { theme: "system", zoom_pct: 100, hour_cycle: "auto" },
  },
  startup: {
    title: "Reset startup & tray",
    what: "Start at login and keep running in the tray, both on.",
    untouched: "Providers, limits and appearance aren't touched.",
    defaults: { autostart: true, close_to_tray: true },
  },
};

/** The page's reset area, or `null` when it has none. */
export function resetAreaOf(page: PageKey): ResetArea | null {
  return page === "providers" ||
    page === "limits" ||
    page === "appearance" ||
    page === "startup"
    ? page
    : null;
}

const labels: Record<keyof Patch, string> = {
  warn_bp: "Warning mark",
  critical_bp: "Critical mark",
  notifications: "Notifications",
  notify_warn: "Warning alert",
  notify_critical: "Critical alert",
  notify_chat_waiting: "Chat waiting alert",
  theme: "Theme",
  hour_cycle: "Clock",
  zoom_pct: "Zoom",
  close_to_tray: "Keep running in the tray",
  autostart: "Start at login",
  shortcuts: "Single-key shortcuts",
  claude_live_check: "Claude live check",
  first_run_seen: "First-run note",
  hidden_providers: "Hidden providers",
  close_hint_seen: "Close hint",
  auto_update: "Automatic updates",
  panels: "Panel sizes",
};

function words(key: keyof Patch, value: Patch[keyof Patch]): string {
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (Array.isArray(value))
    return value.length === 0
      ? "None"
      : value.map((p) => providerName[p]).join(", ");
  if (typeof value === "number") {
    if (key === "warn_bp" || key === "critical_bp")
      return `${String(Math.round(value / 100))}%`;
    if (key === "zoom_pct") return `${String(value)}%`;
    return String(value);
  }
  switch (value) {
    case "system":
      return "System";
    case "light":
      return "Light";
    case "dark":
      return "Dark";
    case "auto":
      return "Auto";
    case "h12":
      return "12-hour";
    case "h24":
      return "24-hour";
    default:
      return "";
  }
}

/** One line of the confirmation: "Warning mark 85% → 80%". */
export type ResetRow = { label: string; from: string; to: string };

const keys: readonly (keyof Patch)[] = [
  "hidden_providers",
  "claude_live_check",
  "warn_bp",
  "critical_bp",
  "notifications",
  "notify_warn",
  "notify_critical",
  "notify_chat_waiting",
  "theme",
  "zoom_pct",
  "hour_cycle",
  "autostart",
  "close_to_tray",
];

/** The rows that would change, in a fixed order. */
export function resetRows(area: ResetArea, current: Values): ResetRow[] {
  const defaults = resets[area].defaults;
  const rows: ResetRow[] = [];
  for (const key of keys) {
    const to = defaults[key];
    if (to === undefined) continue;
    const from = words(key, current[key]);
    const next = words(key, to);
    if (from !== next) rows.push({ label: labels[key], from, to: next });
  }
  return rows;
}
