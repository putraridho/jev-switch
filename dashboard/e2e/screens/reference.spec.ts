// The Usage screens against frozen design references (e2e/reference/README.md). Unlike the
// baselines these are never regenerated, so a screen that drifted from its design fails here
// even after its baseline was refreshed from the drifted app. Looser than a baseline: the
// references guard the look, not every antialiased pixel.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { openShot, shots } from "./_harness/usage-shots";

/** The screens with a reference picture. */
const referenced = [
  "overview-wide",
  "overview-compact-dark",
  "provider-wide-dark",
];

/** How far one channel may be off (0-255) before a pixel counts as different. */
const CHANNEL_TOLERANCE = 40;
/** The share of pixels that may differ. In the pinned image an unchanged screen differs by
 * nothing; the 3D drift these guard against moved about 2.8% of the wide overview. */
const MAX_DIFFERENT = 0.008;

const folder = join(import.meta.dirname, "..", "reference");

test.skip(
  process.env["FLASHBOARD_SNAPSHOTS"] !== "ci",
  "references are taken in CI's pinned Playwright image",
);

for (const shot of shots.filter((s) => referenced.includes(s.name))) {
  test(`reference: ${shot.name}`, async ({ page }) => {
    const reference = readFileSync(join(folder, `${shot.name}.png`)).toString(
      "base64",
    );
    await openShot(page, shot);
    const actual = (await page.screenshot({ fullPage: true })).toString(
      "base64",
    );
    // Compared on a blank page (the app's CSP refuses data: pictures), pixel by pixel.
    const blank = await page.context().newPage();
    const result = await blank.evaluate(
      async (input: {
        reference: string;
        actual: string;
        tolerance: number;
      }): Promise<{ sameSize: boolean; share: number }> => {
        const pixels = async (
          b64: string,
        ): Promise<{ w: number; h: number; data: Uint8ClampedArray }> => {
          const bitmap = await createImageBitmap(
            await (await fetch(`data:image/png;base64,${b64}`)).blob(),
          );
          const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
          const context = canvas.getContext("2d");
          if (context === null) throw new Error("no 2d context");
          context.drawImage(bitmap, 0, 0);
          return {
            w: bitmap.width,
            h: bitmap.height,
            data: context.getImageData(0, 0, bitmap.width, bitmap.height).data,
          };
        };
        const a = await pixels(input.reference);
        const b = await pixels(input.actual);
        if (a.w !== b.w || a.h !== b.h) return { sameSize: false, share: 1 };
        let different = 0;
        for (let i = 0; i < a.data.length; i += 4) {
          for (let c = 0; c < 3; c++) {
            if (
              Math.abs((a.data[i + c] ?? 0) - (b.data[i + c] ?? 0)) >
              input.tolerance
            ) {
              different++;
              break;
            }
          }
        }
        return { sameSize: true, share: different / (a.w * a.h) };
      },
      { reference, actual, tolerance: CHANNEL_TOLERANCE },
    );
    await blank.close();
    await test.info().attach(`${shot.name}-actual.png`, {
      body: Buffer.from(actual, "base64"),
      contentType: "image/png",
    });
    expect(
      result.sameSize,
      "the screen's size changed from its reference",
    ).toBe(true);
    expect(result.share).toBeLessThanOrEqual(MAX_DIFFERENT);
  });
}
