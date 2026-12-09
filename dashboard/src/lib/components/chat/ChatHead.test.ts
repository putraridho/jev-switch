import { cleanup, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import ChatHead from "./ChatHead.svelte";

afterEach(() => {
  cleanup();
});

/** The head's props, with spies for its two buttons. */
function props(over: { started?: boolean; railHidden?: boolean } = {}): {
  started: boolean;
  unstarted: boolean;
  title: string;
  sub: string;
  railHidden: boolean;
  onsessions: () => void;
  onusage: () => void;
} {
  const started = over.started ?? true;
  return {
    started,
    unstarted: !started,
    title: "Fix the flaky test",
    sub: "Started 09:12 · 3 turns",
    railHidden: over.railHidden ?? false,
    onsessions: vi.fn(),
    onusage: vi.fn(),
  };
}

describe("ChatHead", () => {
  it("names a started session and its meta line, with Sessions and Usage", async () => {
    const p = props();
    render(ChatHead, { props: p });
    expect(
      screen.getByRole("heading", { level: 1, name: "Fix the flaky test" }),
    ).toBeTruthy();
    expect(screen.getByText("Started 09:12 · 3 turns")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Sessions" }));
    await userEvent.click(
      screen.getByRole("button", { name: "Usage and this session" }),
    );
    expect(p.onsessions).toHaveBeenCalledOnce();
    expect(p.onusage).toHaveBeenCalledOnce();
  });

  it("says New session before the first turn, with no heading of its own", () => {
    render(ChatHead, { props: props({ started: false }) });
    expect(screen.getByText("New session")).toBeTruthy();
    expect(screen.queryByRole("heading")).toBeNull();
    expect(screen.getByRole("banner").classList.contains("unstarted")).toBe(
      true,
    );
  });

  it("marks a folded rail so Usage can open it", () => {
    render(ChatHead, { props: props({ railHidden: true }) });
    expect(screen.getByRole("banner").classList.contains("rail-hidden")).toBe(
      true,
    );
  });
});
