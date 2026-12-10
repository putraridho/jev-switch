// The finished turns of a conversation, for opening any of them again after it has ended
// (the turns dialog): each reply with what it was asked and the steps it took. Pure.

import type { ChatMessage } from "../ipc/chat-bindings/ChatMessage";
import { groupSteps, stepCounts } from "./steps";

/** One finished turn: the reply, the prompt before it, and where it sits in the session. */
export type PastTurn = {
  /** 1-based, counting only turns that reached a provider. */
  number: number;
  reply: ChatMessage;
  /** The message that asked for it ("" when there is none, as after a rewind). */
  prompt: string;
  /** The message before the reply, for how long the turn worked. */
  previous: ChatMessage | undefined;
};

/** The turns of `messages` in order. A send no provider could take did no work: left out. */
export function pastTurns(messages: readonly ChatMessage[]): PastTurn[] {
  const out: PastTurn[] = [];
  let prompt = "";
  messages.forEach((m, i) => {
    if (m.role === "user") {
      prompt = m.content.trim();
      return;
    }
    if (m.status === "no_route") return;
    out.push({
      number: out.length + 1,
      reply: m,
      prompt,
      previous: messages[i - 1],
    });
    prompt = "";
  });
  return out;
}

/** The index in `turns` of the turn whose reply is message `id`, or -1. */
export function turnIndexOf(turns: readonly PastTurn[], id: number): number {
  return turns.findIndex((t) => t.reply.id === id);
}

/** "12 steps", "1 step" or "No steps". */
export function stepsLabel(count: number): string {
  if (count === 0) return "No steps";
  return `${String(count)} step${count === 1 ? "" : "s"}`;
}

/** The dialog's quiet line: "Turn 3 of 8 · 12 steps · read 4 · ran 8 · 42s". */
export function turnMeta(
  turn: PastTurn,
  total: number,
  worked: string | null,
): string {
  const tools = turn.reply.tool_calls;
  return [
    `Turn ${String(turn.number)} of ${String(total)}`,
    stepsLabel(tools.length),
    stepCounts(groupSteps(tools, false)),
    worked ?? "",
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The prompt cut to one short line for the dialog ("" stays ""). */
export function promptLine(prompt: string, max = 140): string {
  const line = prompt.split("\n").find((l) => l.trim().length > 0) ?? "";
  const text = line.trim();
  return text.length > max ? `${text.slice(0, max - 1).trimEnd()}…` : text;
}
