import { cleanup, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChatMessage } from "../../ipc/chat-bindings/ChatMessage";
import { pastTurns } from "../../chat/turns";
import TurnClose from "./TurnClose.svelte";
import TurnsDialog from "./TurnsDialog.svelte";

afterEach(() => {
  cleanup();
});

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

const step = (summary: string): ChatMessage["tool_calls"][number] => ({
  summary,
  ok: true,
  output_preview: null,
  edit: null,
});

const turns = pastTurns([
  message({ id: 1, role: "user", content: "pull latest" }),
  message({ id: 2, tool_calls: [step("Bash git pull")] }),
  message({ id: 3, role: "user", content: "run the tests" }),
  message({ id: 4, tool_calls: [step("Read a.ts"), step("Bash npm test")] }),
  message({ id: 5, role: "user", content: "thanks" }),
  message({ id: 6 }),
]);

function open(start: number, onclose = vi.fn()): void {
  render(TurnsDialog, {
    props: {
      turns,
      start,
      worked: () => "42s",
      who: () => "Claude",
      onclose,
    },
  });
}

describe("TurnsDialog", () => {
  it("opens at the turn asked for, with its prompt, who answered and its map", () => {
    open(1);
    expect(screen.getByRole("heading", { name: "Turn 2" })).toBeTruthy();
    expect(
      screen.getByText("Turn 2 of 3 · 2 steps · read 1 · ran 1 · 42s"),
    ).toBeTruthy();
    expect(screen.getByText("run the tests")).toBeTruthy();
    expect(screen.getByText("Claude")).toBeTruthy();
  });

  it("walks to earlier and later turns, stopping at the ends", async () => {
    open(1);
    await userEvent.click(screen.getByRole("button", { name: "‹ Earlier" }));
    expect(screen.getByRole("heading", { name: "Turn 1" })).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: "‹ Earlier" })
        .hasAttribute("disabled"),
    ).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: "Later ›" }));
    await userEvent.click(screen.getByRole("button", { name: "Later ›" }));
    expect(screen.getByRole("heading", { name: "Turn 3" })).toBeTruthy();
    expect(
      screen.getByText("This turn answered without taking any steps."),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Later ›" }).hasAttribute("disabled"),
    ).toBe(true);
  });

  it("moves between turns with [ and ]", async () => {
    open(2);
    await userEvent.keyboard("[[");
    expect(screen.getByRole("heading", { name: "Turn 2" })).toBeTruthy();
    await userEvent.keyboard("]");
    expect(screen.getByRole("heading", { name: "Turn 3" })).toBeTruthy();
  });

  it("closes from Close", async () => {
    const onclose = vi.fn();
    open(0, onclose);
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onclose).toHaveBeenCalledOnce();
  });
});

describe("TurnClose steps link", () => {
  it("offers a finished turn's steps as a link that opens its map", async () => {
    const onopensteps = vi.fn();
    render(TurnClose, {
      props: {
        parts: ["Worked for 42s"],
        thoughts: [],
        steps: 12,
        onopensteps,
      },
    });
    await userEvent.click(screen.getByRole("button", { name: "12 steps" }));
    expect(onopensteps).toHaveBeenCalledOnce();
  });

  it("shows no link for a turn without steps", () => {
    render(TurnClose, {
      props: {
        parts: ["Worked for 42s"],
        thoughts: [],
        steps: 0,
        onopensteps: vi.fn(),
      },
    });
    expect(screen.queryByRole("button")).toBeNull();
  });
});
