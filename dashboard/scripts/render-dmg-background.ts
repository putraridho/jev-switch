#!/usr/bin/env node
// Renders packaging/dmg/background.html into the .dmg window's background: a 1x and a 2x PNG
// joined into one HiDPI TIFF, so Finder shows the sharp one on a Retina screen. Needs the UI
// dependencies (pnpm install) and, on Linux, ImageMagick; on macOS tiffutil joins the pair.
//   node scripts/render-dmg-background.ts
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const page = pathToFileURL(join(root, "packaging/dmg/background.html")).href;
const out = join(root, "native/packaging/icons/dmg-background.tiff");
const scratch = mkdtempSync(join(tmpdir(), "dmg-bg-"));
// A Chromium other than Playwright's own, for a machine whose browser build doesn't match.
const executablePath = process.env["PW_CHROMIUM"];

const browser = await chromium.launch(executablePath ? { executablePath } : {});
const pngs: [string, string] = ["", ""];
const scales: [number, number] = [1, 2];
for (let i = 0; i < scales.length; i++) {
  const scale: number = scales[i] ?? 1;
  const ctx = await browser.newContext({
    viewport: { width: 660, height: 400 },
    deviceScaleFactor: scale,
  });
  const tab = await ctx.newPage();
  await tab.goto(page);
  await tab.evaluate(() => document.fonts.ready);
  const png = join(scratch, `bg@${String(scale)}x.png`);
  await tab.screenshot({ path: png });
  pngs[i] = png;
  await ctx.close();
}
await browser.close();

if (process.platform === "darwin") {
  execFileSync("tiffutil", ["-cathidpicheck", ...pngs, "-out", out]);
} else {
  // Each frame keeps its own density, so Finder takes the 144 dpi one as the 2x image.
  execFileSync("convert", [
    ...[
      "(",
      pngs[0],
      "-set",
      "units",
      "PixelsPerInch",
      "-set",
      "density",
      "72",
      ")",
    ],
    ...[
      "(",
      pngs[1],
      "-set",
      "units",
      "PixelsPerInch",
      "-set",
      "density",
      "144",
      ")",
    ],
    "-compress",
    "lzw",
    out,
  ]);
}
rmSync(scratch, { recursive: true });
console.log(`wrote ${out}`);
