import type { Outcome } from "../ipc/bindings/Outcome";
import type { ChatDirListing } from "../ipc/chat-bindings/ChatDirListing";
import type { ChatEvent } from "../ipc/chat-bindings/ChatEvent";
import type { ChatHistoryEntry } from "../ipc/chat-bindings/ChatHistoryEntry";
import type { ChatHistoryPage } from "../ipc/chat-bindings/ChatHistoryPage";
import type { ChatMode } from "../ipc/chat-bindings/ChatMode";
import type { ChatPermissionReply } from "../ipc/chat-bindings/ChatPermissionReply";
import type { ChatPin } from "../ipc/chat-bindings/ChatPin";
import type { ChatSessionMark } from "../ipc/chat-bindings/ChatSessionMark";
import type { ChatSessionState } from "../ipc/chat-bindings/ChatSessionState";
import type { WorkspaceOutcome } from "../ipc/chat-bindings/WorkspaceOutcome";
import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";
import type { IpcClient } from "../ipc/client";
import { announce } from "./announce.svelte";

const emptyState: ChatSessionState = {
  workspace: "",
  mode: "auto",
  pin: { kind: "auto" },
  routing_enabled: true,
  orchestrate: true,
  settings_pending: false,
  jev_key_present: false,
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
  providers: [],
  models: [],
  chat_id: 0,
  background: [],
};

let state = $state<ChatSessionState>(emptyState);
let loaded = $state(false);
// The unsent prompt outlives the Chat screen, so leaving the tab (or Esc) never loses it.
let draft = $state("");
let client: IpcClient | null = null;
// Saved sessions (desktop and terminal), newest first, as many pages as have been loaded;
// refreshed when the open one is saved, renamed or replaced.
const HISTORY_PAGE = 50;
let history = $state<ChatHistoryEntry[]>([]);
let historyNext = $state<string | null>(null);
let historyLoaded = $state(false);
let historyLoading = false;
// Archived sessions, listed on their own (one page, newest first).
let archived = $state<ChatHistoryEntry[]>([]);
// The shell asked to quit while a turn runs; the Chat screen confirms.
let quitRequested = $state(false);
// Called each time a running turn ends (the queue sends its next message then).
let turnEndListeners: (() => void)[] = [];

/** True when `next` is the same chat as the one shown (not another brought to the front). */
function sameChat(next: ChatSessionState): boolean {
  return next.chat_id === state.chat_id;
}

/** How many chats behind the front still work; when it drops, one saved its turn. */
function working(s: ChatSessionState): number {
  return s.background.filter((b) => b.busy).length;
}

/** Takes a new state; a turn that was running and is not any more has ended (a switch to
 *  another chat, the running one carrying on behind, is not an end). */
function adopt(next: ChatSessionState): void {
  const ended = sameChat(next) && state.busy && !next.busy;
  state = next;
  if (ended) {
    for (const listener of turnEndListeners) listener();
  }
}

/** Reloads the history from the start, as far as was loaded (at least one page). */
async function refreshHistory(): Promise<void> {
  const ipc = client;
  if (ipc === null) return;
  // As many as are loaded, so a refresh never cuts a scrolled list back (UI-07).
  const want = Math.max(HISTORY_PAGE, history.length);
  const result = await ipc.chatHistory(null, null, want);
  if (result.status === "ok") {
    history = result.value.entries;
    historyNext = result.value.next_cursor;
    historyLoaded = true;
  }
  const old = await ipc.chatHistory(null, null, HISTORY_PAGE, true);
  if (old.status === "ok") archived = old.value.entries;
}

/** Loads the next page of the history onto the end. */
async function loadMoreHistory(): Promise<void> {
  const ipc = client;
  if (ipc === null || historyNext === null || historyLoading) return;
  historyLoading = true;
  const result = await ipc.chatHistory(null, historyNext, HISTORY_PAGE);
  historyLoading = false;
  if (result.status === "ok") {
    const seen = new Set(history.map((e) => e.path));
    history = [
      ...history,
      ...result.value.entries.filter((e) => !seen.has(e.path)),
    ];
    historyNext = result.value.next_cursor;
  }
}

