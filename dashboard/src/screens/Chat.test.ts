import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import type { ChatHistoryEntry } from "../lib/ipc/chat-bindings/ChatHistoryEntry";
import { fixtures } from "../lib/ipc/fixtures";
import { createMockClient } from "../lib/ipc/mock";
import { closeTopmost } from "../lib/escape";
import { tray } from "../lib/stores/attachments.svelte";
import { chat, initChat } from "../lib/stores/chat.svelte";
import Chat from "./Chat.svelte";

afterEach(() => {
  cleanup();
  tray.clearAll();
  chat.draft = "";
});

describe("Chat screen", () => {
  it("renders controls, opens the folder picker, sends a prompt, and handles permissions", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);

    expect(
      screen.getByRole("heading", { name: "What should we work on?" }),
    ).toBeTruthy();

    // Open folder picker and select another folder.
    await userEvent.click(screen.getByRole("button", { name: /Folder:/ }));
    expect(
      screen.getByRole("region", { name: "Choose workspace folder" }),
    ).toBeTruthy();
    const pathInput = screen.getByRole("textbox", { name: "Workspace path" });
    await userEvent.clear(pathInput);
    await userEvent.type(pathInput, "/workspace/demo");
    await userEvent.click(screen.getByRole("button", { name: "Use folder" }));
    expect(screen.getByRole("button", { name: "Folder: demo" })).toBeTruthy();

    // Send a prompt.
    const box = screen.getByRole("textbox", { name: "Prompt" });
    await userEvent.type(box, "Check status");
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(screen.getAllByText("Check status").length).toBeGreaterThan(0);
    // The session is named after its first prompt.
    expect(screen.getByRole("heading", { name: "Check status" })).toBeTruthy();
    expect(screen.getByText(/Mock reply in \/workspace\/demo/)).toBeTruthy();

    // Simulate a tool permission request and approve it.
    client.pushChat({
      kind: "permission_requested",
      prompt: {
        request_id: "perm_9",
        tool: "Bash",
        summary: "git status",
        blocked_path: null,
        can_always: true,
        always_label: "Bash(git status:*)",
      },
    });
    const approval = await screen.findByRole("alertdialog", {
      name: "Tool approval required",
    });
    expect(approval.textContent).toContain("wants to use Bash");
    expect(approval.textContent).toContain("git status");
    await userEvent.click(screen.getByRole("button", { name: "Allow once" }));
    expect(screen.queryByRole("alertdialog")).toBeNull();

    stop();
  });

  it("closes the folder picker on Esc and keeps an unsent draft across visits", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    const first = render(Chat);
    await userEvent.click(screen.getByRole("button", { name: /Folder:/ }));
    expect(closeTopmost()).toBe(true);
    await Promise.resolve();
    expect(
      screen.queryByRole("region", { name: "Choose workspace folder" }),
    ).toBeNull();
    expect(closeTopmost()).toBe(false);

    await userEvent.type(
      screen.getByRole("textbox", { name: "Prompt" }),
      "half written",
    );
    first.unmount();
    render(Chat);
    const again = screen.getByRole("textbox", { name: "Prompt" });
    if (!(again instanceof HTMLTextAreaElement)) throw new Error("no textarea");
    expect(again.value).toBe("half written");
    chat.draft = "";
    stop();
  });

  it("shows assistant replies as Markdown and the user's text as typed", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    const view = render(Chat);
    await userEvent.type(
      screen.getByRole("textbox", { name: "Prompt" }),
      "**not bold**",
    );
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(screen.getAllByText("**not bold**").length).toBeGreaterThan(0);
    client.pushChat({
      kind: "state",
      state: {
        ...chat.state,
        messages: [
          ...chat.state.messages,
          {
            id: 99,
            role: "assistant",
            content: "Done: **built** `ok`",
            provider: "claude",
            model: "m",
            route_reason: null,
            tool_calls: [],
            thinking: null,
            changed_files: [],
            status: "answered",
            usage: null,
            attachments: [],
          },
        ],
      },
    });
    await Promise.resolve();
    const last = [...view.container.querySelectorAll("article.msg")].at(-1);
    expect(last?.querySelector("strong")?.textContent).toBe("built");
    expect(last?.querySelector("code")?.textContent).toBe("ok");
    stop();
  });

  it("sets the mode from the composer and writes the router's note as a sentence", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);
    const plan = screen.getByRole("button", { name: "Plan" });
    await userEvent.click(plan);
    expect(plan.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText("Read only")).toBeTruthy();

    await userEvent.type(
      screen.getByRole("textbox", { name: "Prompt" }),
      "Explain the router",
    );
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(
      await screen.findByText(/A feature task, so Claude · 88% sure/),
    ).toBeTruthy();
    expect(screen.queryByText(/task: feature \(0\.88\)/)).toBeNull();
    stop();
  });

  it("fills the prompt from a suggestion without sending it", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);
    await userEvent.click(
      screen.getByRole("button", { name: /Run the checks and fix what fails/ }),
    );
    const box = screen.getByRole("textbox", { name: "Prompt" });
    if (!(box instanceof HTMLTextAreaElement)) throw new Error("no textarea");
    expect(box.value).toBe("Run the checks and fix what fails");
    expect(chat.state.messages.length).toBe(0);
    chat.draft = "";
    stop();
  });

  it("attaches picked files, sends them without words and shows them on the message", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    tray.init(client);
    render(Chat);

    const send = screen.getByRole("button", { name: /^Send/ });
    expect(send.hasAttribute("disabled")).toBe(true);
    const input = document.querySelector(".file-input");
    if (!(input instanceof HTMLInputElement)) throw new Error("no file input");
    await userEvent.upload(input, [
      new File(["a { color: red }"], "theme-tokens.css", { type: "text/css" }),
      new File([new Uint8Array([137, 80, 78, 71])], "shot.png", {
        type: "image/png",
      }),
    ]);
    const list = await screen.findByRole("list", { name: "Attachments" });
    expect(list.textContent).toContain("theme-tokens.css");
    expect(list.textContent).toContain("shot.png");
    // A picture narrows routing, and the composer says so.
    expect(screen.getByText("Sent to a model that sees images")).toBeTruthy();

    await userEvent.click(screen.getByRole("button", { name: /^Send/ }));
    expect(
      client.calls.filter((c) => c.command === "chatAttachData"),
    ).toHaveLength(2);
    const sent = chat.state.messages.find((m) => m.role === "user");
    expect(sent?.attachments.map((a) => a.name)).toEqual([
      "theme-tokens.css",
      "shot.png",
    ]);
    expect(tray.items).toHaveLength(0);
    const shown = screen.getByRole("list", { name: "Attachments" });
    expect(shown.textContent).toContain("theme-tokens.css");
    stop();
  });

  it("refuses a file over 20 MB in its chip and holds Send until it's removed", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    tray.init(client);
    render(Chat);

    const big = new File(["x"], "screen-recording.mov", {
      type: "video/quicktime",
    });
    Object.defineProperty(big, "size", { value: 212 * 1024 * 1024 });
    const input = document.querySelector(".file-input");
    if (!(input instanceof HTMLInputElement)) throw new Error("no file input");
    // A drop isn't filtered by the picker's types, so this stands for one.
    await userEvent.setup({ applyAccept: false }).upload(input, big);
    expect(await screen.findByText(/212 MB · over 20 MB/)).toBeTruthy();
    await userEvent.type(
      screen.getByRole("textbox", { name: "Prompt" }),
      "Look at this",
    );
    expect(
      screen.getByRole("button", { name: /^Send/ }).hasAttribute("disabled"),
    ).toBe(true);
    await userEvent.click(
      screen.getByRole("button", { name: "Remove screen-recording.mov" }),
    );
    expect(
      screen.getByRole("button", { name: /^Send/ }).hasAttribute("disabled"),
    ).toBe(false);
    expect(client.calls.some((c) => c.command === "chatAttachData")).toBe(
      false,
    );
    stop();
  });

  it("turns a long paste into a text attachment and keeps a short one inline", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    tray.init(client);
    render(Chat);

    const box = screen.getByRole("textbox", { name: "Prompt" });
    await userEvent.click(box);
    await userEvent.paste("short note");
    expect(chat.draft).toBe("short note");
    await userEvent.paste("line\n".repeat(84));
    const list = await screen.findByRole("list", { name: "Attachments" });
    expect(list.textContent).toContain("Pasted text");
    expect(list.textContent).toContain("85 lines");
    expect(chat.draft).toBe("short note");
    stop();
  });

  it("lists every saved session by day and opens one to carry on", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);

    const saved = screen.getByRole("navigation", { name: "Saved sessions" });
    expect(saved.textContent).toContain("Today");
    expect(saved.textContent).toContain("Yesterday");
    expect(saved.textContent).toContain("Previous 7 days");
    expect(saved.textContent).toContain("Explain the usage-io crate");
    expect(saved.textContent).toContain("usage-io");

    await userEvent.click(
      screen.getByRole("button", { name: /Explain the usage-io crate/ }),
    );
    expect(client.calls.some((c) => c.command === "chatOpen")).toBe(true);
    expect(chat.state.workspace).toBe("/workspace/usage-io");
    expect(
      screen.getByRole("heading", {
        level: 1,
        name: "Explain the usage-io crate",
      }),
    ).toBeTruthy();
    expect(
      screen.getByText("Saved reply from Explain the usage-io crate."),
    ).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: /Explain the usage-io crate/ })
        .getAttribute("aria-current"),
    ).toBe("true");
    stop();
  });

  it("puts a new session at the top of the history once it's saved", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);

    await userEvent.type(
      screen.getByRole("textbox", { name: "Prompt" }),
      "Add a dark-mode toggle{Enter}",
    );
    await waitFor(() => {
      expect(chat.history[0]?.title).toBe("Add a dark-mode toggle");
    });
    const row = screen.getByRole("button", { name: /Add a dark-mode toggle/ });
    expect(row.getAttribute("aria-current")).toBe("true");
    stop();
  });

  it("searches the history by title and folder", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);

    await userEvent.type(
      screen.getByRole("searchbox", { name: "Search sessions" }),
      "gateway",
    );
    const saved = screen.getByRole("navigation", { name: "Saved sessions" });
    expect(saved.textContent).toContain("Port the gateway to axum 0.9");
    expect(saved.textContent).not.toContain("Release notes");
    await userEvent.clear(
      screen.getByRole("searchbox", { name: "Search sessions" }),
    );
    await userEvent.type(
      screen.getByRole("searchbox", { name: "Search sessions" }),
      "nothing like this",
    );
    expect(screen.getByText("No sessions match.")).toBeTruthy();
    stop();
  });

  it("loads the history a page at a time", async () => {
    const many: ChatHistoryEntry[] = [];
    for (let i = 0; i < 62; i += 1) {
      many.push({
        path: `/state/sessions/p${String(i)}.json`,
        project: "/workspace/project",
        title: `Session number ${String(i)}`,
        saved_ms: Date.now() - i * 60_000,
        turns: 1,
        providers: ["claude"],
        pinned: false,
        tags: [],
        archived: false,
        current: false,
      });
    }
    const client = createMockClient({ ...fixtures.mixed, chatHistory: many });
    const stop = await initChat(client);
    render(Chat);

    expect(chat.history).toHaveLength(50);
    const saved = screen.getByRole("navigation", { name: "Saved sessions" });
    expect(saved.textContent).not.toContain("Session number 55");
    await userEvent.click(
      screen.getByRole("button", { name: "Older sessions" }),
    );
    expect(chat.history).toHaveLength(62);
    expect(saved.textContent).toContain("Session number 61");
    expect(screen.queryByRole("button", { name: "Older sessions" })).toBeNull();
    stop();
  });
});
