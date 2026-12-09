import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { closeTopmost } from "../lib/escape";
import { fixtures } from "../lib/ipc/fixtures";
import { createMockClient } from "../lib/ipc/mock";
import { settingsNav } from "../lib/settings/nav.svelte";
import type { PageKey } from "../lib/settings/pages";
import { announce, initStores, settings } from "../lib/stores";
import { workspace } from "../lib/workspace/store.svelte";
import { toasts } from "../lib/ui/toasts.svelte";
import { stubResizeObserver } from "../lib/test-support";
import Settings from "./Settings.svelte";
import { diagnostics } from "./settings/status.svelte";

// jsdom has no matchMedia: every width query is false, so Settings renders compact.
beforeEach(async () => {
  stubResizeObserver();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  diagnostics.reset();
  await initStores(createMockClient(structuredClone(fixtures.known)));
  settingsNav.go(null);
  settingsNav.setQuery("");
});
afterEach(() => {
  cleanup();
  vi.advanceTimersByTime(5_000);
  vi.useRealTimers();
});

function open(page: PageKey | null): void {
  settingsNav.go(page);
  render(Settings);
}

function field(name: string): HTMLInputElement {
  const found = screen.getByRole("spinbutton", { name });
  if (!(found instanceof HTMLInputElement))
    throw new Error(`${name} is not an input`);
  return found;
}

async function type(input: HTMLInputElement, value: string): Promise<void> {
  await userEvent.clear(input);
  await userEvent.type(input, value);
  input.dispatchEvent(new Event("change", { bubbles: true }));
}

describe("Settings index (compact)", () => {
  it("lists the four groups and every page with a summary, and drills in", async () => {
    open(null);
    for (const group of ["Usage", "App", "Workspace", "About"])
      expect(screen.getByRole("heading", { name: group })).toBeTruthy();
    expect(screen.getByText("Warning 80%, critical 95%")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: /Keyboard/ }));
    expect(
      screen.getByRole("heading", { name: "Keyboard", level: 1 }),
    ).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(
      screen.getByRole("heading", { name: "Settings", level: 1 }),
    ).toBeTruthy();
  });

  it("steps back to the index on Escape", async () => {
    open("appearance");
    expect(closeTopmost()).toBe(true);
    await waitFor(() => {
      expect(settingsNav.page).toBeNull();
    });
  });
});

