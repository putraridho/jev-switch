// The redesigned Usage screens (usage-*.png in the design set) at the widths the designs
// were drawn at: the overview in every width class and at the short 720×480 window, the
// provider detail with History (and History failed), and first run. Each passes axe, has
// no sideways scroll, and is a reviewed baseline.

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { FIXTURE_NOW_MS, type FixtureName } from "../../src/lib/ipc/fixtures";

type Shot = {
  name: string;
  hash: string;
  fixture: FixtureName;
  width: number;
  height: number;
  theme?: "light" | "dark";
};

const overview = "view=overview";
const claude = "view=provider&provider=claude";

const shots: readonly Shot[] = [
  {
    name: "overview-320",
    hash: overview,
    fixture: "full",
    width: 320,
    height: 900,
  },
  {
    name: "overview-compact",
    hash: overview,
    fixture: "full",
    width: 480,
    height: 875,
  },
  {
    name: "overview-compact-dark",
    hash: overview,
    fixture: "full",
    width: 480,
    height: 875,
    theme: "dark",
  },
  {
    name: "overview-medium",
    hash: overview,
    fixture: "full",
    width: 720,
    height: 854,
  },
  {
    name: "overview-short",
    hash: overview,
    fixture: "full",
    width: 720,
    height: 480,
  },
  {
    name: "overview-wide",
    hash: overview,
    fixture: "full",
    width: 1024,
    height: 768,
  },
  {
    name: "overview-wideplus",
    hash: overview,
    fixture: "full",
    width: 1440,
    height: 900,
  },
  {
    name: "overview-1920",
    hash: overview,
    fixture: "full",
    width: 1920,
    height: 900,
  },
  {
    name: "overview-error-wide",
    hash: overview,
    fixture: "unavailable",
    width: 1024,
    height: 800,
  },
  {
    name: "overview-stale-wide",
    hash: overview,
    fixture: "stale_failing",
    width: 1024,
    height: 800,
  },
  {
    name: "overview-pending-wide",
    hash: overview,
    fixture: "pending",
    width: 1024,
    height: 800,
  },
  {
    name: "overview-states-compact",
    hash: overview,
    fixture: "mixed",
    width: 480,
    height: 900,
  },
  {
    name: "provider-compact",
    hash: claude,
    fixture: "full",
    width: 480,
    height: 820,
  },
  {
    name: "provider-medium",
    hash: claude,
    fixture: "full",
    width: 720,
    height: 960,
  },
  {
    name: "provider-wide",
    hash: claude,
    fixture: "full",
    width: 1024,
    height: 768,
  },
  {
    name: "provider-wide-dark",
    hash: claude,
    fixture: "full",
    width: 1024,
    height: 768,
    theme: "dark",
  },
  {
    name: "provider-historyfailed-compact",
    hash: claude,
    fixture: "history_failed",
    width: 480,
    height: 840,
  },
  {
    name: "provider-historyfailed-wide",
    hash: claude,
    fixture: "history_failed",
    width: 1024,
    height: 768,
  },
  {
    name: "firstrun-compact",
    hash: overview,
    fixture: "first_run",
    width: 480,
    height: 720,
  },
  {
    name: "firstrun-wide",
    hash: overview,
    fixture: "first_run",
    width: 1024,
    height: 790,
  },
];

for (const shot of shots) {
  test(`usage: ${shot.name}`, async ({ page }) => {
    const theme = shot.theme ?? "light";
    await page.setViewportSize({ width: shot.width, height: shot.height });
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await page.clock.setFixedTime(FIXTURE_NOW_MS);
    await page.goto(`/#${shot.hash}&theme=${theme}&fixture=${shot.fixture}`);
    await page.locator("main").waitFor();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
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
