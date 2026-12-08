// Mock scripts, one per state of DESIGN 9.5 plus `mixed`, `warn` and `critical` (every one
// lists all six providers). All times are relative to `FIXTURE_NOW_MS`, Monday 14 Dec 2026
// 12:33 in Asia/Jakarta, the instant the format vectors use; screen tests freeze the page
// clock there so every figure and baseline is reproducible.

import { workspaceFixture } from "../workspace/fixtures";
import { defaultPanelSizes } from "../ui/splitter";
import type { Diagnostics } from "./bindings/Diagnostics";
import type { SourceDiag } from "./bindings/SourceDiag";
import type { HistoryPoint } from "./bindings/HistoryPoint";
import type { HistorySeries } from "./bindings/HistorySeries";
import type { MeterView } from "./bindings/MeterView";
import type { ProviderKey } from "./bindings/ProviderKey";
import type { ReadingView } from "./bindings/ReadingView";
import type { UsageView } from "./bindings/UsageView";
import type { WindowKind } from "./bindings/WindowKind";
import type { ChatHistoryEntry } from "./chat-bindings/ChatHistoryEntry";
import type { ChatSessionState } from "./chat-bindings/ChatSessionState";
import type { MockScript } from "./mock";

/** The name of a fixture script. */
export type FixtureName =
  | "pending"
  | "known"
  | "stale_quiet"
  | "stale_failing"
  | "elapsed"
  | "unavailable"
  | "not_configured"
  | "first_run"
  | "mixed"
  | "warn"
  | "critical"
  | "full"
  | "history_failed"
  | "refreshing"
  | "stale"
  | "error"
  | "states"
  | "offline"
  | "settings"
  | "settings_notray"
  | "settings_errors"
  | "settings_diag_error";

/** The instant every fixture is written for: Monday 14 Dec 2026 12:33 (Asia/Jakarta). */
export const FIXTURE_NOW_MS = Date.UTC(2026, 11, 14, 5, 33, 0);

/** A day of 5-hour usage: four windows that each climb and reset, and a three-hour gap. */
function sampleHistory(): HistorySeries {
  const nowS = Math.round(FIXTURE_NOW_MS / 1000);
  const from = nowS - 86_400;
  const window = 18_000;
  const points: HistoryPoint[] = [];
  const resets: number[] = [];
  for (let t = from; t <= nowS; t += 1_800) {
    const into = (t - from) % window;
    if (into === 0 && t > from) resets.push(t);
    // Nothing was seen between 14 and 11 hours ago: a gap, not a line.
    if (t > nowS - 14 * 3_600 && t < nowS - 11 * 3_600) continue;
    // Each window climbs a little differently, so the days do not look copied.
    const climb = 5_500 + (Math.floor((t - from) / window) % 3) * 900;
    const bp = Math.round(300 + (into / window) * climb);
    points.push({ t, v: bp, lo: bp, hi: bp });
  }
  return {
    provider: "claude",
    meter_id: "w:5h",
    from,
    to: nowS,
    unit: "basis_points",
    points,
    gap_s: 3_600,
    resets,
  };
}

/** Saved sessions over the last weeks and folders, for the sessions list. */
function sampleChatHistory(): ChatHistoryEntry[] {
  const now = Date.now();
  const hour = 3_600_000;
  // The sessions of the design frames (fb-design ChatFluid SESSIONS). Keep each in its day
  // group whatever the clock says: "today" stays after local midnight and "yesterday"
  // stays inside yesterday.
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const today = (now - midnight) / 4;
  const yesterday = now - midnight + 2 * hour;
  const rows: [string, string, number, ProviderKey, string?][] = [
    [
      "Strict review of PR 2598",
      "~/Playground/jitera-frontend-core",
      today,
      "codex",
    ],
    [
      "Dark-mode toggle in Settings",
      "~/src/jev-switch",
      2 * today,
      "claude",
      "/state/sessions/h-toggle.json",
    ],
    [
      "Why is Antigravity cold-starting?",
      "~/src/jev-switch",
      3 * today,
      "antigravity",
    ],
    ["Router weights for refactors", "~/src/jev-switch", yesterday, "codex"],
    [
      "Fix flaky watch test on macOS",
      "~/src/jev-switch",
      yesterday + hour,
      "claude",
    ],
    ["Explain the usage-io crate", "~/src/usage-io", 4 * 24 * hour, "deepseek"],
    ["Release notes for 1.15", "~/src/jev-switch", 5 * 24 * hour, "claude"],
    ["Port the gateway to axum 0.9", "~/src/gateway", 12 * 24 * hour, "codex"],
  ];
  return rows.map(([title, project, ago, provider, path], i) => ({
    path: path ?? `/state/sessions/h${String(i)}.json`,
    project,
    title,
    saved_ms: now - ago,
    turns: 2 + i,
    providers: [provider],
    pinned: false,
    tags: [],
    archived: false,
    current: false,
  }));
}