/** The summaries that carry the result or the edit diff of the tool row before them. */
const TOOL_RESULT = "Tool result";
const TOOL_EDIT = "Tool edit";

/** Folds one tool event into the list, the same way the Rust service does. */
export function mergeTool(
  tools: readonly ChatToolCall[],
  tool: ChatToolCall,
): ChatToolCall[] {
  const last = tools[tools.length - 1];
  if (tool.summary === TOOL_RESULT && last !== undefined) {
    return [
      ...tools.slice(0, -1),
      { ...last, ok: tool.ok, output_preview: tool.output_preview },
    ];
  }
  if (tool.summary === TOOL_EDIT) {
    if (last !== undefined) {
      return [...tools.slice(0, -1), { ...last, edit: tool.edit }];
    }
    return [
      { ...tool, summary: tool.edit ? `Edit ${tool.edit.path}` : "Edit" },
    ];
  }
  return [...tools, tool];
}

function applyEvent(event: ChatEvent): void {
  switch (event.kind) {
    case "state": {
      const before = state;
      const ended = sameChat(event.state) && before.busy && !event.state.busy;
      adopt(event.state);
      if (
        ended ||
        before.session_path !== event.state.session_path ||
        before.title !== event.state.title ||
        working(event.state) < working(before)
      ) {
        void refreshHistory();
      }
      loaded = true;
      if (ended) {
        const last = event.state.messages[event.state.messages.length - 1];
        if (last?.role === "assistant") {
          announce.say(
            last.status === "cancelled"
              ? "Turn stopped"
              : last.status === "answered"
                ? "Reply ready"
                : "Turn ended",
          );
        }
      }
      return;
    }
    case "text_delta":
      state = { ...state, streaming_text: state.streaming_text + event.text };
      return;
    case "thinking_delta":
      state = {
        ...state,
        streaming_thinking: state.streaming_thinking + event.text,
      };
      return;
    case "route_chosen":
      state = { ...state, active_route: event.route };
      return;
    case "tool_activity":
      state = {
        ...state,
        streaming_tools: mergeTool(state.streaming_tools, event.tool),
      };
      return;
    case "note":
      state = { ...state, notes: [...state.notes, event.line] };
      return;
    case "permission_requested":
      state = { ...state, pending_permission: event.prompt };
      announce.say(`Approval requested for ${event.prompt.tool}`);
      return;
    case "permission_cleared":
      if (state.pending_permission?.request_id === event.request_id) {
        state = { ...state, pending_permission: null };
      }
      return;
    case "elicitation_requested":
      state = { ...state, pending_elicitation: event.prompt };
      announce.say(`Question from ${event.prompt.server}`);
      return;
    case "elicitation_cleared":
      if (state.pending_elicitation?.request_id === event.request_id) {
        const next: ChatSessionState = { ...state };
        delete next.pending_elicitation;
        state = next;
      }
      return;
  }
}

/** Subscribes to live chat events and fetches the initial coding-agent state. */
export async function initChat(ipc: IpcClient): Promise<() => void> {
  client = ipc;
  loaded = false;
  state = emptyState;
  let active = true;
  const unsubscribe = await ipc.onChatEvent((event) => {
    if (active) applyEvent(event);
  });
  const unsubscribeQuit = await ipc.onQuitRequested(() => {
    if (active) quitRequested = true;
  });
  const result = await ipc.chatGetState();
  if (result.status === "ok") {
    state = result.value;
    loaded = true;
  }
  await refreshHistory();
  return () => {
    active = false;
    unsubscribe();
    unsubscribeQuit();
  };
}

