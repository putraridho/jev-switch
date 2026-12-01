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
  | "rtl";

/** Every chat state, in a fixed order. */
export const chatScenarios: readonly ChatScenario[] = [
  "empty",
  "loading",
  "conversation",
  "streaming",
  "longturn",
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
  "rtl",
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

1. \`DisableAIModelModal\` stays open after confirm. \`onConfirmationRequired\` resolves but the modal is never hidden, so the next \`NiceModal.show\` reuses the stale count. [owner-team-model-section.tsx](src/owner/owner-team-model-section.tsx)
2. \`handleDropdownOpenChange\` returns early while \`busyRef\` is set, so the dropdown cannot reopen during \`refreshLatestModels\`. [use-model-selector.ts](src/owner/use-model-selector.ts)

**Consistency**

3. The section spinner is 16 px; the other owner settings use the 20 px \`Spinner\`.
4. \`ChatAgentModelSelector\` silently swaps an unavailable model for the first one; elsewhere a warning is shown. [chat-agent-model-selector.tsx](src/owner/chat-agent-model-selector.tsx)
5. The confirm button says “OK”; the other team modals say “Disable”.

\`\`\`tsx
// owner-team-model-section.tsx, line 88: the modal is shown but never hidden
await NiceModal.show(DisableAIModelModal, { count: selectedModels.length, onConfirmationRequired: () => refreshLatestModels() });
\`\`\`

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
  const back = Math.round(Date.UTC(2026, 11, 14, 9, 10, 0) / 1000);
  return {
    ...snapshot,
    providers: snapshot.providers.map((p) => {
      if (
        p.provider !== "claude" ||
        (p.usage.state !== "known" && p.usage.state !== "stale")
      )
        return p;
      return {
        ...p,
        usage: {
          ...p.usage,
          reading: {
            ...p.usage.reading,
            meters: p.usage.reading.meters.map((m) =>
              m.kind === "window" && m.window.kind === "five_hour"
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
};

const saved = {
  title: TOGGLE_TITLE,
  session_path: "/state/sessions/h-toggle.json",
};

const layers: Record<ChatScenario, Layer> = {
  empty: {},
  loading: { holdState: true },
  conversation: { chat: { ...saved, messages: toggleTurn() } },
  streaming: {
    chat: {
      title: "Strict review of PR 2598",
      workspace: "/Playground/jitera-frontend-core",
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
      workspace: "/Playground/jitera-frontend-core",
      session_path: "/state/sessions/h-pr.json",
      messages: [user(1, PR_PROMPT), longReply()],
    },
  },
  approval: {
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
      ],
      pending_permission: {
        request_id: "perm_1",
        tool: "Bash",
        summary: "pnpm test --filter settings",
        blocked_path: null,
        can_always: true,
        always_label: "pnpm test",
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
      },
    },
  },
  approval_long: {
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
      ],
      pending_permission: {
        request_id: "perm_3",
        tool: "Bash",
        summary: LONG_COMMAND,
        blocked_path: "/etc/hosts.d",
        can_always: true,
        always_label: "this command",
      },
    },
  },
  attach: {
    chat: { ...saved, messages: toggleTurn() },
    seed: {
      draft: "Here's the log from the run. Why does the toggle flicker?",
      tray: [
        {
          kind: "ready",
          attachment: att("tauri-dev.log", "file", 38_000, 412),
        },
        {
          kind: "ready",
          attachment: att("settings-notes.md", "text", 2_400, 61),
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
          name: "Flashboard-setup.exe",
          bytes: null,
          reason: "can't read this kind of file",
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
    seed: { draft: TOGGLE_PROMPT },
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
  rtl: {
    chat: {
      title: "مفتاح الوضع الداكن في الإعدادات",
      messages: [
        user(
          1,
          "أضف مفتاح الوضع الداكن إلى صفحة الإعدادات واشرح ما الذي غيّرته.",
        ),
        reply(
          2,
          "claude",
          "claude-sonnet-5-5",
          "أضفت عنصر تحكم للسمة في صفحة الإعدادات: النظام، فاتح، داكن. يكتب الاختيار في `settings.theme` فيبقى بعد إعادة التشغيل.",
          {
            tool_calls: [
              tool("Read src/screens/Settings.svelte"),
              settingsEdit,
            ],
          },
        ),
      ],
    },
    seed: { draft: "שנה גם את חלון המגש" },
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
    },
    seed: layer.seed ?? {},
  };
}