function sampleChatState(): ChatSessionState {
  return {
    workspace: "/workspace/project",
    mode: "auto",
    pin: { kind: "auto" },
    routing_enabled: true,
    orchestrate: true,
    settings_pending: false,
    jev_key_present: true,
    title: null,
    session_path: null,
    busy: false,
    active_route: null,
    streaming_text: "",
    streaming_thinking: "",
    streaming_tools: [],
    notes: [],
    pending_permission: null,
    messages: [],
    queued: [],
    providers: [
      { provider: "claude", ready: true, detail: "Max 5x", plan: "max_5x" },
      { provider: "codex", ready: true, detail: "Plus", plan: "plus" },
      {
        provider: "deepseek",
        ready: false,
        detail: "no API key",
        plan: null,
      },
      { provider: "antigravity", ready: true, detail: "Ready", plan: null },
      {
        provider: "grok",
        ready: false,
        detail: "not installed",
        plan: null,
      },
    ],
    models: [
      { provider: "claude", id: "claude-sonnet-5-5" },
      { provider: "claude", id: "claude-opus-5-5" },
      { provider: "claude", id: "claude-haiku-5-5" },
      { provider: "codex", id: "gpt-6.1-sol" },
      { provider: "codex", id: "gpt-6.1-terra" },
      { provider: "antigravity", id: "gemini-4-neon" },
      { provider: "deepseek", id: "deepseek-v4-pro" },
      { provider: "grok", id: "grok-4.7" },
    ],
    chat_id: 0,
    background: [],
  };
}

const empty: MockScript = {
  snapshot: {
    generated_at: 1700000000000,
    providers: (
      ["claude", "codex", "deepseek", "antigravity", "grok"] as const
    ).map((provider) => ({
      provider,
      enabled: true,
      usage: { state: "pending" },
      refresh: {
        in_flight: false,
        last_attempt_at: null,
        next_at: null,
        free_refresh: true,
        live_check: false,
        live_check_error: null,
      },
    })),
    headline: null,
  },
  settings: {
    version: 1,
    warn_bp: 8000,
    critical_bp: 9500,
    notifications: true,
    notify_warn: true,
    notify_critical: true,
    theme: "system",
    hour_cycle: "auto",
    zoom_pct: 100,
    close_to_tray: true,
    autostart: true,
    shortcuts: true,
    claude_live_check: false,
    first_run_seen: false,
    hidden_providers: [],
    notify_chat_waiting: true,
    close_hint_seen: false,
    auto_update: false,
    panels: defaultPanelSizes,
  },
  history: sampleHistory(),
  chat: sampleChatState(),
  chatHistory: sampleChatHistory(),
  workspace: workspaceFixture("full"),
  diagnostics: {
    app_version: "0.1.0",
    sources: [
      {
        source: "claude_gateway_log",
        provider: "claude",
        last_ok_at: FIXTURE_NOW_MS - 60_000,
        last_error: null,
        failures: 0,
      },
      {
        source: "codex_app_server",
        provider: "codex",
        last_ok_at: FIXTURE_NOW_MS - 2 * 60_000,
        last_error: "offline",
        failures: 2,
      },
      {
        source: "deepseek_balance",
        provider: "deepseek",
        last_ok_at: null,
        last_error: null,
        failures: 0,
      },
    ],
    history_bytes: 1_240_000,
    history_samples: 8412,
    tray_available: true,
  },
  fail: {},
};

const MINUTE = 60_000;

function windowMeter(
  id: string,
  window: WindowKind,
  usedBp: number,
  resetsInMinutes: number,
  severity: "ok" | "warn" | "critical",
  phase: "current" | "elapsed" = "current",
): MeterView {
  return {
    kind: "window",
    id,
    window,
    used_bp: usedBp,
    resets_at: Math.round((FIXTURE_NOW_MS + resetsInMinutes * MINUTE) / 1000),
    status: severity === "ok" ? "allowed" : "warning",
    severity,
    phase,
  };
}