export const chat = {
  get state(): ChatSessionState {
    return state;
  },
  get loaded(): boolean {
    return loaded;
  },
  /** Every saved session, newest first. */
  get history(): readonly ChatHistoryEntry[] {
    return history;
  },
  get historyLoaded(): boolean {
    return historyLoaded;
  },
  /** Archived sessions (left out of `history`). */
  get archived(): readonly ChatHistoryEntry[] {
    return archived;
  },
  /** Pins, archives or tags a saved session; the lists reload to show it. */
  async markSession(
    path: string,
    mark: ChatSessionMark,
  ): Promise<WorkspaceOutcome<ChatHistoryEntry>> {
    if (client === null) return { status: "refused", reason: "Not connected." };
    const result = await client.chatMarkSession(path, mark);
    if (result.status === "ok") await refreshHistory();
    return result;
  },
  /** Takes a queued message out before it runs. */
  async unqueue(id: number): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatUnqueue(id);
    if (result.status === "ok") adopt(result.value);
    return result;
  },
  /** The shell asked to quit while a turn runs. */
  get quitRequested(): boolean {
    return quitRequested;
  },
  /** Keeps running: the quit is called off. */
  cancelQuit(): void {
    quitRequested = false;
  },
  /** "Stop and quit": stops the turn (what streamed is kept) and quits. */
  async quit(): Promise<Outcome<null>> {
    quitRequested = false;
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    return client.appQuit();
  },
  /** Opens a web link from the chat in the person's browser; whether it did. */
  async openLink(url: string): Promise<boolean> {
    if (client === null) return false;
    const result = await client.appOpenUrl(url);
    return result.status === "ok";
  },
  /** Whether there are older sessions to load. */
  get historyHasMore(): boolean {
    return historyNext !== null;
  },
  refreshHistory,
  loadMoreHistory,
  /** Calls `listener` each time a running turn ends; returns the function that stops it. */
  onTurnEnd(listener: () => void): () => void {
    turnEndListeners = [...turnEndListeners, listener];
    return () => {
      turnEndListeners = turnEndListeners.filter((l) => l !== listener);
    };
  },
  /** One page of the saved sessions whose words match `query`, best match first. */
  async searchHistory(
    query: string,
    cursor: string | null = null,
  ): Promise<ChatHistoryPage | null> {
    if (client === null) return null;
    const result = await client.chatHistory(query, cursor, HISTORY_PAGE);
    return result.status === "ok" ? result.value : null;
  },
  /** Brings back a chat left while its turn ran, with what it did meanwhile. */
  async show(chatId: number): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatShow(chatId);
    if (result.status === "ok") {
      state = result.value;
      announce.say(`Back to ${result.value.title ?? "the working chat"}`);
      // The list catches up behind: the chat is shown without waiting on it.
      void refreshHistory();
    }
    return result;
  },
  /** Opens a saved session and carries on from it. */
  async open(path: string): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatOpen(path);
    if (result.status === "ok") {
      state = result.value;
      announce.say(`Opened ${result.value.title ?? "session"}`);
      // The list catches up behind: the session is shown without waiting on it.
      void refreshHistory();
    }
    return result;
  },
  get draft(): string {
    return draft;
  },
  set draft(value: string) {
    draft = value;
  },
  async send(
    prompt: string,
    attachments: readonly string[] = [],
  ): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatSend(prompt, attachments);
    if (result.status === "ok") {
      adopt(result.value);
      loaded = true;
    }
    return result;
  },
  async cancel(): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatCancel();
    if (result.status === "ok") adopt(result.value);
    return result;
  },
  async setWorkspace(path: string): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatSetWorkspace(path);
    if (result.status === "ok") {
      state = result.value;
      announce.say("Workspace changed");
    }
    return result;
  },
  async setMode(mode: ChatMode): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatSetMode(mode);
    if (result.status === "ok") state = result.value;
    return result;
  },
  async setPin(pin: ChatPin): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatSetPin(pin);
    if (result.status === "ok") state = result.value;
    return result;
  },
  async setOrchestrate(on: boolean): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatSetOrchestrate(on);
    if (result.status === "ok") state = result.value;
    return result;
  },
  async answerPermission(reply: ChatPermissionReply): Promise<Outcome<null>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatAnswerPermission(reply);
    if (result.status === "ok") {
      state = { ...state, pending_permission: null };
    }
    return result;
  },
  async newSession(): Promise<Outcome<ChatSessionState>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    const result = await client.chatNewSession();
    if (result.status === "ok") {
      state = result.value;
      announce.say("New conversation started");
      await refreshHistory();
    }
    return result;
  },
  async listDirs(path: string | null): Promise<Outcome<ChatDirListing>> {
    if (client === null)
      return { status: "error", error: { code: "internal" } };
    return client.chatListDirs(path);
  },
};
