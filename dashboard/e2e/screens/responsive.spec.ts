// The responsive sweep (system sheet 6: "no horizontal scroll at any width ≥ 320"). Every
// screen is loaded once per height (480 and 800) and resized from 320 to 1920 px in 40 px
// steps. At each width:
//
// - the document never scrolls sideways (scrollWidth ≤ innerWidth), and
// - no visible element reaches past the viewport's left or right edge (the part of it a
//   clipping ancestor lets through: an ellipsis box or a scroller hides the rest).
//
// The header and the shared components (`src/lib/ui`, the gallery's Foundation section)
// must pass now. Screens still waiting for their redesign are marked expected-fail in
// KNOWN_FAILING with what breaks; the agent that redoes a screen removes its entry (an
// expected failure that passes fails the run, so a stale entry cannot linger).

import { expect, test, type Page } from "@playwright/test";
import { FIXTURE_NOW_MS, type FixtureName } from "../../src/lib/ipc/fixtures";

const WIDTHS: number[] = [];
for (let width = 320; width <= 1920; width += 40) WIDTHS.push(width);
const HEIGHTS: readonly number[] = [480, 800];

type Screen = {
  key: string;
  url: string;
  scope: string;
  /** The mock script; `mixed` when absent. */
  fixture?: FixtureName;
};

const screens: readonly Screen[] = [
  { key: "overview", url: "/#view=overview", scope: "body" },
  { key: "provider", url: "/#view=provider&provider=claude", scope: "body" },
  // The Usage screens in their other states (long names, empty slots, failed history).
  {
    key: "overview-full",
    url: "/#view=overview",
    scope: "body",
    fixture: "full",
  },
  {
    key: "overview-unavailable",
    url: "/#view=overview",
    scope: "body",
    fixture: "unavailable",
  },
  {
    key: "provider-history-failed",
    url: "/#view=provider&provider=claude",
    scope: "body",
    fixture: "history_failed",
  },
  {
    key: "first-run",
    url: "/#view=overview",
    scope: "body",
    fixture: "first_run",
  },
  { key: "chat", url: "/#view=chat", scope: "body" },
  // The chat states that put the most in a narrow column.
  { key: "chat-longturn", url: "/#view=chat&chat=longturn", scope: "body" },
  { key: "chat-queued", url: "/#view=chat&chat=queued", scope: "body" },
  { key: "chat-team", url: "/#view=chat&chat=team", scope: "body" },
  {
    key: "chat-approval_long",
    url: "/#view=chat&chat=approval_long",
    scope: "body",
  },
  {
    key: "chat-attach_errors",
    url: "/#view=chat&chat=attach_errors",
    scope: "body",
  },
  { key: "settings", url: "/#view=settings", scope: "body" },
  // The tray's path form opens the same views (UI-03).
  { key: "settings-path", url: "/#/settings", scope: "body" },
  { key: "settings-limits", url: "/#view=settings&page=limits", scope: "body" },
  {
    key: "settings-appearance",
    url: "/#view=settings&page=appearance",
    scope: "body",
  },
  {
    key: "settings-startup",
    url: "/#view=settings&page=startup",
    scope: "body",
  },
  {
    key: "settings-keyboard",
    url: "/#view=settings&page=keyboard",
    scope: "body",
  },
  {
    key: "settings-diagnostics",
    url: "/#view=settings&page=diagnostics",
    scope: "body",
  },
  { key: "settings-mcp", url: "/#view=settings&page=mcp", scope: "body" },
  {
    key: "settings-mcp-add",
    url: "/#view=settings&page=mcp&add=1",
    scope: "body",
  },
  { key: "settings-skills", url: "/#view=settings&page=skills", scope: "body" },
  {
    key: "settings-permissions",
    url: "/#view=settings&page=permissions",
    scope: "body",
  },
  { key: "settings-search", url: "/#view=settings&q=tray", scope: "body" },
];

const defaultFixture: FixtureName = "mixed";

/**
 * TODO(screen redesign), one line per screen that still overflows. Later agents: fix the
 * screen, then delete its entry here.
 */
const KNOWN_FAILING: Readonly<Record<string, string>> = {};

