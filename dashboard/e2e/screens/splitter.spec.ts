// Splitters (docs/ui-foundation.md, Splitter): the Chat and Settings side panels resize by
// dragging and from the keyboard, fold away and come back, keep their size through the
// settings store, clamp when the window shrinks, and pass axe.

import { expect, test, type Locator, type Page } from "@playwright/test";
import { FIXTURE_NOW_MS } from "../../src/lib/ipc/fixtures";
import { PERSIST_DELAY_MS } from "../../src/lib/ui/splitter";
import { expectNoAxeViolations, guardCsp } from "./_harness/index.ts";

async function open(page: Page, hash: string, width = 1440): Promise<void> {
  await page.setViewportSize({ width, height: 900 });
  await page.emulateMedia({ colorScheme: "light", reducedMotion: "reduce" });
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
  await page.goto(`/#${hash}&theme=light&fixture=mixed`);
  await page.locator("main").waitFor();
}

const chatHash = "view=chat&chat=conversation";

async function drag(page: Page, handle: Locator, dx: number): Promise<void> {
  const box = await handle.boundingBox();
  if (box === null) throw new Error("the splitter is not on screen");
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y, { steps: 6 });
  await page.mouse.up();
}

const now = async (sep: Locator): Promise<number> =>
  Number(await sep.getAttribute("aria-valuenow"));

test("chat: the rail and the sessions column resize by dragging, and the chat fills the rest", async ({
  page,
}) => {
  const csp = guardCsp(page);
  await open(page, chatHash);
  const rail = page.getByRole("separator", {
    name: "Resize usage and session panel",
  });
  const sidebar = page.getByRole("separator", {
    name: "Resize sessions column",
  });
  await expect(rail).toHaveAttribute("aria-orientation", "vertical");
  const before = await now(rail);
  await drag(page, rail, -100);
  const after = await now(rail);
  expect(after).toBeGreaterThan(before + 90);
  expect(await page.locator("#chat-rail").evaluate((e) => e.clientWidth)).toBe(
    after,
  );

  await drag(page, sidebar, 60);
  const side = await now(sidebar);
  expect(
    await page
      .locator("#chat-sidebar")
      .evaluate((e) => (e instanceof HTMLElement ? e.offsetWidth : 0)),
  ).toBe(side);
  // The chat panel spans the whole space between the two (no centred column).
  const conv = await page.getByRole("region", { name: "Chat" }).boundingBox();
  const composer = await page.locator(".dock-inner").boundingBox();
  expect(conv).not.toBeNull();
  expect(composer).not.toBeNull();
  if (conv !== null && composer !== null) {
    expect(conv.x).toBeCloseTo(side, 0);
    expect(conv.width).toBeCloseTo(1440 - side - after, 0);
    expect(composer.width).toBeGreaterThan(conv.width - 120);
  }
  expect(csp()).toEqual([]);
});

test("chat: the keyboard moves, folds and restores the rail; double-click resets", async ({
  page,
}) => {
  await open(page, chatHash);
  const rail = page.getByRole("separator", {
    name: "Resize usage and session panel",
  });
  const start = await now(rail);
  await rail.focus();
  await page.keyboard.press("ArrowLeft");
  expect(await now(rail)).toBe(start + 16);
  await page.keyboard.press("Shift+ArrowRight");
  expect(await now(rail)).toBe(start - 48);
  await page.keyboard.press("Home");
  expect(await now(rail)).toBe(240);
  await page.keyboard.press("End");
  expect(await now(rail)).toBe(
    Number(await rail.getAttribute("aria-valuemax")),
  );

  await page.keyboard.press("Enter");
  await expect(page.locator("#chat-rail")).toBeHidden();
  expect(await now(rail)).toBe(0);
  // The rail is still reachable: its button in the head, and the splitter's tab.
  await expect(
    page.getByRole("button", { name: "Usage and this session" }),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  await page.keyboard.press("Enter");
  await expect(page.locator("#chat-rail")).toBeVisible();

  await rail.dblclick();
  expect(await now(rail)).toBe(start);
});

test("chat: dragging past the minimum folds the sessions column; a click brings it back", async ({
  page,
}) => {
  await open(page, chatHash);
  const sidebar = page.getByRole("separator", {
    name: "Resize sessions column",
  });
  await drag(page, sidebar, -260);
  await expect(page.locator("#chat-sidebar")).toBeHidden();
  await expect(
    page.getByRole("navigation", { name: "Sessions" }),
  ).toBeVisible();
  await expect(sidebar).toHaveAttribute("aria-valuetext", /hidden/);
  await sidebar.click();
  await expect(page.locator("#chat-sidebar")).toBeVisible();
});

test("sizes persist through the settings store and clamp when the window shrinks", async ({
  page,
}) => {
  await open(page, chatHash);
  const rail = page.getByRole("separator", {
    name: "Resize usage and session panel",
  });
  await drag(page, rail, -160);
  const wide = await now(rail);
  await page.waitForTimeout(PERSIST_DELAY_MS + 150);
  // Leave Chat and come back: the size comes back from the stored settings.
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByRole("button", { name: "Chat", exact: true }).click();
  await expect(rail).toHaveAttribute("aria-valuenow", String(wide));

  // A narrower window keeps the chat panel at least 400 px wide.
  await page.setViewportSize({ width: 960, height: 900 });
  await expect(rail).toHaveAttribute("aria-valuemax", String(960 - 400 - 48));
  const conv = await page.getByRole("region", { name: "Chat" }).boundingBox();
  expect(conv?.width ?? 0).toBeGreaterThanOrEqual(400);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(
    960,
  );
  // Wide again: the stored width is back.
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(rail).toHaveAttribute("aria-valuenow", String(wide));
});

test("no splitters below wide: the drawers and sheets stay", async ({
  page,
}) => {
  await open(page, chatHash, 720);
  await expect(page.getByRole("separator")).toHaveCount(0);
  await open(page, "view=settings&page=appearance", 720);
  await expect(page.getByRole("separator")).toHaveCount(0);
});

test("settings: the nav and the inline detail resize; the nav folds into the page picker", async ({
  page,
}) => {
  await open(page, "view=settings&page=skills&item=review-pr");
  const nav = page.getByRole("separator", { name: "Resize settings pages" });
  const detail = page.getByRole("separator", { name: "Resize detail panel" });
  await expectNoAxeViolations(page);
  const navStart = await now(nav);
  await drag(page, nav, 48);
  expect(await now(nav)).toBe(navStart + 48);
  expect(
    await page
      .getByRole("navigation", { name: "Settings pages" })
      .evaluate((e) => e.getBoundingClientRect().width),
  ).toBe(navStart + 48);

  const detailStart = await now(detail);
  await detail.focus();
  await page.keyboard.press("Shift+ArrowLeft");
  expect(await now(detail)).toBe(detailStart + 64);
  // The detail closes with its ✕, not by folding.
  await page.keyboard.press("Enter");
  expect(await now(detail)).toBe(detailStart + 64);

  await nav.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("navigation", { name: "Settings pages" }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: /Skills/ }).first(),
  ).toBeVisible();
  await expectNoAxeViolations(page);
});
