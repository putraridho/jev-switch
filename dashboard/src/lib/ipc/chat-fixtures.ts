// Chat states for the browser mock: `#view=chat&fixture=mixed&chat=<state>`. Each one lays a
// chat (and, where the state needs it, a usage reading, saved sessions, a draft, chips in the
// tray or queued messages) over the usage fixture. The screen tests and the design captures
// use them; inside Tauri they are never read.

import type { ProviderKey } from "./bindings/ProviderKey";
import type { Snapshot } from "./bindings/Snapshot";
import type { ChatAttachment } from "./chat-bindings/ChatAttachment";
import type { ChatHistoryEntry } from "./chat-bindings/ChatHistoryEntry";
import type { ChatMessage } from "./chat-bindings/ChatMessage";
import type { ChatSessionState } from "./chat-bindings/ChatSessionState";
import type { ChatToolCall } from "./chat-bindings/ChatToolCall";
import type { MockScript } from "./mock";

/** What a chat state seeds beside the engine's answers: UI-side stores. */
export type ChatSeed = {
  draft?: string;
  tray?: (
    | { kind: "ready"; attachment: ChatAttachment }
    | { kind: "reading"; name: string; bytes: number | null }
    | { kind: "refused"; name: string; bytes: number | null; reason: string }
  )[];
};

/** The name of a chat state. */
export type ChatScenario =
  | "empty"
  | "loading"
  | "conversation"
  | "streaming"
  | "longturn"
  | "agentturn"
  | "bigturn"
  | "approval"
  | "approval_edit"
  | "approval_long"
  | "attach"
  | "attach_errors"
  | "failed"
  | "stopped"
  | "noroute"
  | "queued"
  | "limit"
  | "team"
  | "manysessions"
  | "longsessions"
  | "rtl"
  | "rich"
  | "senderror";

/** Every chat state, in a fixed order. */
export const chatScenarios: readonly ChatScenario[] = [
  "empty",
  "loading",
  "conversation",
  "streaming",
  "longturn",
  "agentturn",
  "bigturn",
  "approval",
  "approval_edit",
  "approval_long",
  "attach",
  "attach_errors",
  "failed",
  "stopped",
  "noroute",
  "queued",
  "limit",
  "team",
  "manysessions",
  "longsessions",
  "rtl",
  "rich",
  "senderror",
];

/** 0, 1, …, n − 1. */
function range(n: number): number[] {
  return [...Array(n).keys()];
}
const codexOnly: ProviderKey[] = ["codex"];
const claudeOnly: ProviderKey[] = ["claude"];

const tool = (
  summary: string,
  ok: boolean | null = true,
  output: string | null = null,
): ChatToolCall => ({ summary, ok, output_preview: output, edit: null });

function user(
  id: number,
  content: string,
  attachments: ChatAttachment[] = [],
): ChatMessage {
  return {
    id,
    role: "user",
    content,
    provider: null,
    model: null,
    route_reason: null,
    tool_calls: [],
    thinking: null,
    changed_files: [],
    status: "answered",
    usage: null,
    attachments,
  };
}

function reply(
  id: number,
  provider: ProviderKey,
  model: string,
  content: string,
  extra: Partial<ChatMessage> = {},
): ChatMessage {
  return {
    id,
    role: "assistant",
    content,
    provider,
    model,
    route_reason: "task: feature (0.88) -> claude claude-sonnet-5-5",
    tool_calls: [],
    thinking: null,
    changed_files: [],
    status: "answered",
    usage: { input_tokens: 4212, output_tokens: 612, cache_read_tokens: 0 },
    attachments: [],
    ...extra,
  };
}

const TOGGLE_PROMPT =
  "Add a dark-mode toggle to the Settings page and explain what you changed.";
const TOGGLE_TITLE = "Dark-mode toggle in Settings";

const settingsEdit: ChatToolCall = {
  summary: "Edit src/screens/Settings.svelte",
  ok: true,
  output_preview: null,
  edit: {
    path: "src/screens/Settings.svelte",
    removed: [
      '<SelectField label="Theme" disabled />',
      '<SwitchRow label="Start at login" />',
    ],
    added: [
      "<ThemeSelect",
      '  options={["system", "light", "dark"]}',
      "  value={settings.theme}",
      "  onchange={(theme) => settings.update({ theme })}",
      "/>",
      ...range(9).map((i) => `<!-- line ${String(i + 6)} -->`),
    ],
  },
};

const storeEdit: ChatToolCall = {
  summary: "Edit src/lib/stores/settings.svelte.ts",
  ok: true,
  output_preview: null,
  edit: {
    path: "src/lib/stores/settings.svelte.ts",
    removed: [],
    added: range(6).map((i) => `// theme ${String(i)}`),
  },
};

const THREE_THOUGHTS =
  "The settings page already has a select for the theme, but it is disabled.\n\n" +
  "The store keeps `theme`; I only need to write it on change.\n\n" +
  "Run the settings tests before explaining the change.";

const toggleReply = (
  id: number,
  extra: Partial<ChatMessage> = {},
): ChatMessage =>
  reply(
    id,
    "claude",
    "claude-sonnet-5-5",
    "Settings now has a Theme control with System, Light and Dark. It writes to the existing settings store, so the choice survives restarts, and System follows your OS. I ran the settings tests: all 12 pass.",
    {
      tool_calls: [
        tool("Read src/screens/Settings.svelte"),
        tool("Read src/lib/stores/settings.svelte.ts"),
        tool("Grep theme"),
        settingsEdit,
        storeEdit,
        tool("Bash pnpm test --filter settings", true, "12 passed"),
      ],
      thinking: THREE_THOUGHTS,
      changed_files: [
        "src/screens/Settings.svelte",
        "src/lib/stores/settings.svelte.ts",
      ],
      ...extra,
    },
  );