function reading(
  plan: string | null,
  meters: MeterView[],
  observedAgoMinutes = 1,
): ReadingView {
  return {
    observed_at: FIXTURE_NOW_MS - observedAgoMinutes * MINUTE,
    plan,
    meters,
  };
}

const fiveHour = (
  bp: number,
  severity: "ok" | "warn" | "critical",
  phase?: "current" | "elapsed",
  inMinutes = 134,
) => windowMeter("w:5h", { kind: "five_hour" }, bp, inMinutes, severity, phase);
const sevenDay = (bp: number, severity: "ok" | "warn" | "critical") =>
  windowMeter("w:7d", { kind: "seven_day" }, bp, 3_780, severity);

const claudeKnown: UsageView = {
  state: "known",
  reading: reading("max_5x", [fiveHour(5000, "ok"), sevenDay(3700, "ok")]),
};
const codexKnown: UsageView = {
  state: "known",
  reading: reading("plus", [
    windowMeter("w:5h", { kind: "five_hour" }, 2300, 190, "ok"),
    sevenDay(6150, "ok"),
  ]),
};
const claudeFull: UsageView = {
  state: "known",
  reading: reading("max_5x", [
    fiveHour(6200, "ok"),
    windowMeter("w:7d", { kind: "seven_day" }, 8400, 4_680, "warn"),
  ]),
};
const deepseekKnown: UsageView = {
  state: "known",
  reading: reading(null, [
    {
      kind: "balance",
      id: "b:cny",
      currency: "cny",
      total_micros: 110_000_000,
      granted_micros: 10_000_000,
      topped_up_micros: 100_000_000,
      usable: true,
      severity: "ok",
    },
  ]),
};
const unsupported: UsageView = { state: "unsupported" };
/** The dollar balance the Usage designs draw, read `observedAgoMinutes` ago. */
function deepseekDollars(observedAgoMinutes = 1): UsageView {
  return {
    state: "known",
    reading: reading(
      null,
      [
        {
          kind: "balance",
          id: "b:usd",
          currency: "usd",
          total_micros: 18_400_000,
          granted_micros: null,
          topped_up_micros: null,
          usable: true,
          severity: "ok",
        },
      ],
      observedAgoMinutes,
    ),
  };
}
/** Claude's 5-hour window ran out ten minutes ago; its 7-day is at 37 %. */
const claudeElapsed: UsageView = {
  state: "known",
  reading: reading("max_5x", [
    fiveHour(0, "ok", "elapsed", -10),
    sevenDay(3700, "ok"),
  ]),
};
const codexFull: UsageView = {
  state: "known",
  reading: reading("plus", [
    windowMeter("w:5h", { kind: "five_hour" }, 3100, 220, "ok"),
    windowMeter("w:7d", { kind: "seven_day" }, 4700, 5_880, "ok"),
  ]),
};
const signedOut: UsageView = { state: "unavailable", reason: "not_logged_in" };

type PerProvider = Record<ProviderKey, UsageView>;
function perProvider(
  claude: UsageView,
  codex: UsageView,
  deepseek: UsageView,
  antigravity: UsageView = unsupported,
): PerProvider {
  return {
    claude,
    codex,
    deepseek,
    antigravity,
    grok: unsupported,
  };
}
function everyProvider(view: UsageView): PerProvider {
  return {
    claude: view,
    codex: view,
    deepseek: view,
    antigravity: view,
    grok: view,
  };
}

