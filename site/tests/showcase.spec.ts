// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-15 (P14-T79): "Up close" on the home page.
// - Your colours shows the light and the dark capture together, the divider
//   sweeps across on its own (motion on) and then follows the slider, which
//   the keyboard moves too.
// - The chosen tab's pill glides to the tab picked.
// - A screenshot opens large in a viewer; the arrows and buttons step through
//   the rest, Escape closes it and focus returns to the picture.
// - With motion off nothing sweeps, and the viewer still works.
import { expect, test } from "@playwright/test";

const split = (page) => page.locator("[data-compare]").evaluate((el) => parseFloat(getComputedStyle(el).getPropertyValue("--split")));

test("your colours shows light and dark, sweeping once, then following the slider", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("");
  await page.evaluate(() => {
    document.documentElement.dataset.motion = "on";
    // Record every position the divider takes, from before the tab opens.
    const box = document.querySelector("[data-compare]") as HTMLElement;
    const w = window as unknown as { splits: number[] };
    w.splits = [];
    new MutationObserver(() => w.splits.push(parseFloat(box.style.getPropertyValue("--split"))))
      .observe(box, { attributes: true, attributeFilter: ["style"] });
  });
  const spot = page.locator(".spot");
  await spot.getByRole("tab", { name: "Your colours" }).click();
  const box = page.locator("[data-compare]");
  await box.scrollIntoViewIfNeeded();
  await expect(box.locator("img.tc-light")).toBeVisible();
  await expect(box.locator("img.tc-dark")).toBeVisible();
  // The sweep reaches all light and all dark, then settles in the middle.
  await expect.poll(() => page.evaluate(() => {
    const s = (window as unknown as { splits: number[] }).splits;
    return s.some((v) => v >= 97) && s.some((v) => v <= 3);
  }), { timeout: 8000 }).toBe(true);
  await expect.poll(() => split(page), { timeout: 5000 }).toBe(50);

  const slider = page.getByRole("slider", { name: /Light and dark/ });
  await slider.focus();
  await page.keyboard.press("End");
  await expect.poll(() => split(page)).toBe(100);
  await expect(slider).toHaveAttribute("aria-valuetext", "All light");
  await page.keyboard.press("Home");
  await expect.poll(() => split(page)).toBe(0);
  await expect(slider).toHaveAttribute("aria-valuetext", "All dark");
});

test("the chosen pill glides to the tab picked", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("");
  const glide = page.locator(".spot .pill-glide");
  const tab = page.locator(".spot").getByRole("tab", { name: "Screenshots" });
  await tab.click();
  await expect.poll(async () => {
    const g = await glide.boundingBox(), t = await tab.boundingBox();
    return g && t ? Math.round(Math.abs(g.x - t.x) + Math.abs(g.width - t.width)) : 999;
  }).toBeLessThanOrEqual(1);
});

for (const motion of ["on", "off"] as const) {
  test(`a screenshot opens large and steps through the rest (motion ${motion})`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("");
    await page.evaluate((m) => { document.documentElement.dataset.motion = m; }, motion);
    await page.locator(".spot").getByRole("tab", { name: "Screenshots" }).click();
    const total = await page.locator(".gallery figure").count();
    const first = page.getByRole("button", { name: /^View larger: / }).first();
    await first.click();
    const viewer = page.getByRole("dialog");
    await expect(viewer).toBeVisible();
    await expect(viewer.locator(".lb-count")).toHaveText(`1 / ${total}`);
    const img = viewer.locator(".lb-img");
    // Sharp: as many pixels as it is drawn with. (Under srcset the browser
    // reports naturalWidth divided by the density it chose.)
    await expect.poll(() => img.evaluate((i: HTMLImageElement) =>
      i.complete && i.naturalWidth >= i.getBoundingClientRect().width - 1)).toBe(true);
    expect(await img.evaluate((i: HTMLImageElement) => i.getBoundingClientRect().width)).toBeGreaterThan(1000);
    await page.keyboard.press("ArrowRight");
    await expect(viewer.locator(".lb-count")).toHaveText(`2 / ${total}`);
    await viewer.getByRole("button", { name: "Next screenshot" }).click();
    await expect(viewer.locator(".lb-count")).toHaveText(`3 / ${total}`);
    await viewer.getByRole("button", { name: "Previous screenshot" }).click();
    await expect(viewer.locator(".lb-count")).toHaveText(`2 / ${total}`);
    await expect(viewer.locator(".lb-caption")).not.toBeEmpty();
    await page.keyboard.press("Escape");
    await expect(viewer).toBeHidden();
    // Back on the picture it was showing, with focus there.
    await expect(page.locator(".gallery-count")).toHaveText(`2 / ${total}`);
    await expect(page.locator(".gallery figure").nth(1).locator(".shot-zoom")).toBeFocused();
  });
}

test("without motion the divider does not sweep", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("");
  await page.locator(".spot").getByRole("tab", { name: "Your colours" }).click();
  const box = page.locator("[data-compare]");
  await box.scrollIntoViewIfNeeded();
  await expect(box).toBeInViewport({ ratio: 0.6 });
  // The sweep would start on the first frame after the picture is in view.
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await expect(box).not.toHaveClass(/tc-sweeping/);
  expect(await split(page)).toBe(50);
});
