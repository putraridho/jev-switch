// The Usage screens the screen tests capture: shared by usage.spec.ts (the reviewed
// baselines) and reference.spec.ts (the frozen design references).

import type { Page } from "@playwright/test";
import {
  FIXTURE_NOW_MS,
  type FixtureName,
} from "../../../src/lib/ipc/fixtures";

/** One captured screen: where it opens, on which fixture, at which size and theme. */
export type Shot = {
  name: string;
  hash: string;
  fixture: FixtureName;
  width: number;
  height: number;
  theme?: "light" | "dark";
};

export const overview = "view=overview";
const claude = "view=provider&provider=claude";

export const shots: readonly Shot[] = [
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

/** Opens `shot` settled: fixed clock, reduced motion, fonts loaded. */
export async function openShot(page: Page, shot: Shot): Promise<void> {
  const theme = shot.theme ?? "light";
  await page.setViewportSize({ width: shot.width, height: shot.height });
  await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
  await page.clock.setFixedTime(FIXTURE_NOW_MS);
  await page.goto(`/#${shot.hash}&theme=${theme}&fixture=${shot.fixture}`);
  await page.locator("main").waitFor();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