const PR_PROMPT =
  "Please strictly review this PR, esp. the UI/UX consistency github.com/Jitera-Product/jitera-frontend-core/pull/2598";

const PR_REVIEW = `PR 2598 adds the team model control to the owner settings. Two UX bugs and three consistency issues; nothing blocks the data side.

**Bugs**

1. \`DisableAIModelModal\` stays open after confirm. \`onConfirmationRequired\` resolves but the modal is never hidden, so the next \`NiceModal.show\` reuses the stale count. [owner-team-model-section.tsx](owner-team-model-section.tsx)
2. \`handleDropdownOpenChange\` returns early while \`busyRef\` is set, so the dropdown cannot reopen during \`refreshLatestModels\`. [use-model-selector.ts](use-model-selector.ts)

**Consistency**

3. The section spinner is 16 px; the other owner settings use the 20 px \`Spinner\`.
4. \`ChatAgentModelSelector\` silently swaps an unavailable model for the first one; elsewhere a warning is shown. [chat-agent-model-selector.tsx](chat-agent-model-selector.tsx)
5. The confirm button says “OK”; the other team modals say “Disable”.

Want me to post these as review comments on the PR?`;

const EIGHT_THOUGHTS = range(8)
  .map(
    (i) =>
      `Thought ${String(i + 1)}: checking the owner settings for consistency.`,
  )
  .join("\n\n");

const prReads: ChatToolCall[] = [
  ...[
    "owner-team-model-section.tsx",
    "use-model-selector.ts",
    "chat-agent-model-selector.tsx",
    "disable-ai-model-modal.tsx",
    "spinner.tsx",
    "owner-settings.tsx",
    "team-modals.tsx",
    "model-list.ts",
    "README.md",
  ].map((f) => tool(`Read src/owner/${f}`)),
  tool("Grep NiceModal.show"),
  tool("Bash git diff main...HEAD --stat"),
];

const longReply = (): ChatMessage =>
  reply(2, "codex", "gpt-6.1-sol", PR_REVIEW, {
    route_reason: "task: review (0.91) -> codex gpt-6.1-sol",
    tool_calls: [
      ...prReads,
      tool(
        "Bash pnpm tsc --noEmit -p tsconfig.json",
        false,
        "Exit code 2\nsrc/owner/use-model-selector.ts(41,7): error TS2322",
      ),
      tool("Bash pnpm test owner-team", true, "Tests: 18 passed"),
    ],
    thinking: EIGHT_THOUGHTS,
    changed_files: [],
  });

// A long Antigravity turn as the real app showed it (the "deepseek harness" recording):
// dozens of edits the provider names no file for, task-list bookkeeping between them,
// background commands still running, the same check run again, and one "auto-allowed" note
// per command. The turn before it finished, with paths, diffs and exit codes.
const HARNESS_PROMPT = "I installed deepseek harness";
const CLIPPY =
  "cargo clippy -p jev-usage-core -p jev-usage-io -p jev-chat-core -p jev-chat-io -p jev-dashboard --all-targets -- -D warnings";
const TSC =
  "./dashboard/node_modules/.bin/tsc --noEmit -p dashboard/tsconfig.json";
const CARGO_TEST =
  "cargo test -p jev-usage-core -p jev-usage-io -p jev-dashboard --quiet";
const VITEST =
  "./dashboard/node_modules/.bin/vitest run --root dashboard --reporter=dot";
const SVELTE_CHECK =
  "./dashboard/node_modules/.bin/svelte-check --tsconfig dashboard/tsconfig.json --fail-on-warnings";
const HARNESS_ROOT = "/home/putraridho/Playground/jev-router";
/** An edit Antigravity reported with its file and diff. */
const namedEdit = (
  file: string,
  added: number,
  removed: number,
): ChatToolCall => ({
  summary: `replace_file_content ${HARNESS_ROOT}/${file}`,
  ok: true,
  output_preview: null,
  edit: {
    path: `${HARNESS_ROOT}/${file}`,
    removed: range(removed).map((i) => `    old line ${String(i + 1)}`),
    added: range(added).map((i) => `    new line ${String(i + 1)}`),
  },
});
/** An edit announced by title alone: no file, no diff, no result. */
const bareEdit = (): ChatToolCall => tool("Edit", null);

const harnessDone = (): ChatMessage =>
  reply(
    4,
    "antigravity",
    "gemini-4-hydrogen-high",
    "DeepSeek's harness is found through `dsh` on your PATH now; Flashboard reads its balance the same way.",
    {
      route_reason:
        "task: feature (0.93) -> antigravity gemini-4-hydrogen-high",
      tool_calls: [
        tool(
          "Bash which deepseek || true; env | grep -i deepseek || true",
          true,
          "exit 0",
        ),
        tool("update_steps"),
        tool(
          `view_file ${HARNESS_ROOT}/crates/backend/src/infrastructure/deepseek/mod.rs`,
        ),
        tool(
          `view_file ${HARNESS_ROOT}/crates/backend/src/infrastructure/deepseek/harness.rs`,
        ),
        tool(
          'Bash rg -n "deepseek_env|ProviderId::DeepSeek" crates/providers/src/',
          true,
        ),
        namedEdit(
          "crates/backend/src/infrastructure/deepseek/harness.rs",
          24,
          6,
        ),
        namedEdit("crates/backend/src/infrastructure/deepseek/mod.rs", 3, 1),
        namedEdit("crates/providers/src/domain/availability.rs", 12, 4),
        namedEdit("crates/providers/src/infrastructure/probe.rs", 9, 2),
        namedEdit(
          "crates/backend/src/infrastructure/deepseek/harness.rs",
          5,
          3,
        ),
        tool("manage_task"),
        tool(`Bash ${CLIPPY}`, true, "Finished dev profile"),
        tool(
          `Bash ${CARGO_TEST}`,
          false,
          "Exit code 101\ntest deepseek::harness::finds_dsh ... FAILED",
        ),
        namedEdit(
          "crates/backend/src/infrastructure/deepseek/harness.rs",
          2,
          1,
        ),
        tool(`Bash ${CARGO_TEST}`, true, "test result: ok. 214 passed"),
      ],
      changed_files: [],
    },
  );

