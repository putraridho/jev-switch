import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";
import {
  pastTurns,
  promptLine,
  stepsLabel,
  turnIndexOf,
  turnMeta,
} from "./turns";

function message(over: Partial<ChatMessage>): ChatMessage {
  return {
    id: 1,
    role: "assistant",
    content: "",
    provider: "claude",
    model: null,
    route_reason: null,
    tool_calls: [],
    thinking: null,
    changed_files: [],
    status: "answered",
    usage: null,
    attachments: [],
    ...over,
  };
}

function tool(summary: string): ChatToolCall {
  return { summary, ok: true, output_preview: null, edit: null };
}

describe("past turns", () => {
  const conversation = [
    message({ id: 1, role: "user", content: "pull latest" }),
    message({ id: 2, tool_calls: [tool("Bash git pull")] }),
    message({ id: 3, role: "user", content: "send it" }),
    message({ id: 4, status: "no_route" }),
    message({ id: 5, role: "user", content: "yes\nrun the tests" }),
    message({ id: 6, tool_calls: [tool("Read a.ts"), tool("Bash npm test")] }),
  ];

  it("pairs each reply with the prompt that asked for it, numbered in order", () => {
    const turns = pastTurns(conversation);
    expect(turns.map((t) => [t.number, t.reply.id, t.prompt])).toEqual([
      [1, 2, "pull latest"],
      [2, 6, "yes\nrun the tests"],
    ]);
    expect(turns[1]?.previous?.id).toBe(5);
  });

  it("leaves out a send no provider could take", () => {
    expect(pastTurns(conversation).some((t) => t.reply.id === 4)).toBe(false);
  });

  it("finds a turn by its reply", () => {
    const turns = pastTurns(conversation);
    expect(turnIndexOf(turns, 6)).toBe(1);
    expect(turnIndexOf(turns, 3)).toBe(-1);
  });

  it("gives a reply with no prompt before it an empty prompt", () => {
    expect(pastTurns([message({ id: 9 })])[0]?.prompt).toBe("");
  });

  it("sums a turn up for the dialog", () => {
    const turn = pastTurns(conversation)[1];
    expect(turn).toBeDefined();
    if (!turn) return;
    expect(turnMeta(turn, 2, "42s")).toBe(
      "Turn 2 of 2 · 2 steps · read 1 · ran 1 · 42s",
    );
    const bare = pastTurns([message({ id: 9 })])[0];
    if (!bare) throw new Error("expected a turn");
    expect(turnMeta(bare, 1, null)).toBe("Turn 1 of 1 · No steps");
  });

  it("counts steps in words", () => {
    expect(stepsLabel(0)).toBe("No steps");
    expect(stepsLabel(1)).toBe("1 step");
    expect(stepsLabel(12)).toBe("12 steps");
  });

  it("cuts a prompt to its first line", () => {
    expect(promptLine("\n  yes\nrun the tests")).toBe("yes");
    expect(promptLine("x".repeat(200), 10)).toBe(`${"x".repeat(9)}…`);
    expect(promptLine("")).toBe("");
  });
});
