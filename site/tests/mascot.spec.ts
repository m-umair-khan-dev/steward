// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-11 (P6-T35): the Steward shows up where it helps you take the next
// step: after a download (with the install steps for that file), when a
// search finds nothing (with words to try), and on a missing page (with the
// way back). It stands still with reduced motion.
import { expect, test } from "@playwright/test";

test("once the download has started the Steward celebrates, full screen, then points to the install steps", async ({ page, context }) => {
  await context.route("**/releases/download/**", (route) => route.abort());
  await page.goto("download/");
  const cele = page.getByRole("dialog", { name: "Ready to go! Your download has started." });
  await expect(cele).toBeHidden();
  const arch = page.locator(".dl-arch a.dl-go");
  const [file, asked] = await Promise.all([context.waitForEvent("page"), context.waitForEvent("request", (r) => r.url().includes("/releases/download/")), arch.click()]);
  expect(asked.url()).toMatch(/steward-file-manager-.*\.pkg\.tar\.zst$/);
  await file.close();
  await expect(cele).toBeVisible();
  await expect(cele).toHaveClass(/dl-arch/);
  await expect(cele.locator(".dl-cele-label")).toHaveText("Arch · pacman");
  await expect(cele.locator(".dl-cele-file")).toHaveText(/^steward-file-manager-.*\.pkg\.tar\.zst$/);
  await expect(cele.locator(".steward-mascot.pose-deliver")).toBeVisible();
  await expect(cele.locator(".dl-cele-bits i").first()).toBeAttached();
  const next = cele.getByRole("link", { name: "How to install it" });
  await expect(next).toBeFocused();
  await expect(next).toHaveAttribute("href", "#arch");
  // Esc goes back to the button; the next step opens the right install steps.
  await page.keyboard.press("Escape");
  await expect(cele).toBeHidden();
  await expect(arch).toBeFocused();
  const deb = page.locator(".dl-ubuntu a.dl-go").first();
  const [file2] = await Promise.all([context.waitForEvent("page"), deb.click()]);
  await file2.close();
  await expect(cele).toBeVisible();
  await expect(cele).toHaveClass(/dl-ubuntu/);
  await cele.getByRole("link", { name: "How to install it" }).click();
  await expect(cele).toBeHidden();
  await expect(page.locator("#in-deb")).toBeVisible();
});

test("a blocked download tab gets no celebration", async ({ page, context }) => {
  await context.route("**/releases/download/**", (route) => route.fulfill({ body: "file" }));
  await page.addInitScript(() => { window.open = () => null; });
  await page.goto("download/");
  await page.locator(".dl-snap a.dl-go").click();
  await page.waitForURL(/\.snap$/);
  expect(page.url()).toMatch(/steward_.*_amd64\.snap$/);
});

test("a search that finds nothing gets the Steward and words to try", async ({ page }) => {
  await page.goto("search/?q=zqxjvbnonsense");
  const empty = page.locator(".sx-empty");
  await expect(empty).toBeVisible({ timeout: 15000 });
  await expect(empty).toContainText("Nothing found for “zqxjvbnonsense”");
  await expect(empty.locator(".steward-mascot.pose-search")).toBeVisible();
  await empty.getByRole("button", { name: "tidy" }).click();
  await expect(page.locator("#search .pagefind-ui__result").first()).toBeVisible({ timeout: 15000 });
  await expect(empty).toBeHidden();
});

test("a missing page shows the Steward with a missing layer, and the way back", async ({ page }) => {
  const response = await page.goto("no-such-page/");
  expect(response?.status()).toBe(404);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("This page isn’t in any folder");
  await expect(page.locator(".lost .steward-mascot.pose-lost .m-missing")).toBeVisible();
  await expect(page.getByRole("link", { name: "Open the guide" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Search for it" })).toBeVisible();
});

test("with reduced motion the Steward stands still everywhere", async ({ browser }) => {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  const page = await context.newPage();
  await page.goto("no-such-page/");
  expect(await page.locator(".lost").evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await page.goto("search/?q=zqxjvbnonsense");
  await expect(page.locator(".sx-empty")).toBeVisible({ timeout: 15000 });
  expect(await page.locator(".sx-empty").evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await context.route("**/releases/download/**", (route) => route.abort());
  await page.goto("download/");
  const [file] = await Promise.all([context.waitForEvent("page"), page.locator(".dl-flatpak a.dl-go").click()]);
  await file.close();
  const cele = page.locator(".dl-cele");
  await expect(cele).toBeVisible();
  expect(await cele.locator(".dl-cele-bits i").count()).toBe(0);
  expect(await cele.evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await context.close();
});