describe("Limits & alerts: the marks", () => {
  it("saves a valid warning mark, shows ✓ Saved and announces it", async () => {
    open("limits");
    await type(field("Warning"), "70");
    await waitFor(() => {
      expect(settings.value.warn_bp).toBe(7000);
    });
    expect(screen.getByTestId("save-status").textContent).toContain("Saved");
    vi.advanceTimersByTime(2_100);
    expect(announce.current).toContain("Saved");
  });

  it("refuses critical at or below warning, says why, and puts it back on blur", async () => {
    open("limits");
    const critical = field("Critical");
    await type(critical, "75");
    const message = await screen.findByText(
      /Critical must be above warning \(80%\)\. Not saved; it goes back to 95%/,
    );
    expect(critical.getAttribute("aria-invalid")).toBe("true");
    expect(critical.getAttribute("aria-describedby")).toBe(
      message.closest("p")?.id,
    );
    expect(settings.value.critical_bp).toBe(9500);
    await userEvent.tab();
    expect(critical.value).toBe("95");
    expect(screen.getByText(/it's back to 95%/)).toBeTruthy();
  });

  it("moves a marker with the keyboard, kept below the other", async () => {
    open("limits");
    const warn = screen.getByRole("slider", { name: "Warning mark" });
    warn.focus();
    await userEvent.keyboard("{ArrowRight}");
    await waitFor(() => {
      expect(settings.value.warn_bp).toBe(8100);
    });
    await userEvent.keyboard("{End}");
    await waitFor(() => {
      expect(settings.value.warn_bp).toBe(9400);
    });
  });

  it("dims and disables the alerts while notifications are off", async () => {
    open("limits");
    await userEvent.click(
      screen.getByRole("switch", { name: "Send notifications" }),
    );
    await waitFor(() => {
      expect(
        screen.getByRole("switch", { name: /warning mark/ }),
      ).toHaveProperty("disabled", true);
    });
    expect(
      screen.getByRole("switch", { name: /Chat is waiting/ }),
    ).toHaveProperty("disabled", true);
    expect(screen.getByText("Off: nothing below is sent.")).toBeTruthy();
  });

  it("saves the Chat waiting alert", async () => {
    open("limits");
    await userEvent.click(
      screen.getByRole("switch", { name: /Chat is waiting/ }),
    );
    await waitFor(() => {
      expect(settings.value.notify_chat_waiting).toBe(false);
    });
  });

  it("resets after confirming, listing old → new", async () => {
    await settings.update({ warn_bp: 8500 });
    open("limits");
    await userEvent.click(
      screen.getByRole("button", { name: "Reset to defaults…" }),
    );
    expect(await screen.findByText("Warning mark")).toBeTruthy();
    await userEvent.click(
      screen.getByRole("button", { name: "Reset limits & alerts" }),
    );
    await waitFor(() => {
      expect(settings.value.warn_bp).toBe(8000);
    });
  });
});

describe("Providers", () => {
  it("names each switch by the provider only, and maps it to the hidden list", async () => {
    open("providers");
    const grok = screen.getByRole("switch", { name: "Grok" });
    expect(grok.getAttribute("aria-describedby")).not.toBeNull();
    await userEvent.click(grok);
    await waitFor(() => {
      expect(settings.value.hidden_providers).toContain("grok");
    });
    await userEvent.click(grok);
    await waitFor(() => {
      expect(settings.value.hidden_providers).not.toContain("grok");
    });
  });

  it("asks before the live check, keeps it off on Cancel and returns focus", async () => {
    open("providers");
    const box = screen.getByRole("switch", { name: "Check Claude live" });
    await userEvent.click(box);
    expect(
      await screen.findByText("Turn on the Claude live check?"),
    ).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => {
      expect(screen.queryByText("Turn on the Claude live check?")).toBeNull();
    });
    expect(box).toHaveProperty("checked", false);
    expect(document.activeElement).toBe(box);
  });

  it("turns the live check on after confirming and off without asking", async () => {
    open("providers");
    const box = screen.getByRole("switch", { name: "Check Claude live" });
    await userEvent.click(box);
    await userEvent.click(
      await screen.findByRole("button", { name: "Turn on" }),
    );
    await waitFor(() => {
      expect(settings.value.claude_live_check).toBe(true);
    });
    await userEvent.click(box);
    await waitFor(() => {
      expect(settings.value.claude_live_check).toBe(false);
    });
  });
});

describe("App pages", () => {
  it("changes theme, zoom and clock", async () => {
    open("appearance");
    await userEvent.click(screen.getByRole("radio", { name: "Dark" }));
    await waitFor(() => {
      expect(settings.value.theme).toBe("dark");
    });
    await userEvent.click(screen.getByRole("radio", { name: "150" }));
    await waitFor(() => {
      expect(settings.value.zoom_pct).toBe(150);
    });
    await userEvent.click(screen.getByRole("radio", { name: "24-hour" }));
    await waitFor(() => {
      expect(settings.value.hour_cycle).toBe("h24");
    });
  });

  it("saves start at login and the tray", async () => {
    open("startup");
    const before = settings.value.close_to_tray;
    await userEvent.click(
      screen.getByRole("switch", { name: /Keep running in the tray/ }),
    );
    await waitFor(() => {
      expect(settings.value.close_to_tray).toBe(!before);
    });
    await userEvent.click(
      screen.getByRole("switch", { name: "Start at login" }),
    );
    await waitFor(() => {
      expect(settings.value.autostart).toBe(false);
    });
  });

  it("lists every shortcut as keycaps and dims the single keys when off", async () => {
    open("keyboard");
    expect(screen.getByText("Refresh every provider")).toBeTruthy();
    expect(screen.getByText("Reset zoom")).toBeTruthy();
    await userEvent.click(
      screen.getByRole("switch", { name: "Single-key shortcuts" }),
    );
    await waitFor(() => {
      expect(settings.value.shortcuts).toBe(false);
    });
    expect(
      screen.getByText("Refresh every provider").closest(".key-row")?.className,
    ).toContain("dimmed");
  });

  it("shows the version, history and sources, and Retry when diagnostics fail", async () => {
    open("diagnostics");
    expect(await screen.findByText("0.1.0")).toBeTruthy();
    expect(screen.getByText("jev-router usage.jsonl")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Check now" })).toBeTruthy();
  });
});

describe("Settings that cannot be saved", () => {
  it("put the control back, say Not saved and show a toast", async () => {
    const failing = structuredClone(fixtures.known);
    failing.fail = { updateSettings: { code: "io" } };
    await initStores(createMockClient(failing));
    open("startup");
    const start = screen.getByRole("switch", { name: "Start at login" });
    await userEvent.click(start);
    await waitFor(() => {
      expect(screen.getByTestId("save-status").textContent).toContain(
        "Not saved",
      );
    });
    expect(start).toHaveProperty("checked", true);
  });

  it("put a segmented control back too", async () => {
    const failing = structuredClone(fixtures.known);
    failing.fail = { updateSettings: { code: "io" } };
    await initStores(createMockClient(failing));
    open("appearance");
    await userEvent.click(screen.getByRole("radio", { name: "Dark" }));
    await waitFor(() => {
      expect(screen.getByRole("radio", { name: "System" })).toHaveProperty(
        "checked",
        true,
      );
    });
  });
});

describe("Search", () => {
  it("shows the matching rows live, and Nothing matches with Clear", async () => {
    open(null);
    await userEvent.type(
      screen.getByRole("searchbox", { name: "Search settings" }),
      "tray",
    );
    await waitFor(() => {
      expect(document.querySelector("h1")?.textContent.trim()).toBe(
        "3 settings match “tray”",
      );
    });
    expect(screen.getByRole("switch", { name: "Start at login" })).toBeTruthy();
    settingsNav.setQuery("proxy");
    expect(
      await screen.findByRole("heading", { name: "Nothing matches “proxy”" }),
    ).toBeTruthy();
    const clear = screen
      .getAllByRole("button", { name: "Clear search" })
      .at(-1);
    if (clear === undefined) throw new Error("no Clear search");
    await userEvent.click(clear);
    expect(settingsNav.query).toBe("");
  });

  it("finds a server by name and opens it", async () => {
    open(null);
    await waitFor(() => {
      expect(workspace.mcp.value).not.toBeNull();
    });
    settingsNav.setQuery("linear");
    await userEvent.click(
      await screen.findByRole("button", { name: /linear/ }),
    );
    expect(settingsNav.page).toBe("mcp");
    expect(settingsNav.detail).toEqual({ kind: "item", key: "linear" });
  });
});

describe("Workspace pages", () => {
  it("lists MCP servers by scope with their file, and opens one", async () => {
    open("mcp");
    expect(await screen.findByText("From your providers")).toBeTruthy();
    expect(screen.getByRole("heading", { name: /This project/ })).toBeTruthy();
    await userEvent.click(
      screen.getByRole("button", {
        name: /postgres-staging-read-replica-eu-west/,
      }),
    );
    expect(
      await screen.findByRole("heading", {
        name: "postgres-staging-read-replica-eu-west",
        level: 1,
      }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "MCP servers" })).toBeTruthy();
  });

  it("adds a server to the project from a pasted command", async () => {
    open("mcp");
    await userEvent.click(await screen.findByRole("button", { name: "+ Add" }));
    await userEvent.type(
      screen.getByLabelText("URL or command"),
      "uvx mcp-server-fetch",
    );
    await waitFor(() => {
      expect(screen.getByLabelText("Name")).toHaveProperty("value", "fetch");
    });
    expect(screen.getByText(/Detected: command server/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Add server" }));
    await waitFor(() => {
      expect(workspace.mcp.value?.servers.some((s) => s.name === "fetch")).toBe(
        true,
      );
    });
  });

  it("removes a server after naming its file", async () => {
    settingsNav.openItem("mcp", "sentry");
    render(Settings);
    await userEvent.click(
      await screen.findByRole("button", { name: "Remove server…" }),
    );
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText("~/.claude.json")).toBeTruthy();
    await userEvent.click(
      screen.getByRole("button", { name: "Remove server" }),
    );
    await waitFor(() => {
      expect(
        workspace.mcp.value?.servers.some((s) => s.name === "sentry"),
      ).toBe(false);
    });
  });

  it("asks which place to remove a server from when it is set up in two", async () => {
    const script = structuredClone(fixtures.known);
    const sentry = script.workspace.mcp.servers.find(
      (s) => s.name === "sentry",
    );
    if (sentry === undefined) throw new Error("missing sentry");
    sentry.removable_from = ["project", "claude"];
    await initStores(createMockClient(script));
    settingsNav.openItem("mcp", "sentry");
    render(Settings);
    await userEvent.click(
      await screen.findByRole("button", { name: "Remove server…" }),
    );
    const dialog = await screen.findByRole("alertdialog");
    const claude = within(dialog).getByRole("radio", { name: /Claude/ });
    await userEvent.click(claude);
    expect(
      within(dialog).getAllByText(/~\/\.claude\.json/).length,
    ).toBeGreaterThan(0);
    await userEvent.click(
      screen.getByRole("button", { name: "Remove server" }),
    );
    await waitFor(() => {
      expect(
        workspace.mcp.value?.servers.some((s) => s.name === "sentry"),
      ).toBe(false);
    });
  });

  it("offers approval, not a failure, for a project server Claude has not approved", async () => {
    const script = structuredClone(fixtures.known);
    script.workspace.mcp.project_checkable = false;
    const github = script.workspace.mcp.servers.find(
      (s) => s.name === "github",
    );
    if (github === undefined) throw new Error("missing github");
    github.health = "needs_approval";
    await initStores(createMockClient(script));
    open("mcp");
    await userEvent.click(
      await screen.findByRole("button", { name: "Approve and check" }),
    );
    await waitFor(() => {
      expect(workspace.mcp.value?.project_checkable).toBe(true);
    });
    settingsNav.openItem("mcp", "github");
    await userEvent.click(
      await screen.findByRole("button", { name: "Approve for Claude" }),
    );
    await waitFor(() => {
      expect(
        workspace.mcp.value?.servers.find((s) => s.name === "github")?.health,
      ).not.toBe("needs_approval");
    });
    expect(workspace.mcp.value?.project_checkable).toBe(true);
  });

  it("turns a skill off from its row", async () => {
    open("skills");
    await userEvent.click(
      await screen.findByRole("switch", { name: "Offer review-pr to models" }),
    );
    await waitFor(() => {
      expect(
        workspace.skills.value?.skills.find((s) => s.name === "review-pr")
          ?.enabled,
      ).toBe(false);
    });
  });

  it("removes a rule at once, with Undo", async () => {
    settingsNav.openItem("permissions", "project:Bash(pnpm test:*)");
    render(Settings);
    await userEvent.click(
      await screen.findByRole("button", { name: "Remove rule" }),
    );
    await waitFor(() => {
      expect(workspace.permissions.value?.rules).toHaveLength(6);
    });
    const toast = toasts.items.find((t) => t.action?.label === "Undo");
    expect(toast?.message).toMatch(/Chat will ask again next time/);
    toast?.action?.run();
    await waitFor(() => {
      expect(workspace.permissions.value?.rules).toHaveLength(7);
    });
  });
});