const states: Record<FixtureName, PerProvider> = {
  pending: everyProvider({ state: "pending" }),
  known: perProvider(claudeKnown, codexKnown, deepseekKnown),
  stale_quiet: perProvider(
    {
      state: "stale",
      reading: reading(
        "max_5x",
        [fiveHour(5000, "ok"), sevenDay(3700, "ok")],
        125,
      ),
      since: FIXTURE_NOW_MS - 125 * MINUTE,
      cause: { kind: "quiet" },
    },
    codexKnown,
    deepseekKnown,
  ),
  stale_failing: perProvider(
    claudeKnown,
    {
      state: "stale",
      reading: reading("plus", [fiveHour(2300, "ok"), sevenDay(6150, "ok")], 2),
      since: FIXTURE_NOW_MS - 2 * MINUTE,
      cause: { kind: "failing", reason: "offline" },
    },
    deepseekKnown,
  ),
  elapsed: perProvider(
    {
      state: "known",
      reading: reading("max_5x", [
        fiveHour(0, "ok", "elapsed", -10),
        sevenDay(3700, "ok"),
      ]),
    },
    codexKnown,
    deepseekKnown,
  ),
  unavailable: perProvider(
    { state: "unavailable", reason: "offline" },
    { state: "unavailable", reason: "not_logged_in" },
    { state: "unavailable", reason: "unauthorized" },
  ),
  not_configured: perProvider(
    { state: "not_configured", setup: "use_gateway" },
    codexKnown,
    { state: "not_configured", setup: "add_deepseek_key" },
  ),
  // usage-firstrun-*.png: nothing set up yet, Antigravity still being checked.
  first_run: perProvider(
    { state: "not_configured", setup: "use_gateway" },
    { state: "unavailable", reason: "not_logged_in" },
    { state: "not_configured", setup: "add_deepseek_key" },
    { state: "pending" },
  ),
  mixed: perProvider(
    {
      state: "known",
      reading: reading("max_5x", [
        fiveHour(8600, "warn"),
        sevenDay(3700, "ok"),
      ]),
    },
    codexFailing(),
    { state: "not_configured", setup: "add_deepseek_key" },
  ),
  warn: perProvider(
    {
      state: "known",
      reading: reading("max_5x", [
        fiveHour(8600, "warn"),
        sevenDay(3700, "ok"),
      ]),
    },
    codexKnown,
    deepseekKnown,
  ),
  critical: perProvider(
    {
      state: "known",
      reading: reading("max_5x", [
        fiveHour(9700, "critical"),
        sevenDay(8100, "warn"),
      ]),
    },
    codexKnown,
    deepseekKnown,
  ),
  // Every place filled, as the Usage designs draw it: Claude past the mark on its 7-day,
  // a dollar balance, Antigravity signed out and Grok without a source.
  full: perProvider(claudeFull, codexFull, deepseekDollars(), signedOut),
  history_failed: perProvider(claudeFull, codexKnown, deepseekKnown),
  // The state frames of the Usage designs (usage-refreshing-wide, usage-stale-wide,
  // usage-error-wide, usage-states-compact).
  refreshing: perProvider(
    claudeElapsed,
    { state: "pending" },
    deepseekDollars(),
    { state: "pending" },
  ),
  stale: perProvider(
    claudeStaleQuiet(),
    {
      state: "stale",
      reading: reading("plus", [fiveHour(2300, "ok"), sevenDay(6100, "ok")], 2),
      since: FIXTURE_NOW_MS - 2 * MINUTE,
      cause: { kind: "failing", reason: "offline" },
    },
    deepseekDollars(14),
    signedOut,
  ),
  error: perProvider(
    { state: "unavailable", reason: "offline" },
    codexFull,
    { state: "unavailable", reason: "unauthorized" },
    signedOut,
  ),
  states: perProvider(
    claudeElapsed,
    {
      state: "stale",
      reading: reading("plus", [fiveHour(2300, "ok"), sevenDay(6100, "ok")], 2),
      since: FIXTURE_NOW_MS - 2 * MINUTE,
      cause: { kind: "failing", reason: "offline" },
    },
    { state: "unavailable", reason: "unauthorized" },
    { state: "pending" },
  ),
  // The Settings v3 frames (fb-design/v3/settings-*.png): the Usage designs' providers,
  // DeepSeek read three minutes ago.
  settings: perProvider(claudeFull, codexFull, deepseekDollars(3), signedOut),
  settings_notray: perProvider(
    claudeFull,
    codexFull,
    deepseekDollars(3),
    signedOut,
  ),
  // settings-providers-error-*.png: Codex is not installed, DeepSeek's key was refused.
  settings_errors: perProvider(
    claudeFull,
    { state: "unavailable", reason: "not_installed" },
    { state: "unavailable", reason: "unauthorized" },
    signedOut,
  ),
  settings_diag_error: perProvider(
    claudeFull,
    codexFull,
    deepseekDollars(3),
    signedOut,
  ),
  // system-state-offline-*.png: the computer is offline, every source fails the same way.
  offline: perProvider(
    {
      state: "stale",
      reading: reading(
        "max_5x",
        [fiveHour(6200, "ok"), sevenDay(3100, "ok")],
        2,
      ),
      since: FIXTURE_NOW_MS - 2 * MINUTE,
      cause: { kind: "failing", reason: "offline" },
    },
    codexFailing(),
    { state: "unavailable", reason: "offline" },
    { state: "unavailable", reason: "offline" },
  ),
};

