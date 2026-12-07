// The composer's controls: the permission modes and the model pin, as the popover and the
// sheet both write them.

import type { ProviderKey } from "../ipc/bindings/ProviderKey";
import type { ChatCatalogModel } from "../ipc/chat-bindings/ChatCatalogModel";
import type { ChatMode } from "../ipc/chat-bindings/ChatMode";
import type { ChatPin } from "../ipc/chat-bindings/ChatPin";

/** The four permission modes, with what each does. */
export const modes: readonly { value: ChatMode; name: string; help: string }[] =
  [
    { value: "ask", name: "Ask", help: "Asks before edits and commands" },
    { value: "edit", name: "Edit", help: "Edits apply, commands ask" },
    { value: "plan", name: "Plan", help: "Read only" },
    { value: "auto", name: "Auto", help: "Runs unattended" },
  ];

/** Providers a turn can be pinned to, in the picker's order. */
export const pinProviders: readonly ProviderKey[] = [
  "claude",
  "codex",
  "antigravity",
  "deepseek",
  "grok",
];

/** The pin as one string: "auto", "provider:codex", "model:claude:claude-opus-5-5". */
export function pinKey(pin: ChatPin): string {
  if (pin.kind === "auto") return "auto";
  if (pin.kind === "provider") return `provider:${pin.provider}`;
  return `model:${pin.provider}:${pin.model}`;
}

/** The pin a `pinKey` string names; anything unknown is Auto. */
export function parsePinKey(value: string): ChatPin {
  if (value.startsWith("provider:")) {
    const name = value.slice("provider:".length);
    const provider = pinProviders.find((k) => k === name);
    if (provider !== undefined) return { kind: "provider", provider };
  }
  if (value.startsWith("model:")) {
    const rest = value.slice("model:".length);
    const colon = rest.indexOf(":");
    if (colon > 0) {
      const provider = pinProviders.find((k) => k === rest.slice(0, colon));
      const model = rest.slice(colon + 1);
      if (provider !== undefined && model.length > 0) {
        return { kind: "model", provider, model };
      }
    }
  }
  return { kind: "auto" };
}

/** One provider's pinnable models from the catalog, in the catalog's order. */
export function modelsOf(
  models: readonly ChatCatalogModel[],
  provider: ProviderKey,
): string[] {
  return models.filter((m) => m.provider === provider).map((m) => m.id);
}

/** Where an arrow key moves focus in a list of choices (a radio group): Down/Right and
 * Up/Left step and wrap, Home and End jump. `null` for any other key or an empty list. */
export function stepChoice(
  count: number,
  at: number,
  key: string,
): number | null {
  if (count === 0) return null;
  switch (key) {
    case "ArrowDown":
    case "ArrowRight":
      return at < 0 ? 0 : (at + 1) % count;
    case "ArrowUp":
    case "ArrowLeft":
      return at < 0 ? count - 1 : (at - 1 + count) % count;
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}
