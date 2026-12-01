import { describe, expect, it } from "vitest";
import { parsePinKey, pinKey } from "./controls";
import { routeRow } from "./route";
import { askedBefore } from "./session";
import { fixtures } from "../ipc/fixtures";
import { chatScenarios, withChatScenario } from "../ipc/chat-fixtures";

describe("composer controls", () => {
  it("round-trips the pin through its key", () => {
    for (const key of [
      "auto",
      "provider:codex",
      "model:claude:claude-opus-5-5",
    ]) {
      expect(pinKey(parsePinKey(key))).toBe(key);
    }
    expect(parsePinKey("provider:nope")).toEqual({ kind: "auto" });
    expect(parsePinKey("model:claude:")).toEqual({ kind: "auto" });
  });

  it("writes the Route row from the router's note", () => {
    expect(
      routeRow(
        "claude",
        "claude-sonnet-5-5",
        "task: feature (0.88) -> claude claude-sonnet-5-5",
      ),
    ).toEqual({
      detail: "Claude · Sonnet 5.5",
      meta: "feature task · 88% sure",
    });
    expect(routeRow("codex", null, "orchestration")).toEqual({
      detail: "Codex",
      meta: "orchestration",
    });
    expect(routeRow(null, null, null)).toBeNull();
  });
});

describe("mock chat states", () => {
  it("lays every state over a fixture and finds the prompt each reply answers", () => {
    for (const name of chatScenarios) {
      const laid = withChatScenario(fixtures.mixed, name, 0);
      const messages = laid.script.chat.messages;
      const last = messages.at(-1);
      if (last?.role === "assistant") {
        expect(askedBefore(messages, messages.length - 1)?.role).toBe("user");
      }
    }
    expect(
      withChatScenario(fixtures.mixed, "loading").script.holdChatState,
    ).toBe(true);
    expect(askedBefore([], 3)).toBeNull();
  });
});
