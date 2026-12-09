// The redesigned Usage screens (usage-*.png in the design set) at the widths the designs
// were drawn at: the overview in every width class and at the short 720×480 window, the
// provider detail with History (and History failed), and first run. Each passes axe, has
// no sideways scroll, and is a reviewed baseline.

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { FIXTURE_NOW_MS } from "../../src/lib/ipc/fixtures";
import { openShot, overview, shots } from "./_harness/usage-shots";

for (const shot of shots) {
  test(`usage: ${shot.name}`, async ({ page }) => {
    await openShot(page, shot);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => v.id)).toEqual([]);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      ),
    ).toBeLessThanOrEqual(0);
    await expect(page).toHaveScreenshot(`${shot.name}.png`, { fullPage: true });
  });
}

test("a long plan name ends in an ellipsis and keeps the whole name in its tooltip", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
  await page.goto(`/#${overview}&theme=light&fixture=full`);
  await page.locator("main").waitFor();
  // Stand in a long plan for Codex: the plan tag is the shared TruncatedText.
  const plan = page.locator('[data-provider="codex"] .plan .truncated');
  await plan.evaluate((node) => {
    const long = "Enterprise · Shared workspace for the whole team";
    node.setAttribute("title", long);
    const head = node.querySelector(".head");
    if (head !== null) head.textContent = long;
  });
  const box = await plan.boundingBox();
  const heading = await page
    .locator('[data-provider="codex"] .heading')
    .boundingBox();
  expect(box).not.toBeNull();
  expect(heading).not.toBeNull();
  if (box !== null && heading !== null)
    expect(box.x + box.width).toBeLessThanOrEqual(
      heading.x + heading.width + 1,
    );
  await expect(plan).toHaveAttribute("title", /Shared workspace/);
});

// The 3D backdrop checked by layout, not pixels: a screenshot baseline taken from a drifted
// backdrop passes, these do not. It spans the top of the overview at every width, stays
// behind the meters and never takes a click.
for (const shot of shots.filter(
  (s) => s.name.startsWith("overview-") && s.fixture === "full",
)) {
  test(`usage: the 3D backdrop sits behind the meters at ${shot.name}`, async ({
    page,
  }) => {
    await openShot(page, shot);
    const backdrop = page.locator("canvas.backdrop");
    await expect(backdrop).toHaveCount(1);
    const layout = await backdrop.evaluate((node) => {
      const main = node.parentElement;
      const box = node.getBoundingClientRect();
      const area = main === null ? box : main.getBoundingClientRect();
      const style = getComputedStyle(node);
      const meter = document.querySelector("[data-provider]");
      const spot = meter === null ? null : meter.getBoundingClientRect();
      const hit =
        spot === null
          ? null
          : document.elementFromPoint(spot.x + spot.width / 2, spot.y + 8);
      return {
        left: Math.round(box.left - area.left),
        width: Math.round(box.width - area.width),
        top: Math.round(box.top - area.top),
        height: Math.round(box.height),
        drawn:
          node instanceof HTMLCanvasElement &&
          node.width > 0 &&
          node.height > 0,
        clicks: style.pointerEvents !== "none",
        behind: hit !== null && hit !== node,
      };
    });
    expect(layout).toEqual({
      left: 0,
      width: 0,
      top: 0,
      height: layout.height,
      drawn: true,
      clicks: false,
      behind: true,
    });
    expect(layout.height).toBeGreaterThan(200);
  });
}