function claudeStaleQuiet(): UsageView {
  return {
    state: "stale",
    reading: reading(
      "max_5x",
      [fiveHour(5000, "ok"), sevenDay(3700, "ok")],
      125,
    ),
    since: FIXTURE_NOW_MS - 125 * MINUTE,
    cause: { kind: "quiet" },
  };
}

function codexFailing(): UsageView {
  return {
    state: "stale",
    reading: reading("plus", [fiveHour(2300, "ok"), sevenDay(6150, "ok")], 2),
    since: FIXTURE_NOW_MS - 2 * MINUTE,
    cause: { kind: "failing", reason: "offline" },
  };
}

/** Fixtures caught while a refresh is running ("Refreshing…" in the header). */
const refreshingFixtures: readonly FixtureName[] = ["refreshing", "states"];

/** The Settings v3 frames' install: version, history and when each source was read. */
function settingsDiagnostics(tray: boolean): Diagnostics {
  return {
    app_version: "0.9.2",
    sources: [
      source("claude_gateway_log", "claude", 1),
      source("codex_app_server", "codex", 1),
      source("deepseek_balance", "deepseek", 3),
      {
        ...source("antigravity_cli", "antigravity", 2 * 24 * 60),
        last_error: "not_logged_in",
        failures: 1,
      },
      { ...source("grok_none", "grok", 0), last_ok_at: null },
    ],
    history_bytes: 2_400_000,
    history_samples: 18_240,
    tray_available: tray,
  };
}

function source(
  id: SourceDiag["source"],
  provider: ProviderKey,
  agoMinutes: number,
): SourceDiag {
  return {
    source: id,
    provider,
    last_ok_at: FIXTURE_NOW_MS - agoMinutes * MINUTE,
    last_error: null,
    failures: 0,
  };
}

const settingsFixtures: readonly FixtureName[] = [
  "settings",
  "settings_notray",
  "settings_errors",
  "settings_diag_error",
];

function failures(name: FixtureName): MockScript["fail"] {
  if (name === "history_failed") return { getHistory: { code: "io" } };
  if (name === "settings_diag_error") return { getDiagnostics: { code: "io" } };
  return {};
}

function fixture(name: FixtureName): MockScript {
  const forSettings = settingsFixtures.includes(name);
  return {
    ...empty,
    workspace: workspaceFixture("full"),
    settings: { ...empty.settings, first_run_seen: name !== "first_run" },
    fail: failures(name),
    ...(forSettings
      ? {
          diagnostics: settingsDiagnostics(name !== "settings_notray"),
          chat: { ...sampleChatState(), workspace: "~/src/jev-switch" },
        }
      : {}),
    snapshot: {
      ...empty.snapshot,
      generated_at: FIXTURE_NOW_MS,
      providers: empty.snapshot.providers.map((provider) => ({
        ...provider,
        usage: states[name][provider.provider],
        refresh: {
          ...provider.refresh,
          in_flight: refreshingFixtures.includes(name),
        },
      })),
    },
  };
}

const names: readonly FixtureName[] = [
  "pending",
  "known",
  "stale_quiet",
  "stale_failing",
  "elapsed",
  "unavailable",
  "not_configured",
  "first_run",
  "mixed",
  "warn",
  "critical",
  "full",
  "history_failed",
  "refreshing",
  "stale",
  "error",
  "states",
  "offline",
  "settings",
  "settings_notray",
  "settings_errors",
  "settings_diag_error",
];

/** Every fixture name, in a fixed order. */
export const fixtureNames: readonly FixtureName[] = names;

export const fixtures: Record<FixtureName, MockScript> = {
  pending: fixture("pending"),
  known: fixture("known"),
  stale_quiet: fixture("stale_quiet"),
  stale_failing: fixture("stale_failing"),
  elapsed: fixture("elapsed"),
  unavailable: fixture("unavailable"),
  not_configured: fixture("not_configured"),
  first_run: fixture("first_run"),
  mixed: fixture("mixed"),
  warn: fixture("warn"),
  critical: fixture("critical"),
  full: fixture("full"),
  history_failed: fixture("history_failed"),
  refreshing: fixture("refreshing"),
  stale: fixture("stale"),
  error: fixture("error"),
  states: fixture("states"),
  offline: fixture("offline"),
  settings: fixture("settings"),
  settings_notray: fixture("settings_notray"),
  settings_errors: fixture("settings_errors"),
  settings_diag_error: fixture("settings_diag_error"),
};
