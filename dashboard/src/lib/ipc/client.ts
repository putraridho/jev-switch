// The IPC seam (docs/dashboard/DESIGN.md 7.3, 10). Components and stores import ONLY this
// interface, never `@tauri-apps/api`. Every type is generated from Rust; nothing here is
// hand-typed twice.

import type { Diagnostics } from "./bindings/Diagnostics";
import type { HistoryQuery } from "./bindings/HistoryQuery";
import type { HistorySeries } from "./bindings/HistorySeries";
import type { Outcome } from "./bindings/Outcome";
import type { RefreshTarget } from "./bindings/RefreshTarget";
import type { Route } from "./bindings/Route";
import type { Settings } from "./bindings/Settings";
import type { SettingsPatch } from "./bindings/SettingsPatch";
import type { Snapshot } from "./bindings/Snapshot";
import type { UpdateInfo } from "./bindings/UpdateInfo";
import type { UpdateResult } from "./bindings/UpdateResult";
import type { ChatAttachResult } from "./chat-bindings/ChatAttachResult";
import type { ChatHistoryEntry } from "./chat-bindings/ChatHistoryEntry";
import type { ChatHistoryPage } from "./chat-bindings/ChatHistoryPage";
import type { ChatSessionMark } from "./chat-bindings/ChatSessionMark";
import type { WorkspaceOutcome } from "./chat-bindings/WorkspaceOutcome";
import type { ChatDirListing } from "./chat-bindings/ChatDirListing";
import type { ChatEvent } from "./chat-bindings/ChatEvent";
import type { ChatMode } from "./chat-bindings/ChatMode";
import type { ChatPermissionReply } from "./chat-bindings/ChatPermissionReply";
import type { ChatPin } from "./chat-bindings/ChatPin";
import type { ChatSessionState } from "./chat-bindings/ChatSessionState";
import type { WorkspaceClient } from "../workspace/client";

/** The usage, coding-agent chat and workspace (MCP, skills, permissions) commands and
    events. Every command resolves with `Outcome` (workspace changes with `WorkspaceOutcome`). */
export interface IpcClient extends WorkspaceClient {
  getSnapshot(): Promise<Outcome<Snapshot>>;
  refresh(target: RefreshTarget): Promise<Outcome<null>>;
  getHistory(query: HistoryQuery): Promise<Outcome<HistorySeries>>;
  getSettings(): Promise<Outcome<Settings>>;
  updateSettings(patch: SettingsPatch): Promise<Outcome<Settings>>;
  getDiagnostics(): Promise<Outcome<Diagnostics>>;
  checkUpdate(): Promise<Outcome<UpdateInfo>>;
  installUpdate(): Promise<Outcome<UpdateResult>>;
  onUpdateAvailable(cb: (info: UpdateInfo) => void): Promise<() => void>;
  onSnapshot(cb: (s: Snapshot) => void): Promise<() => void>;
  onNavigate(cb: (r: Route) => void): Promise<() => void>;

  chatGetState(): Promise<Outcome<ChatSessionState>>;
  /** Sends `prompt` with the attachments at `attachments` (paths from the attach commands). */
  chatSend(
    prompt: string,
    attachments: readonly string[],
  ): Promise<Outcome<ChatSessionState>>;
  /** Keeps a dropped, picked or pasted file (`data` in base64) as an attachment. */
  chatAttachData(
    name: string,
    data: string,
  ): Promise<Outcome<ChatAttachResult>>;
  /** One page of the saved chat sessions of every folder: newest first (pinned ones on the
      first page), or with `query`, the sessions whose words (title, prompts, replies, tools)
      match it, best match first. `cursor` is the previous page's `next_cursor`. With
      `archived`, the archived sessions instead (newest first, one page). */
  chatHistory(
    query: string | null,
    cursor: string | null,
    limit: number,
    archived?: boolean,
  ): Promise<Outcome<ChatHistoryPage>>;
  /** Takes a queued message out before it runs (to edit it or drop it). */
  chatUnqueue(id: number): Promise<Outcome<ChatSessionState>>;
  /** Brings back a chat left while its turn ran (one of the state's `background`). */
  chatShow(chatId: number): Promise<Outcome<ChatSessionState>>;
  /** Pins, archives or tags a saved session (shared with the terminal's `/sessions`). */
  chatMarkSession(
    path: string,
    mark: ChatSessionMark,
  ): Promise<WorkspaceOutcome<ChatHistoryEntry>>;
  /** "Stop and quit": stops a running turn (what streamed is kept) and quits the app. */
  appQuit(): Promise<Outcome<null>>;
  /** Opens a web link (http or https only) in the person's browser. */
  appOpenUrl(url: string): Promise<Outcome<null>>;
  /** The shell asks to quit while a turn runs: the UI confirms, then calls `appQuit`. */
  onQuitRequested(cb: () => void): Promise<() => void>;
  /** Opens a saved session from the history and carries on from it. */
  chatOpen(path: string): Promise<Outcome<ChatSessionState>>;
  /** Keeps long pasted text as an attachment. */
  chatAttachText(text: string): Promise<Outcome<ChatAttachResult>>;
  chatCancel(): Promise<Outcome<ChatSessionState>>;
  chatSetWorkspace(path: string): Promise<Outcome<ChatSessionState>>;
  chatSetMode(mode: ChatMode): Promise<Outcome<ChatSessionState>>;
  chatSetPin(pin: ChatPin): Promise<Outcome<ChatSessionState>>;
  chatSetOrchestrate(on: boolean): Promise<Outcome<ChatSessionState>>;
  chatAnswerPermission(reply: ChatPermissionReply): Promise<Outcome<null>>;
  chatNewSession(): Promise<Outcome<ChatSessionState>>;
  chatListDirs(path: string | null): Promise<Outcome<ChatDirListing>>;
  onChatEvent(cb: (e: ChatEvent) => void): Promise<() => void>;
}