const harnessLive = (): ChatToolCall[] => [
  tool("update_steps", null),
  ...range(5).map((i) =>
    tool(
      `view_file ${HARNESS_ROOT}/dashboard/src/lib/chat/file-${String(i)}.ts`,
      null,
    ),
  ),
  tool('Bash rg -n "close_hint_seen" dashboard/src/', null),
  ...range(7).map(bareEdit),
  ...range(5).map((i) =>
    tool(
      `view_file ${HARNESS_ROOT}/dashboard/src/screens/part-${String(i)}.svelte`,
      null,
    ),
  ),
  ...range(5).map(bareEdit),
  tool("update_steps", null),
  ...range(4).map(bareEdit),
  tool(`view_file ${HARNESS_ROOT}/dashboard/src/lib/chat/steps.ts`, null),
  bareEdit(),
  tool("update_steps", null),
  tool(`Bash ${CLIPPY}`, null),
  tool(`Bash ${TSC}`, null),
  tool(`view_file ${HARNESS_ROOT}/dashboard/src/screens/Chat.svelte`, null),
  bareEdit(),
  tool(`Bash ${CLIPPY}`, null),
  tool(`Bash ${CARGO_TEST}`, null),
  tool(`Bash ${VITEST}`, null),
  tool("manage_task", null),
  tool("manage_task", null),
  tool(`Bash ${SVELTE_CHECK}`, null),
  tool("manage_task", null),
  tool("manage_task", null),
  tool("manage_task", null),
  tool(`view_file ${HARNESS_ROOT}/dashboard/src/lib/chat/quota.ts`, null),
  tool(`view_file ${HARNESS_ROOT}/dashboard/src/lib/chat/route.ts`, null),
  bareEdit(),
];

const harnessNotes = [
  '✓ auto-allowed rg -n "close_hint_seen" dashboard/src/',
  `✓ auto-allowed ${CLIPPY}`,
  `✓ auto-allowed ${TSC}`,
  `✓ auto-allowed ${CLIPPY}`,
  `✓ auto-allowed ${CARGO_TEST}`,
  `✓ auto-allowed ${VITEST}`,
  `✓ auto-allowed ${SVELTE_CHECK}`,
];

/** A big live turn of every kind of step in seven phases, each closed by a task-list
 * update, for the rail's star map (81 calls, the design's reference turn: 32 runs, 20 rail
 * marks). */
