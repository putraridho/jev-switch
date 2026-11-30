// The redesign foundation in the built app: Settings › Theme reaches the document (UI-04),
// and the shell's `#/view` fragments open the view they name (UI-03).
import { expect, test } from "@playwright/test";
import { FIXTURE_NOW_MS } from "../../src/lib/ipc/fixtures";

test.beforeEach(async ({ page }) => {
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
});

test("the Theme setting applies to the document", async ({ page }) => {
  await page.goto("/#view=settings&fixture=known");
  await page.locator("main").waitFor();
  const theme = () =>
    page.evaluate(() => document.documentElement.dataset["theme"] ?? "system");
  expect(await theme()).toBe("system");
  await page.getByLabel("Theme").selectOption("dark");
  await expect.poll(theme).toBe("dark");
  await page.getByLabel("Theme").selectOption("light");
  await expect.poll(theme).toBe("light");
  await page.getByLabel("Theme").selectOption("system");
  await expect.poll(theme).toBe("system");
});

for (const entry of [
  { hash: "#/chat", title: "Flashboard: Chat" },
  { hash: "#/settings", title: "Flashboard: Settings" },
  { hash: "#/provider/codex", title: "Flashboard: Codex" },
  { hash: "#/overview", title: "Flashboard: Overview" },
] as const) {
  test(`the tray's ${entry.hash} opens its view`, async ({ page }) => {
    await page.goto(`/${entry.hash}?fixture=known`);
    await expect(page).toHaveTitle(entry.title);
  });
}
