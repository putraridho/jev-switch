import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ChatHistoryEntry } from "../lib/ipc/chat-bindings/ChatHistoryEntry";
import { groupHistory } from "../lib/chat/history";
import { withChatScenario, type ChatScenario } from "../lib/ipc/chat-fixtures";
import { fixtures } from "../lib/ipc/fixtures";
import { createMockClient } from "../lib/ipc/mock";
import { closeTopmost } from "../lib/escape";
import { tray } from "../lib/stores/attachments.svelte";
import { chat, initChat } from "../lib/stores/chat.svelte";
import { initUsage } from "../lib/stores/usage.svelte";
import { stubPopover, stubResizeObserver } from "../lib/test-support";
import Chat from "./Chat.svelte";
import Markdown from "../lib/components/chat/Markdown.svelte";
import { EARLIER_STEP, OPEN_WINDOW } from "../lib/chat/window";

// The side panels measure themselves (bind:clientWidth).
beforeEach(stubResizeObserver);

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
    await userEvent.click(
      screen.getByRole("button", { name: /Change\s+working folder/ }),
    );
    expect(
      screen.getByRole("region", { name: "Choose workspace folder" }),
    ).toBeTruthy();
    const pathInput = screen.getByRole("textbox", { name: "Workspace path" });
    await userEvent.clear(pathInput);
    await userEvent.type(pathInput, "/workspace/demo");
    await userEvent.click(screen.getByRole("button", { name: "Use folder" }));
    expect(
      screen.getByRole("button", {
        name: /^\/workspace\/demo\s+Change\s+working folder$/,
      }),
    ).toBeTruthy();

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
        edit: null,
      },
    });
    const approval = await screen.findByRole("alertdialog", {
      name: "Tool approval required",
    });
    expect(approval.textContent).toContain("wants to run a command");
    expect(approval.textContent).toContain("git status");
    await userEvent.click(screen.getByRole("button", { name: "Allow once" }));
    expect(screen.queryByRole("alertdialog")).toBeNull();

    stop();
  });

  it("closes the folder picker on Esc and keeps an unsent draft across visits", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    const first = render(Chat);
    await userEvent.click(
      screen.getByRole("button", { name: /Change\s+working folder/ }),
    );
    expect(closeTopmost()).toBe(true);
    // At compact the picker is a sheet: it is gone once its exit has played.
    await waitFor(() => {
      expect(
        screen.queryByRole("region", { name: "Choose workspace folder" }),
      ).toBeNull();
    });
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

  it("sets the mode from the composer and writes the router's note on the Route row", async () => {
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
    expect(await screen.findByText("feature task · 88% sure")).toBeTruthy();
    expect(screen.getAllByText("Claude · Sonnet 5.5").length).toBeGreaterThan(
      0,
    );
    expect(screen.queryByText(/task: feature \(0\.88\)/)).toBeNull();
    stop();
  });

  it("pins a specific model from the Model popover, grouped under its provider", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    stubPopover();
    render(Chat);
    await userEvent.click(
      screen.getByRole("button", { name: "Model: Auto. Change model" }),
    );
    const group = screen.getByRole("radiogroup", {
      name: "Model",
      hidden: true,
    });
    const radios = within(group).getAllByRole("radio", { hidden: true });
    const names = radios.map((r) => r.getAttribute("aria-label"));
    const claudeRow = within(group).getByRole("radio", {
      name: /^Claude(?! ·)/,
      hidden: true,
    });
    const claude = radios.indexOf(claudeRow);
    expect(names.slice(claude + 1, claude + 4)).toEqual([
      "Claude · claude-sonnet-5-5",
      "Claude · claude-opus-5-5",
      "Claude · claude-haiku-5-5",
    ]);
    // Auto is checked and is the only Tab stop.
    const auto = within(group).getByRole("radio", {
      name: /Auto/,
      hidden: true,
    });
    expect(auto.getAttribute("aria-checked")).toBe("true");
    expect(radios.filter((r) => r.tabIndex === 0)).toEqual([auto]);
    // A not-ready provider's models can't be pinned.
    expect(
      within(group)
        .getByRole("radio", { name: "Grok · grok-4.7", hidden: true })
        .hasAttribute("disabled"),
    ).toBe(true);
    // The arrow keys walk the enabled choices.
    auto.focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(claudeRow);
    await userEvent.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(
      within(group).getByRole("radio", {
        name: "Claude · claude-sonnet-5-5",
        hidden: true,
      }),
    );
    await userEvent.click(
      within(group).getByRole("radio", {
        name: "Claude · claude-opus-5-5",
        hidden: true,
      }),
    );
    expect(chat.state.pin).toEqual({
      kind: "model",
      provider: "claude",
      model: "claude-opus-5-5",
    });
    expect(
      screen.queryByRole("radiogroup", { name: "Model", hidden: true }),
    ).toBeNull();
    const trigger = screen.getByRole("button", {
      name: "Model: Claude · claude-opus-5-5. Change model",
    });
    expect(document.activeElement).toBe(trigger);
    // Reopened, the pinned model is marked and is the Tab stop.
    await userEvent.click(trigger);
    const opus = screen.getByRole("radio", {
      name: "Claude · claude-opus-5-5",
      hidden: true,
    });
    expect(opus.getAttribute("aria-checked")).toBe("true");
    expect(opus.tabIndex).toBe(0);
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
    // A picture narrows Auto, and the composer says to whom.
    expect(
      screen.getByText("Images narrow Auto to Claude, Codex, Antigravity"),
    ).toBeTruthy();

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

  it("refuses a file over 20 MB in its chip, says it will be left out, and keeps Send working", async () => {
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
    // A refused file never holds Send (UI-18): it is left out, and a line says so.
    expect(screen.getByRole("status").textContent).toContain(
      "1 file can't be sent and will be left out.",
    );
    expect(
      screen.getByRole("button", { name: /^Send/ }).hasAttribute("disabled"),
    ).toBe(false);
    expect(client.calls.some((c) => c.command === "chatAttachData")).toBe(
      false,
    );
    await userEvent.click(screen.getByRole("button", { name: /^Send/ }));
    expect(client.calls.some((c) => c.command === "chatSend")).toBe(true);
    expect(chat.state.messages[0]?.attachments).toEqual([]);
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
    // The headings depend on the time of day the test runs: ask the grouping itself.
    for (const group of groupHistory(chat.history, Date.now())) {
      expect(saved.textContent).toContain(group.label);
    }
    expect(saved.textContent).toContain("Explain the usage-io crate");
    expect(saved.textContent).toContain("usage-io");

    await userEvent.click(
      screen.getByRole("button", { name: /^Explain the usage-io crate/ }),
    );
    expect(client.calls.some((c) => c.command === "chatOpen")).toBe(true);
    expect(chat.state.workspace).toBe("~/src/usage-io");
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
        .getByRole("button", { name: /^Explain the usage-io crate/ })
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
    const row = screen.getByRole("button", { name: /^Add a dark-mode toggle/ });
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

describe("Chat screen: turns, queue, approvals and sessions", () => {
  async function open(scenario: ChatScenario): Promise<{
    client: ReturnType<typeof createMockClient>;
    stop: () => void;
  }> {
    const laid = withChatScenario(structuredClone(fixtures.mixed), scenario);
    const client = createMockClient(laid.script);
    const stopUsage = await initUsage(client);
    const stopChat = await initChat(client);
    const stop = (): void => {
      stopChat();
      stopUsage();
    };
    if (laid.seed.draft !== undefined) chat.draft = laid.seed.draft;
    render(Chat);
    return { client, stop };
  }

  it("shows the router's reason on a no-route card even with no provider warnings", async () => {
    const opened = await open("noroute");
    const reason = "Nothing was sent: only models that cost money are left.";
    opened.client.pushChat({
      kind: "state",
      state: {
        ...chat.state,
        providers: [],
        messages: chat.state.messages.map((message) =>
          message.status === "no_route"
            ? { ...message, content: `[error] ${reason}` }
            : message,
        ),
      },
    });
    expect(
      await within(screen.getByRole("alert")).findByText(reason),
    ).toBeTruthy();
    opened.stop();
  });

  it("groups read-only steps, gives each changing command its exit status and folds the thoughts", async () => {
    const stop = (await open("longturn")).stop;
    expect(
      screen.getByText("9 files · searched 1 · ran 1 command"),
    ).toBeTruthy();
    expect(screen.getByText("pnpm tsc --noEmit -p tsconfig.json")).toBeTruthy();
    expect(screen.getByText("exit 2")).toBeTruthy();
    const thoughts = screen.getByRole("button", { name: /8 thoughts/ });
    expect(thoughts.getAttribute("aria-expanded")).toBe("false");
    await userEvent.click(thoughts);
    expect(thoughts.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText(/Thought 8:/)).toBeTruthy();
    stop();
  });

  it("keeps the box usable during a turn: Enter queues, Edit takes it back, Stop sends the next", async () => {
    const opened = await open("queued");
    const client = opened.client;
    const stop = opened.stop;
    const queued = screen.getByRole("region", { name: "Queued messages" });
    expect(queued.textContent).toContain("Queued · 2");
    const box = screen.getByRole("textbox", { name: "Prompt" });
    expect(box.hasAttribute("disabled")).toBe(false);
    await userEvent.click(box);
    await userEvent.keyboard("{Enter}");
    // The engine queues what is sent while a turn runs.
    expect(client.calls.filter((c) => c.command === "chatSend")).toHaveLength(
      1,
    );
    expect(chat.state.queued.map((m) => m.prompt)).toContain(
      "Use the same toggle in the tray window",
    );
    expect(chat.draft).toBe("");

    await userEvent.click(
      screen.getByRole("button", { name: /Edit\s+queued message 1/ }),
    );
    expect(client.calls.some((c) => c.command === "chatUnqueue")).toBe(true);
    expect(chat.draft).toBe(
      "Also make the toggle remember System when the OS changes",
    );
    expect(document.activeElement).toBe(
      screen.getByRole("textbox", { name: "Prompt" }),
    );

    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => {
      expect(chat.state.busy).toBe(false);
    });
    // The first queued message ran once the turn stopped.
    expect(
      chat.state.messages.some(
        (m) => m.content === "Then update the screenshot in the README",
      ),
    ).toBe(true);
    stop();
  });

  it("starts an approval on its heading and ignores Enter in the first quarter second", async () => {
    const opened = await open("approval");
    const client = opened.client;
    const stop = opened.stop;
    const heading = await screen.findByRole("heading", {
      name: /wants to run a command/,
    });
    await waitFor(() => {
      expect(document.activeElement).toBe(heading);
    });
    // Typed ahead: ignored.
    await userEvent.keyboard("{Enter}");
    expect(client.calls.some((c) => c.command === "chatAnswerPermission")).toBe(
      false,
    );
    expect(
      screen.getByRole("button", { name: "Always allow pnpm test" }),
    ).toBeTruthy();
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 300);
    });
    await userEvent.keyboard("{Enter}");
    expect(client.calls.some((c) => c.command === "chatAnswerPermission")).toBe(
      true,
    );
    // Answered: focus goes back to the box, not to <body> (UI-11).
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("textbox", { name: "Prompt" }),
      );
    });
    stop();
  });

  it("starts on Deny and offers no Always allow when the call reaches outside the folder", async () => {
    const stop = (await open("approval_long")).stop;
    const deny = await screen.findByRole("button", { name: "Deny" });
    await waitFor(() => {
      expect(document.activeElement).toBe(deny);
    });
    expect(screen.queryByRole("button", { name: /Always allow/ })).toBeNull();
    expect(
      screen.getByText(/42 lines · scroll or PgDn to read all/),
    ).toBeTruthy();
    expect(screen.getByText(/Outside your working folder:/)).toBeTruthy();
    stop();
  });

  it("puts a failed turn's message back in the box and offers Retry and another provider", async () => {
    const opened = await open("failed");
    const client = opened.client;
    const stop = opened.stop;
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("Failed.");
    expect(chat.draft).toContain("dark-mode toggle");
    expect(screen.getByRole("button", { name: "Retry on Codex" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(client.calls.some((c) => c.command === "chatSend")).toBe(true);
    expect(chat.draft).toBe("");
    stop();
  });

  it("offers Continue on a stopped turn and says the partial reply is kept", async () => {
    const opened = await open("stopped");
    const client = opened.client;
    const stop = opened.stop;
    expect(screen.getByText(/The partial reply is kept/)).toBeTruthy();
    await userEvent.click(
      screen.getByRole("button", { name: "Continue from here" }),
    );
    expect(client.calls.some((c) => c.command === "chatSend")).toBe(true);
    stop();
  });

  it("says when a provider is at its limit and where Auto sends turns", async () => {
    const stop = (await open("limit")).stop;
    expect(
      screen.getByText(
        /Claude is at its limit until .+\. Auto sends turns to Codex and Antigravity\./,
      ),
    ).toBeTruthy();
    stop();
  });

  it("announces a send error and keeps the draft", async () => {
    const script = structuredClone(fixtures.mixed);
    script.fail = { chatSend: { code: "internal" } };
    const client = createMockClient(script);
    const stop = await initChat(client);
    render(Chat);
    await userEvent.type(
      screen.getByRole("textbox", { name: "Prompt" }),
      "Check status{Enter}",
    );
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Couldn't send. Your message is still here.",
    );
    expect(chat.draft).toBe("Check status");
    stop();
  });

  it("moves focus to the prompt after New session", async () => {
    const stop = (await open("conversation")).stop;
    const newButton = screen.getAllByRole("button", { name: /^New/ })[0];
    if (newButton === undefined) throw new Error("no New button");
    await userEvent.click(newButton);
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("textbox", { name: "Prompt" }),
      );
    });
    expect(
      screen.getByRole("heading", { name: "What should we work on?" }),
    ).toBeTruthy();
    stop();
  });

  it("returns focus to Change when Esc closes the folder picker", async () => {
    const stop = (await open("empty")).stop;
    const change = screen.getByRole("button", {
      name: /Change\s+working folder/,
    });
    await userEvent.click(change);
    expect(closeTopmost()).toBe(true);
    await waitFor(() => {
      expect(document.activeElement).toBe(change);
    });
    stop();
  });

  it("a reply's web links open in the browser, never in the app", async () => {
    const opened = await open("conversation");
    render(Markdown, {
      text: "Read [the docs](https://svelte.dev/docs), see www.example.com/a and [a file](src/a.ts).",
    });
    await userEvent.click(screen.getByRole("link", { name: "the docs" }));
    await userEvent.click(
      screen.getByRole("link", { name: "www.example.com/a" }),
    );
    const urls = opened.client.calls
      .filter((c) => c.command === "appOpenUrl")
      .map((c) => c.url);
    expect(urls).toEqual([
      "https://svelte.dev/docs",
      "https://www.example.com/a",
    ]);
    expect(screen.queryByRole("link", { name: "a file" })).toBeNull();
    expect(location.hash).not.toContain("svelte.dev");
    opened.stop();
  });

  it("pins and archives a saved session through the engine", async () => {
    const opened = await open("manysessions");
    const client = opened.client;
    const stop = opened.stop;
    const saved = screen.getByRole("navigation", { name: "Saved sessions" });
    expect(saved.textContent).toContain("Pinned");
    expect(saved.textContent).toContain("Archived · 14");
    await userEvent.click(
      screen.getByRole("button", {
        name: "Actions for Strict review of PR 2598",
      }),
    );
    await userEvent.click(screen.getByRole("menuitem", { name: "Pin" }));
    await waitFor(() => {
      expect(client.calls.some((c) => c.command === "chatMarkSession")).toBe(
        true,
      );
    });
    await waitFor(() => {
      expect(
        chat.history.find((e) => e.title === "Strict review of PR 2598")
          ?.pinned,
      ).toBe(true);
    });
    // A right-click on the row opens the same menu; its key archives.
    await userEvent.pointer({
      keys: "[MouseRight]",
      target: within(saved).getByText("Strict review of PR 2598"),
    });
    await screen.findByRole("menu", {
      name: "Actions for Strict review of PR 2598",
    });
    await userEvent.keyboard("a");
    await waitFor(() => {
      expect(
        chat.archived.some((e) => e.title === "Strict review of PR 2598"),
      ).toBe(true);
    });
    stop();
  });

  it("opens a long session drawing only its latest turns, the earlier ones on request", async () => {
    const opened = await open("longsessions");
    const stop = opened.stop;
    const log = screen.getByRole("log", { name: "Conversation" });
    const drawn = (): number => log.querySelectorAll("article.msg").length;
    // 150 turns (300 entries) are open, but a switch draws a bounded number of them.
    expect(chat.state.messages.length).toBe(300);
    expect(drawn()).toBe(OPEN_WINDOW);

    await userEvent.click(
      screen.getByRole("button", { name: /^Usage ledger rewrite/ }),
    );
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { level: 1, name: "Usage ledger rewrite" }),
      ).toBeTruthy();
    });
    expect(drawn()).toBe(OPEN_WINDOW);
    expect(log.textContent).toContain("Usage ledger rewrite: step 150");

    await userEvent.click(
      screen.getByRole("button", { name: /^Show earlier turns/ }),
    );
    expect(drawn()).toBe(OPEN_WINDOW + EARLIER_STEP);
    stop();
  });

  it("offers a way back to the latest output once the reader scrolls up, lit by new activity", async () => {
    const opened = await open("streaming");
    // Let the chat settle at its latest turn first.
    await tick();
    const log = screen.getByRole("log", { name: "Conversation" });
    // jsdom lays nothing out: give the log a size, scrolled to its end.
    let top = 1400;
    Object.defineProperty(log, "scrollHeight", { value: 2000 });
    Object.defineProperty(log, "clientHeight", { value: 600 });
    Object.defineProperty(log, "scrollTop", {
      get: () => top,
      set: (v: number) => {
        top = v;
      },
    });
    log.scrollTo = (options?: ScrollToOptions | number): void => {
      if (typeof options === "object") top = options.top ?? top;
    };
    const jump = (): HTMLElement | null =>
      screen.queryByRole("button", { name: /^Jump to latest/ });
    log.dispatchEvent(new Event("scroll"));
    expect(jump()).toBeNull();

    // A scroll moved by layout alone takes the reader straight back down.
    top = 300;
    log.dispatchEvent(new Event("scroll"));
    expect(top).toBe(2000);
    expect(jump()).toBeNull();
    // The reader's own wheel up lets go.
    log.dispatchEvent(new WheelEvent("wheel", { deltaY: -400 }));
    top = 300;
    log.dispatchEvent(new Event("scroll"));
    await waitFor(() => {
      expect(jump()?.getAttribute("aria-label")).toBe("Jump to latest");
    });
    opened.client.pushChat({ kind: "text_delta", text: " more" });
    await waitFor(() => {
      expect(jump()?.getAttribute("aria-label")).toBe(
        "Jump to latest, new activity",
      );
    });

    const button = jump();
    if (button === null) throw new Error("no jump button");
    await userEvent.click(button);
    expect(top).toBe(2000);
    await waitFor(() => {
      expect(jump()).toBeNull();
    });
    opened.stop();
  });

  it("shows a slow open in the chat panel and marks the session in the list at once", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const opened = await open("longsessions");
    const client = opened.client;
    const stop = opened.stop;
    // The engine takes its time: each open waits until the test lets it through.
    const held: (() => void)[] = [];
    const real = client.chatOpen.bind(client);
    client.chatOpen = (path: string): ReturnType<typeof real> =>
      new Promise((resolve) => {
        held.push(() => {
          void real(path).then(resolve);
        });
      });
    const row = screen.getByRole("button", { name: /^Usage ledger rewrite/ });
    await userEvent.click(row);
    expect(row.getAttribute("aria-current")).toBe("true");
    await vi.advanceTimersByTimeAsync(200);
    const log = screen.getByRole("log", { name: "Conversation" });
    expect(within(log).getByRole("status").textContent).toContain(
      "Opening Usage ledger rewrite",
    );
    // The list itself shows no loading of its own.
    const list = screen.getByRole("navigation", { name: "Saved sessions" });
    expect(within(list).queryByRole("status")).toBeNull();
    for (const release of held) release();
    await waitFor(() => {
      expect(within(log).queryByRole("status")).toBeNull();
    });
    expect(log.textContent).toContain("Usage ledger rewrite: step 150");
    vi.useRealTimers();
    stop();
  });

  it("switches to another session while a turn runs, and comes back to it still working", async () => {
    const opened = await open("streaming");
    const client = opened.client;
    const stop = opened.stop;
    const ended = vi.fn();
    const stopListening = chat.onTurnEnd(ended);
    const running = chat.state.chat_id;
    expect(chat.state.busy).toBe(true);

    const newButton = screen.getAllByRole("button", { name: /^New/ })[0];
    if (newButton === undefined) throw new Error("no New button");
    expect(newButton.hasAttribute("disabled")).toBe(false);
    await userEvent.click(newButton);
    await waitFor(() => {
      expect(chat.state.chat_id).not.toBe(running);
    });
    expect(chat.state.busy).toBe(false);
    expect(ended).not.toHaveBeenCalled();
    const sessions = screen.getByRole("complementary", { name: "Sessions" });
    expect(within(sessions).getByText("Working")).toBeTruthy();
    // Every saved session can be opened too.
    for (const row of within(sessions).getAllByRole("button")) {
      expect(row.hasAttribute("disabled")).toBe(false);
    }

    await userEvent.click(
      within(sessions).getByRole("button", { name: /Working…/ }),
    );
    expect(client.calls.some((c) => c.command === "chatShow")).toBe(true);
    await waitFor(() => {
      expect(chat.state.chat_id).toBe(running);
    });
    expect(chat.state.busy).toBe(true);
    expect(chat.state.background).toHaveLength(0);
    stopListening();
    stop();
  });

  it("lists the open chat under Working too while its turn runs, and every working chat once", async () => {
    const opened = await open("streaming");
    const stop = opened.stop;
    expect(chat.state.busy).toBe(true);
    const sessions = screen.getByRole("complementary", { name: "Sessions" });
    // Nothing left behind yet: the open chat alone is working, and it is listed.
    expect(within(sessions).getByText("Working")).toBeTruthy();
    const working = within(sessions).getByRole("button", { name: /Working…/ });
    expect(working.getAttribute("aria-current")).toBe("true");

    // Leave it running and open a new one: the first moves behind, still one row.
    const newButton = screen.getAllByRole("button", { name: /^New/ })[0];
    if (newButton === undefined) throw new Error("no New button");
    await userEvent.click(newButton);
    await waitFor(() => {
      expect(chat.state.busy).toBe(false);
    });
    expect(
      within(sessions).getAllByRole("button", { name: /Working…/ }),
    ).toHaveLength(1);
    stop();
  });

  it("asks before quitting while a turn runs, then quits", async () => {
    const opened = await open("streaming");
    const client = opened.client;
    const stop = opened.stop;
    client.requestQuit();
    const dialog = await screen.findByRole("alertdialog", {
      name: "Quit while a turn is running?",
    });
    expect(dialog).toBeTruthy();
    await userEvent.click(
      screen.getByRole("button", { name: "Stop and quit" }),
    );
    expect(client.calls.some((c) => c.command === "appQuit")).toBe(true);
    stop();
  });

  it("Ctrl+K searches sessions and Ctrl+N starts a new session", async () => {
    const client = createMockClient(fixtures.mixed);
    const stop = await initChat(client);
    render(Chat);

    await userEvent.keyboard("{Control>}k{/Control}");
    await waitFor(() => {
      expect(document.activeElement?.getAttribute("aria-label")).toBe(
        "Search sessions",
      );
    });
    expect(document.activeElement?.getAttribute("aria-keyshortcuts")).toBe(
      "Control+K",
    );

    const started = vi.spyOn(chat, "newSession");
    await userEvent.keyboard("{Control>}n{/Control}");
    await waitFor(() => {
      expect(started).toHaveBeenCalledTimes(1);
    });
    started.mockRestore();
    stop();
  });
});