const BIG_TURN_PHASES = [
  "search search search search read search other search read web search read search task",
  "search search read read search read search search read search search task",
  "read read search search handoff task",
  "new edit edit edit edit read edit other read edit edit task",
  "search search search edit edit edit read search edit edit read search search task",
  "command failed command read other read edit edit command task",
  "search search read read edit search edit web other read command search running",
];
const BIG_TURN_READS = [
  "store.ts",
  "index.ts",
  "types.ts",
  "../../../routes/settings/+page.svelte",
  "../../components/settings/Providers.svelte",
  "../../components/settings/Routing.svelte",
  "../persist.ts",
  "../../api/settings.ts",
  "defaults.ts",
  "../../components/settings/Appearance.svelte",
  "migrate.ts",
  "../../../../tests/settings.store.test.ts",
  "store.ts",
  "../../chat/session.ts",
  "routing.ts",
  "providers.ts",
  "appearance.ts",
  "migrate.ts",
  "../../../../CHANGELOG.md",
];
const BIG_TURN_SEARCHES = [
  "settingsStore",
  "useSettings(",
  "stores/settings",
  "routing.weights",
  "persistKey",
  "providers.order",
  "subscribe(settings",
  "$settings.",
  "settings.update(",
  "theme",
  "migrateSettings",
  "SETTINGS_VERSION",
  "export const settings",
  "derived(settings",
  "apiKeys",
  "settings.set(",
  "routingDefaults",
  "appearance.density",
  "loadSettings",
  "saveSettings",
  "settingsSchema",
  "notify",
  "resetSettings",
  "onSettingsChange",
  "useSettings(",
  "providers",
  "useSettings(",
];
const BIG_TURN_EDITS: readonly [string, number, number][] = [
  ["routing.ts", 48, 0],
  ["providers.ts", 61, 0],
  ["appearance.ts", 33, 0],
  ["index.ts", 24, 96],
  ["store.ts", 12, 40],
  ["types.ts", 9, 3],
  ["../persist.ts", 6, 2],
  ["../../../routes/settings/+page.svelte", 4, 4],
  ["../../components/settings/Providers.svelte", 3, 3],
  ["../../components/settings/Routing.svelte", 3, 3],
  ["../../components/settings/Appearance.svelte", 2, 2],
  ["../../chat/session.ts", 2, 2],
  ["../../api/settings.ts", 5, 1],
  ["migrate.ts", 14, 2],
  ["index.ts", 3, 1],
  ["../../../../CHANGELOG.md", 4, 0],
];
const BIG_TURN_OTHERS = [
  "LS src/lib/stores/settings/",
  "mcp__ide__getDiagnostics src/lib/stores/settings",
  "mcp__ide__getDiagnostics src/lib/stores/settings",
  "AskUserQuestion Keep the old import path as a shim?",
];
const bigTurn = (): ChatToolCall[] => {
  const dir = "src/lib/stores/settings/";
  const path = (p: string): string =>
    p.startsWith("../")
      ? new URL(p, `file:///${dir}`).pathname.slice(1)
      : `${dir}${p}`;
  const next = { read: 0, search: 0, edit: 0, other: 0, web: 0, command: 0 };
  const edit = (
    file: string,
    added: number,
    removed: number,
  ): ChatToolCall => ({
    summary: `Edit ${file}`,
    ok: true,
    output_preview: null,
    edit: {
      path: file,
      removed: range(removed).map((k) => `old ${String(k)}`),
      added: range(added).map((k) => `new ${String(k)}`),
    },
  });
  const commands = [
    "pnpm check",
    "pnpm test settings",
    "pnpm test settings",
    "pnpm vitest run src/lib/stores/settings",
  ];
  return BIG_TURN_PHASES.flatMap((phase) =>
    phase.split(" ").map((kind): ChatToolCall => {
      switch (kind) {
        case "task":
          return tool("TodoWrite");
        case "search":
          return tool(`Grep ${BIG_TURN_SEARCHES[next.search++] ?? "settings"}`);
        case "read":
          return tool(
            `Read ${path(BIG_TURN_READS[next.read++] ?? "store.ts")}`,
          );
        case "other":
          return tool(BIG_TURN_OTHERS[next.other++] ?? "LS src/");
        case "web":
          return tool(
            next.web++ === 0
              ? "WebFetch https://svelte.dev/docs/svelte/stores"
              : "WebFetch https://svelte.dev/docs/svelte/context",
          );
        case "new": {
          const file = path("notify.ts");
          return {
            summary: `Write ${file}`,
            ok: true,
            output_preview: null,
            edit: {
              path: file,
              removed: [],
              added: range(18).map((k) => `line ${String(k)}`),
            },
          };
        }
        case "edit": {
          const change = BIG_TURN_EDITS[next.edit++] ?? ["store.ts", 1, 1];
          return edit(path(change[0]), change[1], change[2]);
        }
        case "handoff":
          return tool("mcp__jev__delegate Tests for the split · w2 Codex");
        case "command":
          return tool(`Bash ${commands[next.command++] ?? "pnpm check"}`);
        case "failed":
          return tool(
            "Bash pnpm test settings",
            false,
            "Exit code 1\n1 failing: migrate v2→v3",
          );
        default:
          return tool("Grep settings in CHANGELOG.md", null);
      }
    }),
  );
};

const LONG_COMMAND = [
  "cat > /etc/hosts.d/flashboard.conf <<'EOF'",
  "# Flashboard local gateway",
  "127.0.0.1   gateway.jev.local",
  "127.0.0.1   usage.jev.local",
  "::1         gateway.jev.local",
  "EOF",
  "sudo systemctl reload systemd-resolved && \\",
  "  resolvectl flush-caches && resolvectl query gateway.jev.local",
  ...range(34).map(
    (i) =>
      `# check ${String(i + 1)}: resolvectl query host-${String(i + 1)}.jev.local`,
  ),
].join("\n");

const att = (
  name: string,
  kind: ChatAttachment["kind"],
  bytes: number,
  lines: number | null = null,
): ChatAttachment => ({
  name,
  path: `/state/attachments/${name}`,
  kind,
  bytes,
  lines,
});

const toggleTurn = (): ChatMessage[] => [
  user(1, TOGGLE_PROMPT),
  toggleReply(2),
];

const busy = (
  route: ProviderKey,
  model: string,
  reason: string,
): Partial<ChatSessionState> => ({
  busy: true,
  active_route: {
    provider: route,
    model,
    task: "feature",
    reason,
    switched_provider: false,
  },
});

/** Sessions for the many-sessions state: pinned, long titles, an untitled one, a terminal one. */
function manySessions(now: number): ChatHistoryEntry[] {
  const hour = 3_600_000;
  const rows: [string, string, number, ProviderKey[], boolean][] = [
    [
      "Release checklist for every Flashboard build, with the screenshots and the notes",
      "/src/jev-switch",
      50 * hour,
      ["claude"],
      true,
    ],
    [
      "Router weights for refactors",
      "/src/jev-switch",
      26 * hour,
      ["codex"],
      true,
    ],
    [
      "Strict review of PR 2598",
      "/Playground/jitera-frontend-core",
      1 * hour,
      ["codex"],
      false,
    ],
    [TOGGLE_TITLE, "/src/jev-switch", 2 * hour, ["claude"], false],
    [
      "Why is Antigravity cold-starting on the first turn after the laptop wakes up?",
      "/src/jev-switch",
      3 * hour,
      ["antigravity"],
      false,
    ],
    [
      "Untitled · “can you look at the failing watch test”",
      "/src/jev-switch",
      4 * hour,
      [],
      false,
    ],
    [
      "Fix flaky watch test on macOS",
      "/src/jev-switch",
      30 * hour,
      ["claude", "codex"],
      false,
    ],
    [
      "Explain the usage-io crate",
      "/src/usage-io",
      32 * hour,
      ["deepseek"],
      false,
    ],
    [
      "Gateway: retry budget per provider when the upstream returns 529 repeatedly",
      "/src/gateway",
      34 * hour,
      ["codex"],
      false,
    ],
  ];
  const named = rows.map(([title, project, ago, providers, pinned], i) => ({
    path: `/state/sessions/m${String(i)}.json`,
    project,
    title,
    saved_ms: now - ago,
    turns: providers.length === 0 ? 0 : 2 + i,
    providers,
    pinned,
    tags: i === 3 ? ["ui"] : [],
    archived: false,
    current: false,
  }));
  const archived = range(14).map((i) => ({
    path: `/state/sessions/a${String(i)}.json`,
    project: "/src/jev-switch",
    title: `Archived session ${String(i + 1)}`,
    saved_ms: now - (60 + i) * 24 * hour,
    turns: 2,
    providers: codexOnly,
    pinned: false,
    tags: [],
    archived: true,
    current: false,
  }));
  const older = range(40).map((i) => ({
    path: `/state/sessions/o${String(i)}.json`,
    project: "/src/jev-switch",
    title: `Older session ${String(i + 1)}`,
    saved_ms: now - (4 + i) * 24 * hour,
    turns: 3,
    providers: claudeOnly,
    pinned: false,
    tags: [],
    archived: false,
    current: false,
  }));
  return [...named, ...older, ...archived];
}

