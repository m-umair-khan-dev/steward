// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-13 (P14-T77): the homepage's screenshots. Every picture in the "Up
// close" panels and the gallery loads, in the light and the dark style,
// the release's own panel is there, the gallery's Previous and Next buttons
// step one picture at a time and say where you are, and without script the
// gallery still scrolls (the buttons stay hidden).
import { expect, test } from "@playwright/test";

for (const scheme of ["light", "dark"] as const) {
  test(`every screenshot loads in the ${scheme} style`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto("");
    const spot = page.locator(".spot");
    for (const tab of await spot.getByRole("tab").all()) {
      await tab.click();
      const shown = spot.locator('[role="tabpanel"]:visible img.shot:visible');
      for (const img of await shown.all()) {
        await img.scrollIntoViewIfNeeded();
        await expect.poll(() => img.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0),
          { message: await img.getAttribute("src") ?? "" }).toBe(true);
      }
    }
  });
}

test("the release has its own panel, and the gallery steps one picture at a time", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("");
  const spot = page.locator(".spot");
  await expect(spot.getByRole("tab", { name: /^New in \d+\.\d+$/ })).toBeVisible();
  await spot.getByRole("tab", { name: "Screenshots" }).click();
  const count = page.locator(".gallery-count");
  const total = await page.locator(".gallery figure").count();
  await expect(count).toHaveText(`1 / ${total}`);
  await expect(page.getByRole("button", { name: "Previous screenshot" })).toBeDisabled();
  await page.getByRole("button", { name: "Next screenshot" }).click();
  await expect(count).toHaveText(`2 / ${total}`);
  await page.getByRole("button", { name: "Previous screenshot" }).click();
  await expect(count).toHaveText(`1 / ${total}`);
  // The pictures new in this release say so.
  await expect(page.locator(".gallery .shot-new").first()).toBeVisible();
});

test.describe("without script", () => {
  test.use({ javaScriptEnabled: false });
  test("the gallery still scrolls and the buttons stay hidden", async ({ page }) => {
    await page.goto("");
    await expect(page.locator(".gallery-nav")).toBeHidden();
    const scrolls = await page.locator(".gallery").evaluate((g) => g.scrollWidth > g.clientWidth);
    expect(scrolls).toBe(true);
  });
});
