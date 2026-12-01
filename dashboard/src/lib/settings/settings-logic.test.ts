import { describe, expect, it } from "vitest";
import { fixtures } from "../ipc/fixtures";
import { catalog } from "./catalog";
import {
  checkMark,
  clampMark,
  labelsApart,
  previewMeter,
  previewSentence,
  railDots,
  railPercent,
  railX,
  restoredMessage,
} from "./marks";
import { pageFromParam, pageKeys, workspacePage } from "./pages";
import { resetAreaOf, resetRows, resets } from "./reset";
import { highlight, resultTitle, searchSettings } from "./search";

describe("marks validation", () => {
  const saved = { warn: 80, critical: 95 };

  it("accepts a whole number on the right side of the other mark", () => {
    expect(checkMark("warn", 70, saved)).toEqual({ ok: true, bp: 7000 });
    expect(checkMark("critical", 99, saved)).toEqual({ ok: true, bp: 9900 });
  });

  it("refuses critical at or below warning, says it was not saved and what it goes back to", () => {
    const check = checkMark("critical", 75, saved);
    expect(check.ok).toBe(false);
    if (check.ok) return;
    expect(check.message).toBe(
      "Critical must be above warning (80%). Not saved; it goes back to 95% when you leave the field.",
    );
    expect(restoredMessage(check.reason, 95)).toBe(
      "Critical must be above warning (80%). Not saved; it's back to 95%.",
    );
  });

  it("refuses warning at or above critical, out of range and not whole", () => {
    const warn = checkMark("warn", 95, saved);
    expect(!warn.ok && warn.reason).toBe(
      "Warning must be below critical (95%).",
    );
    for (const value of [49, 101, 80.5, Number.NaN]) {
      const check = checkMark("warn", value, saved);
      expect(!check.ok && check.reason).toBe(
        "Enter a whole number from 50 to 100.",
      );
    }
  });

  it("keeps a dragged marker valid", () => {
    expect(clampMark("warn", 99.4, saved)).toBe(94);
    expect(clampMark("warn", 10, saved)).toBe(50);
    expect(clampMark("critical", 60, saved)).toBe(81);
    expect(clampMark("critical", 140, saved)).toBe(100);
  });
});

describe("marks rail", () => {
  it("maps percent to x and back, inside the insets", () => {
    expect(railX(50, 412, 6)).toBe(6);
    expect(railX(100, 412, 6)).toBe(406);
    expect(railPercent(206, 412, 6)).toBe(75);
    expect(railPercent(-40, 412, 6)).toBe(50);
  });

  it("tones the dots: empty below warning, warn to critical, critical past it", () => {
    const dots = railDots(51, { warn: 80, critical: 95 });
    expect(dots).toHaveLength(51);
    expect(dots[0]).toEqual({ percent: 50, tone: "empty" });
    expect(dots[30]?.tone).toBe("warn");
    expect(dots[50]).toEqual({ percent: 100, tone: "critical" });
    expect(railDots(26, { warn: 80, critical: 95 })).toHaveLength(26);
  });

  it("moves the labels apart when the marks are close", () => {
    expect(labelsApart({ warn: 80, critical: 95 })).toBe(false);
    expect(labelsApart({ warn: 85, critical: 90 })).toBe(true);
  });

  it("previews Claude's 7-day window when known, else an example", () => {
    const preview = previewMeter(fixtures.known.snapshot);
    expect(preview.label).toBe("Claude 7-day");
    expect(previewMeter(null)).toEqual({
      label: "Example meter",
      percent: 84,
    });
    expect(previewSentence(84, { warn: 80, critical: 95 })).toBe(
      "Past the 80% mark, so it turns red.",
    );
    expect(previewSentence(40, { warn: 80, critical: 95 })).toBe(
      "Below 80%, so it stays ink.",
    );
    expect(previewSentence(97, { warn: 80, critical: 95 })).toMatch(/critical/);
  });
});

describe("settings search", () => {
  it("finds every setting whose name or helper has the words, grouped by page", () => {
    const result = searchSettings("tray", catalog, []);
    expect(result.total).toBe(3);
    expect(result.pages.map((p) => p.page)).toEqual(["startup", "diagnostics"]);
    expect(resultTitle(result, "tray")).toBe("3 settings match “tray”");
  });

  it("finds workspace items by name and detail", () => {
    const result = searchSettings("github", catalog, [
      { page: "mcp", key: "github", name: "github", detail: "https://x" },
      { page: "skills", key: "pdf", name: "pdf", detail: "Read PDFs" },
    ]);
    expect(result.total).toBe(1);
    expect(result.pages[0]?.page).toBe("mcp");
  });

  it("needs every word, ignores case, and finds nothing for nothing", () => {
    expect(searchSettings("START LOGIN", catalog, []).total).toBe(1);
    expect(searchSettings("   ", catalog, []).total).toBe(0);
    const none = searchSettings("proxy", catalog, []);
    expect(none.total).toBe(0);
    expect(resultTitle(none, "proxy")).toBe("Nothing matches “proxy”");
  });

  it("marks every match", () => {
    expect(highlight("Keep running in the tray", "tray")).toEqual([
      { text: "Keep running in the ", hit: false },
      { text: "tray", hit: true },
    ]);
    expect(highlight("Tray tray", "TRAY")).toEqual([
      { text: "Tray", hit: true },
      { text: " ", hit: false },
      { text: "tray", hit: true },
    ]);
    expect(highlight("Zoom", "")).toEqual([{ text: "Zoom", hit: false }]);
  });

  it("has every real setting in the catalog", () => {
    const ids = catalog.map((row) => row.id);
    for (const id of [
      "provider-claude",
      "provider-grok",
      "live-check",
      "marks",
      "notifications",
      "notify-warn",
      "notify-critical",
      "notify-chat",
      "theme",
      "zoom",
      "clock",
      "autostart",
      "tray",
      "shortcuts",
    ] as const)
      expect(ids).toContain(id);
  });
});

describe("pages and reset", () => {
  it("knows nine pages and which are workspace pages", () => {
    expect(pageKeys).toHaveLength(9);
    expect(pageFromParam("mcp")).toBe("mcp");
    expect(pageFromParam("nope")).toBeNull();
    expect(workspacePage("skills")).toBe("skills");
    expect(workspacePage("limits")).toBeNull();
  });

  it("lists only what would change, old → new", () => {
    const current = {
      ...fixtures.known.settings,
      warn_bp: 8500,
      critical_bp: 9700,
      notify_chat_waiting: false,
    };
    expect(resetRows("limits", current)).toEqual([
      { label: "Warning mark", from: "85%", to: "80%" },
      { label: "Critical mark", from: "97%", to: "95%" },
      { label: "Chat waiting alert", from: "Off", to: "On" },
    ]);
    expect(resetRows("appearance", fixtures.known.settings)).toEqual([]);
    expect(
      resetRows("providers", {
        ...fixtures.known.settings,
        hidden_providers: ["grok", "codex"],
      }),
    ).toEqual([{ label: "Hidden providers", from: "Grok, Codex", to: "None" }]);
    expect(resetAreaOf("keyboard")).toBeNull();
    expect(resets.startup.defaults).toEqual({
      autostart: true,
      close_to_tray: true,
    });
  });
});
