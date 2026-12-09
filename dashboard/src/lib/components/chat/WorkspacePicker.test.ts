import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { tick } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { closeTopmost } from "../../escape";
import { fixtures } from "../../ipc/fixtures";
import { createMockClient } from "../../ipc/mock";
import { chat, initChat } from "../../stores/chat.svelte";
import { stubPopover } from "../../test-support";
import WorkspacePicker from "./WorkspacePicker.svelte";

afterEach(() => {
  cleanup();
});

/** The picker over the mock chat, opened from a button standing in for Change. */
async function opened(): Promise<{
  opener: HTMLButtonElement;
  closed: () => void;
  fallback: () => void;
  stop: () => void;
}> {
  stubPopover();
  const stop = await initChat(createMockClient(fixtures.mixed));
  const fallback = vi.fn();
  const opener = document.createElement("button");
  document.body.append(opener);
  const closed = vi.fn();
  const view = render(WorkspacePicker, {
    props: { opener, onclose: closed, onfallbackfocus: fallback },
  });
  closed.mockImplementation(() => {
    void view.rerender({
      opener: null,
      onclose: closed,
      onfallbackfocus: fallback,
    });
  });
  await waitFor(() => {
    expect(screen.getByRole("button", { name: "docs/" })).toBeTruthy();
  });
  return { opener, closed, fallback, stop };
}

describe("WorkspacePicker", () => {
  it("opens at the chat's folder, walks into a subfolder and up again", async () => {
    const picker = await opened();
    const path = screen.getByRole("textbox", { name: "Workspace path" });
    expect(path).toHaveProperty("value", chat.state.workspace);
    const start = chat.state.workspace;
    await userEvent.click(screen.getByRole("button", { name: "docs/" }));
    await waitFor(() => {
      expect(path).toHaveProperty("value", `${start}/docs`);
    });
    expect(screen.getByRole("button", { name: /Up one folder/ })).toBeTruthy();
    picker.stop();
  });

  it("uses the typed folder and closes, giving focus back to the button that opened it", async () => {
    const picker = await opened();
    const opener = picker.opener;
    const path = screen.getByRole("textbox", { name: "Workspace path" });
    await userEvent.clear(path);
    await userEvent.type(path, "/workspace/demo");
    await userEvent.click(screen.getByRole("button", { name: "Use folder" }));
    await waitFor(() => {
      expect(chat.state.workspace).toBe("/workspace/demo");
    });
    expect(
      screen.queryByRole("region", { name: "Choose workspace folder" }),
    ).toBeNull();
    await tick();
    expect(document.activeElement).toBe(opener);
    picker.stop();
  });

  it("closes on Esc, and focuses the fallback when the opener is gone", async () => {
    const picker = await opened();
    const opener = picker.opener;
    opener.remove();
    await tick();
    expect(closeTopmost()).toBe(true);
    await waitFor(() => {
      expect(
        screen.queryByRole("region", { name: "Choose workspace folder" }),
      ).toBeNull();
    });
    await waitFor(() => {
      expect(picker.fallback).toHaveBeenCalledOnce();
    });
    picker.stop();
  });
});
