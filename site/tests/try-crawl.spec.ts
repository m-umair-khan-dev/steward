// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-18 (P14-T82), the Try page's crawl: every control on every screen of
// the demo, clicked. Two minutes of clicking and pictures: it runs in the
// second pass with the display checks (project "crawl"), so it does not
// share the machine with the timing tests (the Steward's cost on a slow
// phone measured it as the homepage's own cost when they ran together).
import { expect, test } from "@playwright/test";

test("every control on every screen does what it says", async ({ page }) => {
  // A walk over the whole demo: each control that leads somewhere shows
  // that screen (and Back returns), each one the browser does itself
  // (Back, Forward, Light, Dark, System) is marked as working, and every
  // other control says it is in Steward itself, by its name.
  test.setTimeout(600_000);
  type Spot = { name: string; to?: string; role: string; box: number[] };
  const doc: { start: string; states: Record<string, { spots: Spot[] }> } =
    await (await page.request.get("demo/demo.json")).json();
  await page.goto("try/");
  const demo = page.locator(".live-demo");
  const shot = demo.locator(".ld-shot");
  const at = (id: string) => expect(shot).toHaveAttribute("src", new RegExp(`/${id}-(light|dark)(@2x)?\\.webp$`));
  const spots = demo.locator(".ld-spot");
  const toast = demo.locator(".ld-toast");
  await at(doc.start);
  const seen = new Set<string>([doc.start]);
  let checked = 0;

  async function visit(id: string) {
    const list = doc.states[id].spots;
    await expect(spots).toHaveCount(list.length);
    for (let i = 0; i < list.length; i++) {
      const spot = list[i];
      const el = spots.nth(i);
      await expect(el).toHaveAttribute("data-name", spot.name);
      if (spot.to) {
        await expect(el).toHaveClass(/\bgo\b/);
        continue;
      }
      const label = (await el.getAttribute("aria-label"))!;
      if (label.endsWith("(not in this demo)")) {
        await el.dispatchEvent("click");
        await expect(toast).toHaveText(`“${spot.name}” works in Steward itself. Download it to try everything.`);
      } else {
        // Back, Forward and the styles: tried on their own below.
        expect(["Back", "Forward", "Light", "Dark", "System", "Follow System Style"]).toContain(spot.name);
        await expect(el).toHaveClass(/\bgo\b/);
      }
      checked++;
    }
    // Each place it leads, once per name.
    const done = new Set<string>();
    for (let i = 0; i < list.length; i++) {
      const spot = list[i];
      if (!spot.to || done.has(`${spot.name}>${spot.to}`)) continue;
      done.add(`${spot.name}>${spot.to}`);
      await spots.nth(i).dispatchEvent("click");
      await at(spot.to);
      checked++;
      if (!seen.has(spot.to)) {
        seen.add(spot.to);
        await visit(spot.to);
      }
      await demo.locator(".ld-tools").getByRole("button", { name: "Back", exact: true }).click();
      await at(id);
    }
  }

  await visit(doc.start);
  // Every screen the demo has can be reached by clicking.
  expect([...seen].sort()).toEqual(Object.keys(doc.states).sort());
  expect(checked).toBeGreaterThan(500);
});