/** What overflows at the current size, as readable lines (empty when nothing does). */
function overflow(page: Page, scope: string): Promise<string[]> {
  return page.evaluate((selector: string): string[] => {
    const found: string[] = [];
    const width = window.innerWidth;
    const doc = document.documentElement;
    if (doc.scrollWidth > width) {
      found.push(
        `document scrollWidth ${String(doc.scrollWidth)} > ${String(width)}`,
      );
    }
    const root = document.querySelector(selector);
    if (root === null) return [`no ${selector}`];
    const name = (node: Element): string => {
      const id = node.id === "" ? "" : `#${node.id}`;
      const cls = [...node.classList]
        .filter((c) => !c.startsWith("svelte-"))
        .slice(0, 2)
        .map((c) => `.${c}`)
        .join("");
      return `${node.tagName.toLowerCase()}${id}${cls}`;
    };
    for (const node of root.querySelectorAll("*")) {
      const rect = node.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) continue;
      const style = getComputedStyle(node);
      if (style.visibility === "hidden" || style.position === "fixed") continue;
      let left = rect.left;
      let right = rect.right;
      for (
        let up = node.parentElement;
        up !== null && up !== document.body;
        up = up.parentElement
      ) {
        const around = getComputedStyle(up);
        if (around.overflowX !== "visible" || around.clipPath !== "none") {
          const box = up.getBoundingClientRect();
          left = Math.max(left, box.left);
          right = Math.min(right, box.right);
        }
      }
      if (right - left <= 0) continue;
      if (right > width + 1 || left < -1) {
        found.push(
          `${name(node)} spans ${String(Math.round(left))}..${String(Math.round(right))}`,
        );
      }
    }
    return found.slice(0, 5);
  }, scope);
}

async function settle(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve();
          });
        });
      }),
  );
}

async function sweep(
  page: Page,
  height: number,
  check: (width: number) => Promise<string[]>,
): Promise<string[]> {
  const failures: string[] = [];
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height });
    await settle(page);
    for (const line of await check(width))
      failures.push(`${String(width)}x${String(height)}: ${line}`);
  }
  return failures;
}

async function load(
  page: Page,
  url: string,
  height: number,
  fixture: FixtureName = defaultFixture,
): Promise<void> {
  await page.setViewportSize({ width: WIDTHS[0] ?? 320, height });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
  await page.goto(`${url}&theme=light&fixture=${fixture}`);
  await page.locator("main").waitFor();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

for (const height of HEIGHTS) {
  for (const screen of screens) {
    test(`sweep ${screen.key} at ${String(height)} high`, async ({ page }) => {
      const known = KNOWN_FAILING[screen.key];
      test.fail(known !== undefined, known);
      test.setTimeout(120_000);
      await load(page, screen.url, height, screen.fixture);
      const failures = await sweep(page, height, () =>
        overflow(page, screen.scope),
      );
      expect(failures).toEqual([]);
    });

    // The header must hold on every screen now, including the ones still expected to fail.
    test(`header ${screen.key} at ${String(height)} high`, async ({ page }) => {
      test.setTimeout(120_000);
      await load(page, screen.url, height, screen.fixture);
      const failures = await sweep(page, height, async () => {
        // The document's own width is the screen's business (see the sweep above).
        const lines = (await overflow(page, "header.bar")).filter(
          (line) => !line.startsWith("document"),
        );
        const box = await page.locator("header.bar").boundingBox();
        // One row: 48 (44 at compact, 40 when short) plus the 1 px rule.
        if (box !== null && box.height > 49.5)
          lines.push(`header is ${String(box.height)} px tall (wrapped)`);
        const views = page.getByRole("navigation", { name: "Flashboard" });
        if (
          !(await views.getByRole("button", { name: "Settings" }).isVisible())
        )
          lines.push("Settings is not visible");
        return lines;
      });
      expect(failures).toEqual([]);
    });
  }

  test(`sweep shared components at ${String(height)} high`, async ({
    page,
  }) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width: 320, height });
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("http://127.0.0.1:4174/gallery.html?theme=light");
    await page.locator('[data-gallery="foundation"]').waitFor();
    const failures = await sweep(page, height, async () => {
      const lines = await overflow(page, '[data-gallery="foundation"]');
      return lines.filter((line) => !line.startsWith("document"));
    });
    expect(failures).toEqual([]);
  });
}
