// The mock `IpcClient` for unit, component and screen tests (docs/dashboard/DESIGN.md 10).

import type { CommandError } from "./bindings/CommandError";
import type { Diagnostics } from "./bindings/Diagnostics";
import type { HistorySeries } from "./bindings/HistorySeries";
import type { Route } from "./bindings/Route";
import type { Settings } from "./bindings/Settings";
import type { Snapshot } from "./bindings/Snapshot";
import type { UpdateInfo } from "./bindings/UpdateInfo";
import type { ChatAttachment } from "./chat-bindings/ChatAttachment";
import type { ChatAttachResult } from "./chat-bindings/ChatAttachResult";
import type { ChatEvent } from "./chat-bindings/ChatEvent";
import type { ChatHistoryEntry } from "./chat-bindings/ChatHistoryEntry";
import type { ChatMessage } from "./chat-bindings/ChatMessage";
import type { ChatSessionState } from "./chat-bindings/ChatSessionState";
import type { IpcClient } from "./client";
import type { WorkspaceScript } from "../workspace/fixtures";
import { createMockWorkspaceClient } from "../workspace/mock";

/** Everything a mock client answers with. */
export type MockScript = {
  snapshot: Snapshot;
  settings: Settings;
  history: HistorySeries;
  diagnostics: Diagnostics;
  chat: ChatSessionState;
  /** Saved sessions the chat history lists. */
  chatHistory: ChatHistoryEntry[];
  /** Sent prompts stream their reply as these pieces, one every `everyMs`, and the turn
   * then ends with the whole reply (as the engine does); answered at once otherwise. */
  streamTurns?: { pieces: string[]; everyMs: number; thinking: string };
  /** What opening a saved session loads, by its path; a two-message stand-in otherwise. */
  transcripts?: Record<string, ChatMessage[]>;
  /** The engine never answers its first state (the agent is still starting), nor the
   * saved sessions. */
  holdChatState?: boolean;
  /** The chat folder's MCP servers, skills and permission rules. */
  workspace: WorkspaceScript;
  fail: Partial<
    Record<
      | "refresh"
      | "getHistory"
      | "updateSettings"
      | "chatSend"
      | "chatAttachData"
      | "getDiagnostics",
      CommandError
    >
  >;
};

/** One recorded command call. */
export type MockCall = {
  command:
    | "getSnapshot"
    | "refresh"
    | "getHistory"
    | "getSettings"
    | "updateSettings"
    | "getDiagnostics"
    | "checkUpdate"
    | "installUpdate"
    | "chatGetState"
    | "chatSend"
    | "chatAttachData"
    | "chatAttachText"
    | "chatCancel"
    | "chatSetWorkspace"
    | "chatSetMode"
    | "chatSetPin"
    | "chatSetOrchestrate"
    | "chatAnswerPermission"
    | "chatNewSession"
    | "chatHistory"
    | "chatOpen"
    | "chatListDirs"
    | "chatUnqueue"
    | "chatShow"
    | "chatMarkSession"
    | "appQuit"
    | "appOpenUrl";
  /** The address `appOpenUrl` was asked to open. */
  url?: string;
};

/** A client a test can drive: push snapshots, chat events, send routes, read the calls made. */
export interface MockIpcClient extends IpcClient {
  push(s: Snapshot): void;
  pushChat(e: ChatEvent): void;
  navigate(r: Route): void;
  /** The shell asks to quit (a turn is running). */
  requestQuit(): void;
  readonly calls: readonly MockCall[];
}

/** How the mock behaves beyond its script. */
export type MockOptions = {
  /** How long a workspace reload or change takes (0 in unit tests). */
  workspaceDelayMs?: number;
};