/** Claude at its 5-hour limit (100 %), back at 4:10 PM. */
function limitSnapshot(snapshot: Snapshot): Snapshot {
  return limitedSnapshot(snapshot, {
    claude: Date.UTC(2026, 11, 14, 9, 10, 0),
  });
}

/** Claude and Codex both at their 5-hour limit, back at 4:10 and 5:40 PM (no route). */
function noRouteSnapshot(snapshot: Snapshot): Snapshot {
  return limitedSnapshot(snapshot, {
    claude: Date.UTC(2026, 11, 14, 9, 10, 0),
    codex: Date.UTC(2026, 11, 14, 10, 40, 0),
  });
}

/** `snapshot` with each named provider's 5-hour window full until the given instant. */
function limitedSnapshot(
  snapshot: Snapshot,
  backAt: Partial<Record<ProviderKey, number>>,
): Snapshot {
  return {
    ...snapshot,
    providers: snapshot.providers.map((p) => {
      const at = backAt[p.provider];
      if (
        at === undefined ||
        (p.usage.state !== "known" && p.usage.state !== "stale")
      )
        return p;
      const back = Math.round(at / 1000);
      // The 5-hour window, or the first window a provider has.
      const meters = p.usage.reading.meters;
      const fiveHour = meters.findIndex(
        (m) => m.kind === "window" && m.window.kind === "five_hour",
      );
      const full =
        fiveHour >= 0 ? fiveHour : meters.findIndex((m) => m.kind === "window");
      return {
        ...p,
        usage: {
          ...p.usage,
          reading: {
            ...p.usage.reading,
            meters: meters.map((m, i) =>
              i === full && m.kind === "window"
                ? {
                    ...m,
                    used_bp: 10_000,
                    resets_at: back,
                    status: "rejected" as const,
                    severity: "critical" as const,
                  }
                : m,
            ),
          },
        },
      };
    }),
  };
}

type Layer = {
  chat?: Partial<ChatSessionState>;
  history?: (now: number) => ChatHistoryEntry[];
  snapshot?: (s: Snapshot) => Snapshot;
  seed?: ChatSeed;
  /** The engine never answers its first state (the agent is starting). */
  holdState?: boolean;
  fail?: MockScript["fail"];
  /** What opening a saved session loads, by its path. */
  transcripts?: MockScript["transcripts"];
  /** Sent prompts stream their reply, then the turn ends. */
  streamTurns?: MockScript["streamTurns"];
};

/** The design frames' folder (fb-design ChatFluid). */
const DESIGN_FOLDER = "~/src/jev-switch";

const saved = {
  title: TOGGLE_TITLE,
  session_path: "/state/sessions/h-toggle.json",
  workspace: DESIGN_FOLDER,
};

/** A long saved conversation: `turns` prompts and replies with lists, code and links, the
 *  shape a day's work leaves. Ids start at `first` so two of them never share one. */
export function longTranscript(
  topic: string,
  turns: number,
  first: number,
): ChatMessage[] {
  return range(turns).flatMap((i) => {
    const n = String(i + 1);
    const body = [
      `## ${topic}: step ${n}`,
      "",
      `I read \`src/lib/step${n}.ts\` and changed the parser. What changed:`,
      "",
      ...range(8).map(
        (j) =>
          `- item ${String(j + 1)}: **kept** the *order* of \`field${String(j)}\`, see https://example.com/${n}/${String(j)}`,
      ),
      "",
      "```ts",
      `export function step${n}(input: string): string {`,
      "  return input.trim();",
      "}",
      "```",
      "",
      "The tests pass. ".repeat(12).trim(),
    ].join("\n");
    return [
      user(first + i * 2, `${topic}: please do step ${n} and run the tests`),
      reply(first + i * 2 + 1, "claude", "claude-sonnet-5-5", body, {
        tool_calls: range(4).map((k) =>
          tool(`Bash cargo test --lib step${n}_${String(k)}`),
        ),
      }),
    ];
  });
}

/** Three long sessions in three folders (`longsessions`): switching between them is the
 *  path the switch-speed check measures. */
