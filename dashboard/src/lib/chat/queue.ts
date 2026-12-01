// Messages written while a turn runs (decision 3): the box stays usable, Enter queues, and
// the engine runs the queue in order after the turn (`chat_send` queues while busy,
// `chat_unqueue` takes one back, `ChatSessionState.queued` lists them). The composer talks
// to a `MessageQueue`, so it does not care where the queue lives.

import type { Outcome } from "../ipc/bindings/Outcome";
import type { ChatAttachment } from "../ipc/chat-bindings/ChatAttachment";
import type { ChatQueuedMessage } from "../ipc/chat-bindings/ChatQueuedMessage";
import type { ChatSessionState } from "../ipc/chat-bindings/ChatSessionState";

/** How many messages may wait (the engine's `QUEUE_MAX`). */
export const QUEUE_MAX = 20;

/** What the composer needs from a queue. */
export interface MessageQueue {
  /** Waiting messages, in the order they will run. */
  readonly items: readonly ChatQueuedMessage[];
  /** Queues a message to run after the turn; an error when the queue is full. */
  add(
    prompt: string,
    attachments: readonly ChatAttachment[],
  ): Promise<Outcome<null>>;
  /** Takes a message out before it runs (to edit it or drop it); `null` if it already ran. */
  take(id: number): Promise<ChatQueuedMessage | null>;
}

/** What the engine's queue gives. */
export interface EngineQueuePort {
  queued(): readonly ChatQueuedMessage[];
  /** `chat_send`: the engine queues it when a turn is running. */
  send(
    prompt: string,
    attachments: readonly ChatAttachment[],
  ): Promise<Outcome<ChatSessionState>>;
  /** `chat_unqueue`. */
  unqueue(id: number): Promise<Outcome<ChatSessionState>>;
}

const FULL: Outcome<null> = {
  status: "error",
  error: { code: "invalid_argument" },
};

/** The engine's queue: it runs the messages itself; the UI lists them and takes them back. */
export function createEngineQueue(port: EngineQueuePort): MessageQueue {
  return {
    get items() {
      return port.queued();
    },
    async add(prompt, attachments) {
      if (port.queued().length >= QUEUE_MAX) return FULL;
      const result = await port.send(prompt, attachments);
      return result.status === "ok"
        ? { status: "ok", value: null }
        : { status: "error", error: result.error };
    },
    async take(id) {
      const taken = port.queued().find((m) => m.id === id) ?? null;
      if (taken === null) return null;
      const result = await port.unqueue(id);
      return result.status === "ok" ? taken : null;
    },
  };
}