/** A mock client that answers from `script`. */
export function createMockClient(
  script: MockScript,
  options: MockOptions = {},
): MockIpcClient {
  const calls: MockCall[] = [];
  const snapshots = new Set<(snapshot: Snapshot) => void>();
  const routes = new Set<(route: Route) => void>();
  const chatEvents = new Set<(event: ChatEvent) => void>();
  const quitListeners = new Set<() => void>();
  let currentSnapshot = script.snapshot;
  let currentSettings = { ...script.settings };
  let currentChat: ChatSessionState = {
    ...script.chat,
    messages: [...script.chat.messages],
    providers: [...script.chat.providers],
    models: [...script.chat.models],
  };

  // Chats left while their turn ran, with what they had (the service keeps them running).
  let backgroundChats: ChatSessionState[] = [];
  let nextChatId = currentChat.chat_id + 1;
  /** Before another conversation takes the front: a running one moves behind. */
  function makeWay(): void {
    if (!currentChat.busy) return;
    backgroundChats = [...backgroundChats, currentChat];
    currentChat = {
      ...currentChat,
      chat_id: nextChatId++,
      busy: false,
      queued: [],
    };
  }
  /** The front chat as the UI gets it, with the chats behind it listed. */
  function withBackground(): ChatSessionState {
    currentChat = {
      ...currentChat,
      background: backgroundChats.map((c) => ({
        chat_id: c.chat_id,
        title:
          c.title ??
          c.messages.find((m) => m.role === "user")?.content ??
          "New session",
        session_path: c.session_path,
        workspace: c.workspace,
        busy: c.busy,
        waiting: c.pending_permission !== null,
      })),
    };
    return currentChat;
  }

  // Saved sessions: the script's, plus the one the chat writes once it has a turn.
  let savedChats: ChatHistoryEntry[] = script.chatHistory.map((e) => ({
    ...e,
  }));
  let sessionCount = 0;
  function saveCurrent(title: string): void {
    const path =
      currentChat.session_path ??
      `/state/sessions/mock/${String(Date.now())}-${String(++sessionCount)}.json`;
    currentChat = { ...currentChat, session_path: path };
    const turns = currentChat.messages.filter(
      (m) => m.role === "assistant",
    ).length;
    const known = savedChats.find((e) => e.path === path);
    savedChats = [
      {
        path,
        project: currentChat.workspace,
        title: currentChat.title ?? title,
        saved_ms: Date.now(),
        turns,
        providers: ["claude"],
        pinned: known?.pinned ?? false,
        tags: known?.tags ?? [],
        archived: known?.archived ?? false,
        current: true,
      },
      ...savedChats.filter((e) => e.path !== path),
    ];
  }

  // Files "kept" by the attach commands, by path, the way the app stages them.
  const staged = new Map<string, ChatAttachment>();
  function stage(attachment: ChatAttachment): ChatAttachResult {
    staged.set(attachment.path, attachment);
    return { status: "ready", attachment };
  }

  /** A whole turn at once: the prompt, a reply, and the session saved. */
  function runTurn(trimmed: string, attachments: ChatAttachment[]): void {
    if (script.streamTurns !== undefined) {
      streamTurn(trimmed, attachments, script.streamTurns);
      return;
    }
    const nextId = currentChat.messages.length + 1;
    currentChat = {
      ...currentChat,
      messages: [
        ...currentChat.messages,
        {
          id: nextId,
          role: "user",
          content: trimmed,
          provider: null,
          model: null,
          route_reason: null,
          tool_calls: [],
          thinking: null,
          changed_files: [],
          status: "answered",
          usage: null,
          attachments,
        },
        {
          id: nextId + 1,
          role: "assistant",
          content: `Mock reply in ${currentChat.workspace} (${currentChat.mode} mode).`,
          provider: "claude",
          model: "claude-sonnet-5-5",
          route_reason: "task: feature (0.88) -> claude claude-sonnet-5-5",
          tool_calls: [],
          thinking: null,
          changed_files: [],
          status: "answered",
          usage: {
            input_tokens: 420,
            output_tokens: 64,
            cache_read_tokens: 0,
          },
          attachments: [],
        },
      ],
    };
    saveCurrent(
      currentChat.messages.find((m) => m.role === "user")?.content ?? trimmed,
    );
  }

  /** The prompt as the engine logs it. */
  function userEntry(
    id: number,
    content: string,
    attachments: ChatAttachment[],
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

  /** A turn that streams its reply piece by piece, then ends with the whole of it. */
  function streamTurn(
    trimmed: string,
    attachments: ChatAttachment[],
    stream: NonNullable<MockScript["streamTurns"]>,
  ): void {
    const first = Math.max(0, ...currentChat.messages.map((m) => m.id)) + 1;
    const reason = "task: feature (0.88) -> claude claude-sonnet-5-5";
    currentChat = {
      ...currentChat,
      busy: true,
      streaming_text: "",
      active_route: {
        provider: "claude",
        model: "claude-sonnet-5-5",
        task: "feature",
        reason,
        switched_provider: false,
      },
      messages: [
        ...currentChat.messages,
        userEntry(first, trimmed, attachments),
      ],
    };
    stream.pieces.forEach((text, i) => {
      setTimeout(
        () => {
          currentChat = {
            ...currentChat,
            streaming_text: currentChat.streaming_text + text,
          };
          emitChat({ kind: "text_delta", text });
        },
        stream.everyMs * (i + 1),
      );
    });
    setTimeout(
      () => {
        currentChat = {
          ...currentChat,
          busy: false,
          streaming_text: "",
          active_route: null,
          messages: [
            ...currentChat.messages,
            {
              id: first + 1,
              role: "assistant",
              content: stream.pieces.join(""),
              provider: "claude",
              model: "claude-sonnet-5-5",
              route_reason: reason,
              tool_calls: [],
              thinking: stream.thinking,
              changed_files: [],
              status: "answered",
              usage: {
                input_tokens: 420,
                output_tokens: 64,
                cache_read_tokens: 0,
              },
              attachments: [],
            },
          ],
        };
        saveCurrent(trimmed);
        emitChat({ kind: "state", state: withBackground() });
        runNextQueued();
      },
      stream.everyMs * (stream.pieces.length + 1),
    );
  }

  /** After a turn ends, the next queued message runs (the engine's run_next_queued). */
  function runNextQueued(): void {
    const next = currentChat.queued[0];
    if (next === undefined) return;
    currentChat = { ...currentChat, queued: currentChat.queued.slice(1) };
    runTurn(next.prompt, next.attachments);
  }
  let queueId = Math.max(0, ...script.chat.queued.map((m) => m.id));

  function emitChat(event: ChatEvent): void {
    chatEvents.forEach((cb) => {
      cb(event);
    });
  }

  return {
    ...createMockWorkspaceClient(
      script.workspace,
      options.workspaceDelayMs === undefined
        ? {}
        : { delayMs: options.workspaceDelayMs },
    ),
    getSnapshot: () => {
      calls.push({ command: "getSnapshot" });
      return Promise.resolve({ status: "ok", value: currentSnapshot });
    },
    refresh: () => {
      calls.push({ command: "refresh" });
      const error = script.fail.refresh;
      return Promise.resolve(
        error ? { status: "error", error } : { status: "ok", value: null },
      );
    },
    getHistory: () => {
      calls.push({ command: "getHistory" });
      const error = script.fail.getHistory;
      return Promise.resolve(
        error
          ? { status: "error", error }
          : { status: "ok", value: script.history },
      );
    },
    getSettings: () => {
      calls.push({ command: "getSettings" });
      return Promise.resolve({ status: "ok", value: currentSettings });
    },
    updateSettings: (patch) => {
      calls.push({ command: "updateSettings" });
      const error = script.fail.updateSettings;
      if (error) return Promise.resolve({ status: "error", error });
      currentSettings = { ...currentSettings, ...patch };
      return Promise.resolve({ status: "ok", value: currentSettings });
    },
    getDiagnostics: () => {
      calls.push({ command: "getDiagnostics" });
      const error = script.fail.getDiagnostics;
      return Promise.resolve(
        error
          ? { status: "error", error }
          : { status: "ok", value: script.diagnostics },
      );
    },
    checkUpdate: () => {
      calls.push({ command: "checkUpdate" });
      const info: UpdateInfo = {
        current: { major: 0, minor: 1, patch: 0 },
        latest: { major: 0, minor: 1, patch: 0 },
        available: false,
        can_install: false,
      };
      return Promise.resolve({ status: "ok", value: info });
    },
    installUpdate: () => {
      calls.push({ command: "installUpdate" });
      return Promise.resolve({
        status: "ok",
        value: {
          updated: false,
          version: { major: 0, minor: 1, patch: 0 },
          restart_required: false,
        },
      });
    },
    onUpdateAvailable: () => Promise.resolve(() => undefined),
    onSnapshot: (cb) => {
      snapshots.add(cb);
      return Promise.resolve(() => {
        snapshots.delete(cb);
      });
    },
    onNavigate: (cb) => {
      routes.add(cb);
      return Promise.resolve(() => {
        routes.delete(cb);
      });
    },

    chatGetState: () => {
      calls.push({ command: "chatGetState" });
      if (script.holdChatState === true) return new Promise(() => undefined);
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatAttachData: (name, data) => {
      calls.push({ command: "chatAttachData" });
      const error = script.fail.chatAttachData;
      if (error) return Promise.resolve({ status: "error", error });
      const bytes = Math.floor((data.replace(/=+$/, "").length * 3) / 4);
      const ext = name.slice(name.lastIndexOf(".") + 1).toLowerCase();
      const image = ["png", "jpg", "jpeg", "gif", "webp"].includes(ext);
      return Promise.resolve({
        status: "ok",
        value: stage({
          name,
          path: `/staged/${String(staged.size)}/${name}`,
          kind: image ? "image" : "file",
          bytes,
          lines: null,
        }),
      });
    },
    chatAttachText: (text) => {
      calls.push({ command: "chatAttachText" });
      return Promise.resolve({
        status: "ok",
        value: stage({
          name: "Pasted text",
          path: `/staged/${String(staged.size)}/pasted-text.txt`,
          kind: "text",
          bytes: text.length,
          lines: text.split("\n").length,
        }),
      });
    },
    chatSend: (prompt, attachmentPaths) => {
      calls.push({ command: "chatSend" });
      const error = script.fail.chatSend;
      if (error) return Promise.resolve({ status: "error", error });
      const trimmed = prompt.trim();
      const attachments = attachmentPaths.flatMap((p) => {
        const a = staged.get(p);
        return a === undefined ? [] : [a];
      });
      if (attachments.length !== attachmentPaths.length) {
        return Promise.resolve({
          status: "error",
          error: { code: "invalid_argument" },
        });
      }
      if (trimmed.length === 0 && attachments.length === 0) {
        return Promise.resolve({
          status: "error",
          error: { code: "invalid_argument" },
        });
      }
      // While a turn runs the engine queues the message (it runs after, in order).
      if (currentChat.busy) {
        currentChat = {
          ...currentChat,
          queued: [
            ...currentChat.queued,
            { id: ++queueId, prompt: trimmed, attachments },
          ],
        };
      } else {
        runTurn(trimmed, attachments);
      }
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatHistory: (query, cursor, limit, archived = false) => {
      calls.push({ command: "chatHistory" });
      // A held chat (the loading state) holds its saved sessions too.
      if (script.holdChatState === true) return new Promise(() => undefined);
      // Stands in for the database's word search: every word in the title or folder.
      const words = (query ?? "").toLowerCase().split(/\s+/).filter(Boolean);
      const matching = savedChats.filter((e) => {
        if (e.archived !== archived) return false;
        const hay = `${e.title} ${e.project}`.toLowerCase();
        return words.every((w) => hay.includes(w));
      });
      const start = Number(cursor ?? "0");
      const page = matching.slice(start, start + limit);
      return Promise.resolve({
        status: "ok",
        value: {
          entries: page.map((e) => ({
            ...e,
            current: e.path === currentChat.session_path,
          })),
          next_cursor:
            start + limit < matching.length ? String(start + limit) : null,
        },
      });
    },
    chatOpen: (path) => {
      calls.push({ command: "chatOpen" });
      const entry = savedChats.find((e) => e.path === path);
      if (entry === undefined) {
        return Promise.resolve({
          status: "error",
          error: { code: "invalid_argument" },
        });
      }
      makeWay();
      currentChat = {
        ...currentChat,
        workspace: entry.project,
        title: entry.title,
        session_path: entry.path,
        notes: [],
        messages: script.transcripts?.[entry.path] ?? [
          {
            id: 1,
            role: "user",
            content: entry.title,
            provider: null,
            model: null,
            route_reason: null,
            tool_calls: [],
            thinking: null,
            changed_files: [],
            status: "answered",
            usage: null,
            attachments: [],
          },
          {
            id: 2,
            role: "assistant",
            content: `Saved reply from ${entry.title}.`,
            provider: entry.providers[0] ?? "claude",
            model: "claude-sonnet-5-5",
            route_reason: null,
            tool_calls: [
              {
                summary: "Bash git status",
                ok: null,
                output_preview: null,
                edit: null,
              },
            ],
            thinking: null,
            changed_files: [],
            status: "answered",
            usage: null,
            attachments: [],
          },
        ],
      };
      emitChat({ kind: "state", state: withBackground() });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatCancel: () => {
      calls.push({ command: "chatCancel" });
      currentChat = { ...currentChat, busy: false, pending_permission: null };
      runNextQueued();
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatSetWorkspace: (path) => {
      calls.push({ command: "chatSetWorkspace" });
      currentChat = {
        ...currentChat,
        workspace: path,
        messages: [],
        notes: [],
        active_route: null,
      };
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatSetMode: (mode) => {
      calls.push({ command: "chatSetMode" });
      currentChat = { ...currentChat, mode };
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatSetPin: (pin) => {
      calls.push({ command: "chatSetPin" });
      currentChat = { ...currentChat, pin };
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatSetOrchestrate: (on) => {
      calls.push({ command: "chatSetOrchestrate" });
      currentChat = { ...currentChat, orchestrate: on };
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatAnswerPermission: () => {
      calls.push({ command: "chatAnswerPermission" });
      currentChat = { ...currentChat, pending_permission: null };
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: null });
    },
    chatNewSession: () => {
      calls.push({ command: "chatNewSession" });
      makeWay();
      currentChat = {
        ...currentChat,
        title: null,
        session_path: null,
        messages: [],
        notes: [],
        streaming_text: "",
        streaming_thinking: "",
        streaming_tools: [],
        active_route: null,
        pending_permission: null,
      };
      emitChat({ kind: "state", state: withBackground() });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatShow: (chatId) => {
      calls.push({ command: "chatShow" });
      const shown = backgroundChats.find((c) => c.chat_id === chatId);
      if (shown === undefined) {
        return Promise.resolve({
          status: "error",
          error: { code: "invalid_argument" },
        });
      }
      backgroundChats = backgroundChats.filter((c) => c !== shown);
      if (currentChat.busy) backgroundChats = [...backgroundChats, currentChat];
      currentChat = shown;
      emitChat({ kind: "state", state: withBackground() });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatListDirs: (path) => {
      calls.push({ command: "chatListDirs" });
      const base = path ?? currentChat.workspace;
      return Promise.resolve({
        status: "ok",
        value: {
          current: base,
          parent: base === "/" ? null : "/workspace",
          dirs: [`${base}/crates`, `${base}/dashboard`, `${base}/docs`],
        },
      });
    },
    chatUnqueue: (id) => {
      calls.push({ command: "chatUnqueue" });
      if (!currentChat.queued.some((m) => m.id === id)) {
        return Promise.resolve({
          status: "error",
          error: { code: "invalid_argument" },
        });
      }
      currentChat = {
        ...currentChat,
        queued: currentChat.queued.filter((m) => m.id !== id),
      };
      emitChat({ kind: "state", state: currentChat });
      return Promise.resolve({ status: "ok", value: currentChat });
    },
    chatMarkSession: (path, mark) => {
      calls.push({ command: "chatMarkSession" });
      const entry = savedChats.find((e) => e.path === path);
      if (entry === undefined) {
        return Promise.resolve({
          status: "refused",
          reason: "That session is not saved yet.",
        });
      }
      const tags = new Set(entry.tags);
      if (mark.kind === "tag") tags.add(mark.tag);
      if (mark.kind === "untag") tags.delete(mark.tag);
      const next: ChatHistoryEntry = {
        ...entry,
        pinned: mark.kind === "pin" ? mark.on : entry.pinned,
        archived: mark.kind === "archive" ? mark.on : entry.archived,
        tags: [...tags].sort(),
      };
      savedChats = savedChats.map((e) => (e.path === path ? next : e));
      return Promise.resolve({ status: "ok", value: next });
    },
    appQuit: () => {
      calls.push({ command: "appQuit" });
      return Promise.resolve({ status: "ok", value: null });
    },
    appOpenUrl: (url) => {
      calls.push({ command: "appOpenUrl", url });
      return Promise.resolve({ status: "ok", value: null });
    },
    onQuitRequested: (cb) => {
      quitListeners.add(cb);
      return Promise.resolve(() => {
        quitListeners.delete(cb);
      });
    },
    onChatEvent: (cb) => {
      chatEvents.add(cb);
      return Promise.resolve(() => {
        chatEvents.delete(cb);
      });
    },

    push: (snapshot) => {
      currentSnapshot = snapshot;
      snapshots.forEach((cb) => {
        cb(snapshot);
      });
    },
    pushChat: (event) => {
      if (event.kind === "state") currentChat = event.state;
      emitChat(event);
    },
    requestQuit: () => {
      quitListeners.forEach((cb) => {
        cb();
      });
    },
    navigate: (route) => {
      routes.forEach((cb) => {
        cb(route);
      });
    },
    calls,
  };
}