const LONG_TURNS = 150;
const longRows: [string, string][] = [
  ["Port the gateway retry budget", "/src/gateway"],
  ["Flashboard thread switching", "/src/jev-switch"],
  ["Usage ledger rewrite", "/src/usage-io"],
];
function longPath(i: number): string {
  return `/state/sessions/long${String(i)}.json`;
}
function longSessions(now: number): ChatHistoryEntry[] {
  return longRows.map(([title, project], i) => ({
    path: longPath(i),
    project,
    title,
    saved_ms: now - (i + 1) * 3_600_000,
    turns: LONG_TURNS,
    providers: claudeOnly,
    pinned: false,
    tags: [],
    archived: false,
    current: false,
  }));
}
const longTranscripts: Record<string, ChatMessage[]> = Object.fromEntries(
  longRows.map(([title], i) => [
    longPath(i),
    longTranscript(title, LONG_TURNS, (i + 1) * 100_000),
  ]),
);

const layers: Record<ChatScenario, Layer> = {
  empty: { chat: { workspace: DESIGN_FOLDER } },
  loading: { holdState: true },
  conversation: { chat: { ...saved, messages: toggleTurn() } },
  streaming: {
    chat: {
      title: "Strict review of PR 2598",
      workspace: "~/Playground/jitera-frontend-core",
      messages: [user(1, PR_PROMPT)],
      ...busy(
        "codex",
        "gpt-6.1-sol",
        "task: review (0.91) -> codex gpt-6.1-sol",
      ),
      streaming_tools: [
        ...prReads.slice(0, 5),
        tool("Grep NiceModal.show"),
        tool("Bash git diff main...HEAD --stat"),
        tool("Read src/owner/team-modals.tsx", null),
      ],
      streaming_thinking:
        "Reading the diff first.\n\nChecking whether the modal closes after onConfirmationRequired resolves…",
    },
  },
  longturn: {
    chat: {
      title: "Strict review of PR 2598",
      workspace: "~/Playground/jitera-frontend-core",
      session_path: "/state/sessions/h-pr.json",
      messages: [user(1, PR_PROMPT), longReply()],
    },
  },
  agentturn: {
    chat: {
      title: HARNESS_PROMPT,
      workspace: HARNESS_ROOT,
      session_path: "/state/sessions/h-harness.json",
      messages: [
        user(1, HARNESS_PROMPT),
        reply(2, "codex", "gpt-6.1-terra", "", {
          status: "failed",
          route_reason: "task: feature (0.90) -> codex gpt-6.1-terra",
          content:
            "You've hit your usage limit. Upgrade to Pro or try again at Dec 7th, 2026 12:50 AM.",
        }),
        user(3, "Continue from where you stopped."),
        harnessDone(),
        user(5, "Now make the close hint remember that it was seen."),
      ],
      ...busy(
        "antigravity",
        "gemini-4-hydrogen-high",
        "task: feature (0.98) -> antigravity gemini-4-hydrogen-high",
      ),
      streaming_tools: harnessLive(),
      notes: harnessNotes,
      streaming_thinking:
        "The hint flag lives in settings; checking that the store writes it once.",
    },
  },
  bigturn: {
    chat: {
      title: "Split the settings store into per-section modules",
      workspace: DESIGN_FOLDER,
      session_path: "/state/sessions/h-big.json",
      messages: [
        user(
          1,
          "Split the settings store into per-section modules and test each one.",
        ),
      ],
      ...busy(
        "claude",
        "claude-opus-5-5",
        "task: refactor (0.86) -> claude claude-opus-5-5",
      ),
      streaming_tools: bigTurn(),
      streaming_thinking: "Running the store tests once more before I answer.",
    },
  },
  approval: {
    chat: {
      ...saved,
      // A command asks in Edit mode (Auto would run it without asking).
      mode: "edit",
      messages: [user(1, TOGGLE_PROMPT)],
      ...busy(
        "claude",
        "claude-sonnet-5-5",
        "task: feature (0.88) -> claude claude-sonnet-5-5",
      ),
      streaming_tools: [
        tool("Read src/screens/Settings.svelte"),
        tool("Grep theme"),
      ],
      pending_permission: {
        request_id: "perm_1",
        tool: "Bash",
        summary: "pnpm test --filter settings",
        blocked_path: null,
        can_always: true,
        always_label: "pnpm test",
        edit: null,
      },
    },
  },
  approval_edit: {
    chat: {
      ...saved,
      mode: "ask",
      messages: [user(1, TOGGLE_PROMPT)],
      ...busy(
        "claude",
        "claude-sonnet-5-5",
        "task: feature (0.88) -> claude claude-sonnet-5-5",
      ),
      streaming_tools: [
        tool("Read src/screens/Settings.svelte"),
        tool("Grep theme"),
      ],
      pending_permission: {
        request_id: "perm_2",
        tool: "Edit",
        summary: "src/screens/Settings.svelte",
        blocked_path: null,
        can_always: true,
        always_label: "edits in src/",
        edit: {
          path: "src/screens/Settings.svelte",
          removed: ['<SelectField label="Theme" disabled />', "</Section>"],
          added: [
            "<ThemeSelect value={settings.theme} />",
            '<SwitchRow label="Start at login" />',
            "<ThemeSelect",
            '  options={["system", "light", "dark"]}',
            "  value={settings.theme}",
            "  onchange={(theme) => settings.update({ theme })}",
            "/>",
            '<p class="hint">System follows your OS.</p>',
            "</Section>",
            "",
            '<Section title="Behaviour">',
            '  <SwitchRow label="Keep running in the tray" />',
            "</Section>",
            "",
          ],
        },
      },
    },
  },
  approval_long: {
    chat: {
      ...saved,
      // A command asks in Edit mode (Auto would run it without asking).
      mode: "edit",
      messages: [user(1, TOGGLE_PROMPT)],
      ...busy(
        "claude",
        "claude-sonnet-5-5",
        "task: feature (0.88) -> claude claude-sonnet-5-5",
      ),
      streaming_tools: [
        tool("Read src/screens/Settings.svelte"),
        tool("Grep theme"),
      ],
      pending_permission: {
        request_id: "perm_3",
        tool: "Bash",
        summary: LONG_COMMAND,
        blocked_path: "/etc/hosts.d",
        can_always: true,
        always_label: "this command",
        edit: null,
      },
    },
  },
  attach: {
    chat: { ...saved, messages: toggleTurn() },
    seed: {
      draft:
        "Make dark mode match this screenshot. Tokens and the old spec are attached.",
      tray: [
        {
          kind: "ready",
          attachment: att("settings-dark.png", "image", 1_200_000),
        },
        {
          kind: "ready",
          attachment: att("theme-tokens.css", "file", 4_000),
        },
        { kind: "reading", name: "ui-spec.pdf", bytes: 2_400_000 },
        {
          kind: "refused",
          name: "screen-recording.mov",
          bytes: 212_000_000,
          reason: "over 20 MB",
        },
      ],
    },
  },
  attach_errors: {
    chat: { ...saved, messages: toggleTurn() },
    seed: {
      draft: "Here's the recording and the build. Why does the toggle flicker?",
      tray: [
        {
          kind: "refused",
          name: "toggle-flicker-recording.mov",
          bytes: 212_000_000,
          reason: "over 20 MB",
        },
        {
          kind: "refused",
          name: "build-artifacts",
          bytes: null,
          reason: "a folder · reference it by path instead",
        },
        {
          kind: "ready",
          attachment: att("tauri-dev.log", "file", 38_000, 412),
        },
      ],
    },
  },
  failed: {
    chat: {
      ...saved,
      messages: [
        user(1, TOGGLE_PROMPT),
        reply(
          2,
          "claude",
          "claude-sonnet-5-5",
          "Claude stopped answering (no output for 60 s). Nothing was changed.",
          {
            status: "failed",
            tool_calls: [
              tool("Read src/screens/Settings.svelte"),
              tool("Read src/lib/stores/settings.svelte.ts"),
              tool("Grep theme"),
            ],
            usage: null,
          },
        ),
      ],
    },
    seed: { draft: TOGGLE_PROMPT },
  },
  stopped: {
    chat: {
      ...saved,
      messages: [
        user(1, TOGGLE_PROMPT),
        reply(
          2,
          "claude",
          "claude-sonnet-5-5",
          "Settings now has a Theme control with System, Light and Dark. It writes to the existing settings store, so the",
          {
            status: "cancelled",
            tool_calls: [
              tool("Read src/screens/Settings.svelte"),
              tool("Read src/lib/stores/settings.svelte.ts"),
              tool("Grep theme"),
              settingsEdit,
            ],
            changed_files: ["src/screens/Settings.svelte"],
          },
        ),
      ],
    },
  },
  noroute: {
    chat: {
      ...saved,
      messages: [
        user(1, TOGGLE_PROMPT),
        reply(2, "claude", "", "", {
          provider: null,
          model: null,
          route_reason: null,
          status: "no_route",
          usage: null,
        }),
      ],
    },
    snapshot: noRouteSnapshot,
  },
  queued: {
    chat: {
      ...saved,
      messages: [user(1, TOGGLE_PROMPT)],
      ...busy(
        "claude",
        "claude-sonnet-5-5",
        "task: feature (0.88) -> claude claude-sonnet-5-5",
      ),
      streaming_tools: [
        tool("Read src/screens/Settings.svelte"),
        tool("Grep theme"),
        settingsEdit,
        tool("Bash pnpm test --filter settings", null),
      ],
      streaming_thinking:
        "Running the settings tests before I explain the change…",
      queued: [
        {
          id: 1,
          prompt: "Also make the toggle remember System when the OS changes",
          attachments: [],
        },
        {
          id: 2,
          prompt: "Then update the screenshot in the README",
          attachments: [],
        },
      ],
    },
    seed: { draft: "Use the same toggle in the tray window" },
  },
  limit: {
    chat: {
      ...saved,
      messages: [
        user(1, TOGGLE_PROMPT),
        toggleReply(2, {
          provider: "codex",
          model: "gpt-6.1-sol",
          route_reason: "task: feature (0.88) -> codex gpt-6.1-sol",
          tool_calls: [
            tool("Read src/screens/Settings.svelte"),
            tool("Read src/lib/stores/settings.svelte.ts"),
            tool("Grep theme"),
            settingsEdit,
            tool("Bash pnpm test --filter settings", true),
          ],
          content:
            "Settings now has a Theme control with System, Light and Dark. Claude ran out part-way, so Codex picked up from the files Claude had read; nothing was done twice.",
        }),
      ],
    },
    snapshot: limitSnapshot,
  },
  team: {
    chat: {
      title: "Split the settings store into per-section modules",
      orchestrate: true,
      messages: [
        user(
          1,
          "Split the settings store into per-section modules, keep the public API, and add tests for each section.",
        ),
      ],
      ...busy(
        "claude",
        "claude-opus-5-5",
        "orchestration · Claude plans · team 0.78 ≥ 0.60",
      ),
      streaming_tools: [
        ...range(14).map((i) =>
          tool(`Read src/lib/stores/settings/part-${String(i)}.ts`),
        ),
        tool("Grep settings.update"),
        tool("Grep SettingsPatch"),
        tool("Glob src/lib/stores/**"),
        tool(
          "mcp__jev__delegate Move thresholds + notifications · w1 Codex",
          true,
        ),
        tool(
          "mcp__jev__delegate Move appearance + behaviour · w2 Antigravity",
          false,
          "worker failed after 48s",
        ),
        tool(
          "mcp__jev__delegate Move appearance + behaviour · try 2 · w4 Codex",
          null,
        ),
        tool("mcp__jev__delegate Tests for each section · w3 DeepSeek", null),
      ],
      streaming_thinking:
        "w4 is moving the theme field; w3's tests are waiting for review…",
    },
  },
  manysessions: {
    chat: {
      ...saved,
      session_path: "/state/sessions/m3.json",
      messages: toggleTurn(),
    },
    history: manySessions,
  },
  longsessions: {
    chat: {
      title: longRows[0]?.[0] ?? null,
      workspace: longRows[0]?.[1] ?? DESIGN_FOLDER,
      session_path: longPath(0),
      messages: longTranscripts[longPath(0)] ?? [],
    },
    history: longSessions,
    transcripts: longTranscripts,
    // A sent prompt streams a long reply (paragraphs, a list, code), then the turn ends.
    // Its five pieces span about 2.4 s, longer than Playwright's one-second polling step,
    // so a screen test always sees the turn while it streams.
    streamTurns: {
      pieces:
        longTranscript("Streamed reply", 1, 0)[1]?.content.split(/(?<=\n\n)/) ??
        [],
      everyMs: 400,
      thinking: "Read the parser first.\n\nThen run the tests.",
    },
  },
  rtl: {
    chat: {
      title: "زر الوضع الداكن في صفحة الإعدادات",
      workspace: DESIGN_FOLDER,
      messages: [
        user(
          1,
          "أضف زرًا للوضع الداكن إلى صفحة الإعدادات، واشرح لي ما الذي غيّرته في الملفات.",
        ),
        reply(
          2,
          "claude",
          "claude-sonnet-5-5",
          "أضفت عنصر **المظهر** بثلاثة خيارات: النظام والفاتح والداكن. الخيار يُحفظ في `settings.json` ويتبع `prefers-color-scheme` عند اختيار النظام.\n\n1. شغّلت اختبارات الإعدادات: نجحت كلها (١٢ من ١٢).",
          {
            tool_calls: [
              tool("Read src/screens/Settings.svelte"),
              tool("Read src/lib/stores/settings.svelte.ts"),
              tool("Grep theme"),
              settingsEdit,
              tool("Bash pnpm test --filter settings", true),
            ],
          },
        ),
        user(
          3,
          "Thanks. Now the tray window too — חלון המגש as the Hebrew users call it.",
        ),
      ],
    },
    seed: { draft: "תוסיף את אותו מתג גם לחלון המגש, בבקשה." },
  },
  senderror: {
    chat: { ...saved, messages: toggleTurn() },
    seed: { draft: "Now add the same toggle to the tray window." },
    fail: { chatSend: { code: "io" } },
  },
  rich: {
    chat: {
      title: "Compare the three router weightings",
      workspace: DESIGN_FOLDER,
      messages: [
        user(
          1,
          "Compare the three router weightings on last week's turns. Table please, and the config I should use.",
        ),
        reply(
          2,
          "codex",
          "gpt-6.1-sol",
          [
            "### Results on 412 turns",
            "",
            "| Weighting | Accepted | Retries | Plan used |",
            "| --- | ---: | ---: | ---: |",
            "| Balanced (now) | 86% | 41 | 62% |",
            "| Cost-first | 79% | 77 | 38% |",
            "| Quality-first | 91% | 22 | 88% |",
            "",
            "### What I'd use",
            "",
            "1. Keep **Balanced** as the default; it loses 5 points of acceptance against Quality-first but uses a third less plan.",
            "2. Switch refactors to Quality-first, where retries cost the most:",
            "",
            "```toml",
            "[router.weights]",
            'default  = "balanced"',
            'refactor = { profile = "quality-first", min_context = 200_000, fallback = ["codex", "claude"] }',
            "```",
            "",
            "- [x] Weights file read",
            "- [ ] Apply the change (needs Edit mode)",
          ].join("\n"),
          {
            route_reason: "task: analysis (0.91) -> codex gpt-6.1-sol",
            tool_calls: [
              tool("Read eval/turns-last-week.jsonl"),
              tool("Bash jq -c . eval/turns-last-week.jsonl | wc -l", true),
              tool(
                "Bash jq -s 'group_by(.weighting)' eval/turns-last-week.jsonl",
                true,
              ),
            ],
          },
        ),
      ],
    },
  },
};

/** The chat state the fragment names (`chat=`), or `null`. */
export function chatScenarioFrom(value: string | null): ChatScenario | null {
  return chatScenarios.find((name) => name === value) ?? null;
}

/** `script` with the chat state laid over it, and what to seed into the UI stores. */
export function withChatScenario(
  script: MockScript,
  scenario: ChatScenario,
  now: number = Date.now(),
): { script: MockScript; seed: ChatSeed } {
  const layer = layers[scenario];
  return {
    script: {
      ...script,
      chat: { ...script.chat, ...layer.chat },
      chatHistory: layer.history ? layer.history(now) : script.chatHistory,
      snapshot: layer.snapshot
        ? layer.snapshot(script.snapshot)
        : script.snapshot,
      holdChatState: layer.holdState ?? false,
      fail: { ...script.fail, ...layer.fail },
      transcripts: layer.transcripts ?? script.transcripts ?? {},
      ...(layer.streamTurns === undefined
        ? {}
        : { streamTurns: layer.streamTurns }),
    },
    seed: layer.seed ?? {},
  };
}

/** The live turns behind `bigturn` and `agentturn`, for the star map's tests. */
export const turnFixtures = { bigturn: bigTurn, agentturn: harnessLive };
