import { describe, expect, it } from "vitest";
import type { ChatPermissionPrompt } from "../ipc/chat-bindings/ChatPermissionPrompt";
import {
  KEY_GRACE_MS,
  initialFocus,
  keyCounts,
  lineCount,
  offersAlways,
  wantsTo,
} from "./approval";

const prompt = (
  blocked: string | null,
  canAlways = true,
): ChatPermissionPrompt => ({
  request_id: "r",
  tool: "Bash",
  summary: "ls",
  blocked_path: blocked,
  can_always: canAlways,
  always_label: null,
  edit: null,
});

describe("approval focus safety", () => {
  it("ignores keys in the first quarter second", () => {
    expect(keyCounts(1000, 1000 + KEY_GRACE_MS - 1)).toBe(false);
    expect(keyCounts(1000, 1000 + KEY_GRACE_MS)).toBe(true);
  });

  it("starts on Deny and drops Always allow when the call leaves the folder", () => {
    expect(initialFocus(prompt(null))).toBe("heading");
    expect(initialFocus(prompt("/etc"))).toBe("deny");
    expect(offersAlways(prompt(null))).toBe(true);
    expect(offersAlways(prompt("/etc"))).toBe(false);
    expect(offersAlways(prompt(null, false))).toBe(false);
  });

  it("says what the agent wants in words", () => {
    expect(wantsTo("Bash")).toBe("run a command");
    expect(wantsTo("Edit")).toBe("edit a file");
    expect(wantsTo("Write")).toBe("write a file");
    expect(wantsTo("WebFetch")).toBe("fetch a page");
    expect(wantsTo("mcp__x__thing")).toBe("use mcp__x__thing");
    expect(lineCount("a\nb\nc")).toBe(3);
  });
});
