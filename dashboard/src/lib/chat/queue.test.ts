import { describe, expect, it } from "vitest";
import type { Outcome } from "../ipc/bindings/Outcome";
import type { ChatQueuedMessage } from "../ipc/chat-bindings/ChatQueuedMessage";
import type { ChatSessionState } from "../ipc/chat-bindings/ChatSessionState";
import { fixtures } from "../ipc/fixtures";
import { QUEUE_MAX, createEngineQueue } from "./queue";

function fakeEngine(initial: ChatQueuedMessage[] = []): {
  queued: ChatQueuedMessage[];
  port: Parameters<typeof createEngineQueue>[0];
} {
  const state = { queued: initial };
  const ok = (): Outcome<ChatSessionState> => ({
    status: "ok",
    value: { ...fixtures.mixed.chat, queued: state.queued },
  });
  return {
    get queued() {
      return state.queued;
    },
    port: {
      queued: () => state.queued,
      send: (prompt, attachments) => {
        state.queued = [
          ...state.queued,
          {
            id: state.queued.length + 1,
            prompt,
            attachments: [...attachments],
          },
        ];
        return Promise.resolve(ok());
      },
      unqueue: (id) => {
        if (!state.queued.some((m) => m.id === id))
          return Promise.resolve({
            status: "error",
            error: { code: "invalid_argument" },
          });
        state.queued = state.queued.filter((m) => m.id !== id);
        return Promise.resolve(ok());
      },
    },
  };
}

describe("message queue", () => {
  it("queues through the engine and takes a message back", async () => {
    const engine = fakeEngine();
    const queue = createEngineQueue(engine.port);
    expect((await queue.add("first", [])).status).toBe("ok");
    await queue.add("second", []);
    expect(queue.items.map((m) => m.prompt)).toEqual(["first", "second"]);
    expect((await queue.take(1))?.prompt).toBe("first");
    expect(queue.items.map((m) => m.prompt)).toEqual(["second"]);
    expect(await queue.take(99)).toBeNull();
  });

  it("refuses past the engine's limit", async () => {
    const full: ChatQueuedMessage[] = [...Array(QUEUE_MAX).keys()].map((i) => ({
      id: i + 1,
      prompt: String(i),
      attachments: [],
    }));
    const queue = createEngineQueue(fakeEngine(full).port);
    expect((await queue.add("one more", [])).status).toBe("error");
  });
});
