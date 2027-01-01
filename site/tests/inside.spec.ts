// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-12 (P14-T72): the Inside page. Its sections are reachable from the
// rail, the Steward inspector holds the tool for the section in view and
// never takes clicks, the logos are the tools' own files, the side note
// says the observability code is in development builds only, and the two
// demos work. With reduced motion everything is shown finished.
import { expect, test } from "@playwright/test";

test("the rail follows the sections and the inspector swaps its tool", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("inside/");
  const rail = page.getByRole("navigation", { name: "On this page" });
  const steward = page.locator(".ix-steward");
  await expect(steward).toHaveAttribute("aria-hidden", "true");
  await expect(steward).toHaveCSS("pointer-events", "none");
  await expect(steward).toHaveAttribute("data-tool", "focus");
  for (const [name, tool] of [["Performance", "watch"], ["Observability", "lens"], ["Privacy", "lock"], ["Reliability", "clip"], ["Check it yourself", "point"]]) {
    await rail.getByRole("link", { name }).click();
    await expect(steward).toHaveAttribute("data-tool", tool);
    await expect(rail.getByRole("link", { name })).toHaveAttribute("aria-current", "location");
  }
});

test("the logos are the tools' own, and the side note says development builds only", async ({ page }) => {
  await page.goto("inside/");
  for (const name of ["OpenTelemetry", "Jaeger", "Prometheus", "Grafana", "Rust"]) {
    const logo = page.getByRole("img", { name, exact: true });
    await logo.scrollIntoViewIfNeeded();
    // Wait for each picture to load, with a time limit.
    await expect.poll(() => logo.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0), { message: `${name} loads` }).toBe(true);
  }
  const note = page.getByRole("note", { name: "Development builds only" });
  await expect(note).toContainText("not part of the Steward you install");
  await expect(note).toContainText("observe");
});

test("the toolbar demo tells what a screen reader hears, and stronger contrast reaches 7:1", async ({ page }) => {
  await page.goto("inside/");
  await page.getByRole("button", { name: "Back" }).focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(page.locator(".ix-readout-text")).toHaveText("Grid view · toggle button · pressed");
  const text = page.locator('.ix-ratio[data-of="text"]');
  expect(parseFloat((await text.textContent())!)).toBeGreaterThanOrEqual(4.5);
  await page.getByRole("switch", { name: "Stronger contrast" }).click();
  await expect(page.getByRole("switch", { name: "Stronger contrast" })).toHaveAttribute("aria-checked", "true");
  expect(parseFloat((await text.textContent())!)).toBeGreaterThanOrEqual(7);
  await expect(page.locator('.ix-level[data-of="text"]')).toHaveText("AAA");
});

test("with reduced motion the numbers and bars are shown finished", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("inside/");
  const first = page.locator(".ix-count").first();
  await first.scrollIntoViewIfNeeded();
  await expect(first).toHaveText("0.29");
  const bar = page.locator(".ix-bar.now").first();
  expect(await bar.evaluate((el) => getComputedStyle(el).transform)).toBe("none");
});
