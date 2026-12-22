// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-10 (P6-T34): the bell beside the theme button lists new versions and
// what's new on the website; reading clears it; the newest one shows as an
// announcement until closed; notifications are only on when the visitor
// turns them on, the Steward rings its bell then, and later news arrives as
// a notification; the same news is a feed.
import { expect, test, type Page } from "@playwright/test";

async function freshVisitor(page: Page) {
  // Everything unread, whatever today's date.
  await page.addInitScript(() => { if (!sessionStorage.getItem("primed")) { localStorage.setItem("news-seen", "[]"); localStorage.setItem("news-told", "[]"); sessionStorage.setItem("primed", "1"); } });
}

test("the bell counts what is new, lists it, and clears once read", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await freshVisitor(page);
  await page.goto("./");
  const { items } = await (await page.request.get("news.json")).json();
  expect(items.length).toBeGreaterThan(1);
  expect(items.some((i: { kind: string }) => i.kind === "version")).toBe(true);
  expect(items.some((i: { kind: string }) => i.kind === "site")).toBe(true);

  const bell = page.locator("#news-toggle");
  await expect(bell).toBeVisible();
  await expect(bell).toHaveAccessibleName(`News, ${items.length} new`);
  await expect(bell.locator(".news-count")).toHaveText(items.length > 9 ? "9+" : String(items.length));

  await bell.click();
  const panel = page.getByRole("dialog", { name: "News" });
  await expect(panel).toBeVisible();
  await expect(panel.locator(".news-item")).toHaveCount(items.length);
  await expect(panel.locator(".news-item").first()).toContainText(items[0].title);
  await expect(panel.locator(".news-new").first()).toBeVisible();
  await expect(bell.locator(".news-count")).toBeHidden();

  // Newest first, also between versions out on the same day.
  const titles = await panel.locator(".news-title").allTextContents();
  expect(titles).toEqual(items.map((i: { title: string }) => i.title));
  const versions = items.filter((i: { kind: string }) => i.kind === "version").map((i: { id: string }) => i.id.slice(1).split(".").map(Number));
  for (let k = 1; k < versions.length; k++) expect(versions[k - 1][0] * 1e6 + versions[k - 1][1] * 1e3 + versions[k - 1][2]).toBeGreaterThan(versions[k][0] * 1e6 + versions[k][1] * 1e3 + versions[k][2]);
  // The title and Notify me stay in view; only the list scrolls.
  const toggle = panel.getByRole("switch", { name: /Notify me/ });
  await expect(toggle).toBeInViewport();
  await panel.locator(".news-list").evaluate((l) => { l.scrollTop = l.scrollHeight; });
  await expect(toggle).toBeInViewport();
  await expect(panel.getByRole("heading", { name: "News" })).toBeInViewport();
  await page.keyboard.press("Escape");
  await expect(panel).toBeHidden();
  await expect(bell).toBeFocused();
  await expect(bell).toHaveAccessibleName("News");
  await page.reload();
  await expect(page.locator("#news-toggle .news-count")).toBeHidden();
  await page.locator("#news-toggle").click();
  await expect(page.locator(".news-new")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("the newest news shows as an announcement until it is closed", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-23T10:00:00Z"));
  await freshVisitor(page);
  await page.goto("docs/");
  const { items } = await (await page.request.get("news.json")).json();
  const strip = page.getByRole("region", { name: "Announcement" });
  if (Date.parse("2026-12-23") - Date.parse(items[0].date) > 14 * 86400000) test.skip(true, "no news in the last fortnight of the fixed date");
  await expect(strip).toBeVisible();
  await expect(strip).toContainText(items[0].title);
  await strip.getByRole("button", { name: "Close the announcement" }).click();
  // The next unread one from the fortnight may take its place.
  await expect(strip).not.toContainText(items[0].title);
  await page.reload();
  await expect(strip).not.toContainText(items[0].title);
});

test("notifications: off until turned on, the Steward rings, and later news arrives as a notification", async ({ browser }) => {
  const context = await browser.newContext();
  await context.grantPermissions(["notifications"]);
  const page = await context.newPage();
  // Record what would be shown instead of showing it; the browser grants.
  await page.addInitScript(() => {
    const shown: unknown[] = [];
    (window as any).shown = shown;
    const Fake: any = function (this: any, title: string, options: { body?: string; tag?: string }) {
      shown.push({ title, body: options?.body, tag: options?.tag });
      this.close = () => {};
    };
    Fake.permission = "granted";
    Fake.requestPermission = () => Promise.resolve("granted");
    (window as any).Notification = Fake;
  });
  await page.goto("./");
  await page.locator("#news-toggle").click();
  const toggle = page.getByRole("switch", { name: /Notify me/ });
  await expect(toggle).not.toBeChecked();
  expect(await page.evaluate(() => (window as any).shown.length)).toBe(0);

  await page.locator(".news-switch").click();
  await expect(toggle).toBeChecked();
  const cheer = page.locator(".news-cheer");
  await expect(cheer).toBeVisible();
  await expect(cheer).toContainText("Notifications are on");
  await expect(cheer.locator(".steward-mascot")).toBeVisible();
  await expect(page.getByRole("status")).toHaveText("Notifications are on.");
  // Only the "they're on" note: old news is not pushed at you.
  expect(await page.evaluate(() => (window as any).shown.map((s: { tag: string }) => s.tag))).toEqual(["news-on"]);

  await page.keyboard.press("Escape"); // closing the list marks it read
  // A deploy adds a new version; the next look at news.json tells you.
  await page.route("**/news.json", async (route) => {
    const json = await (await route.fetch()).json();
    json.items.unshift({ id: "v99.0.0", kind: "version", date: "2026-12-30", title: "Steward 99.0.0 is out", text: "Something new.", href: "/" });
    await route.fulfill({ json });
  });
  await page.reload();
  await expect.poll(() => page.evaluate(() => (window as any).shown.map((s: { tag: string }) => s.tag))).toEqual(["v99.0.0"]);
  await expect(page.locator("#news-toggle .news-count")).toHaveText("1");

  // Turned off, it stays off.
  await page.locator("#news-toggle").click();
  await page.locator(".news-switch").click();
  await expect(toggle).not.toBeChecked();
  expect(await page.evaluate(() => localStorage.getItem("news-notify"))).toBe("off");
  await context.close();
});

test("with reduced motion the Steward stands still, bell in hand", async ({ browser }) => {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  await context.grantPermissions(["notifications"]);
  const page = await context.newPage();
  await page.goto("./");
  await page.locator("#news-toggle").click();
  await page.locator(".news-switch").click();
  const cheer = page.locator(".news-cheer");
  await expect(cheer).toBeVisible();
  const moving = await cheer.evaluate((el) => el.getAnimations({ subtree: true }).length);
  expect(moving).toBe(0);
  await expect(cheer.locator(".m-bell")).toBeVisible();
  await context.close();
});

test("the news is also an Atom feed", async ({ page }) => {
  const res = await page.request.get("feed.xml");
  expect(res.ok()).toBe(true);
  const xml = await res.text();
  const { items } = await (await page.request.get("news.json")).json();
  expect(xml).toContain('<feed xmlns="http://www.w3.org/2005/Atom">');
  expect((xml.match(/<entry>/g) ?? []).length).toBe(items.length);
  expect(xml).toContain(`<title>${items[0].title}</title>`);
  await page.goto("./");
  await expect(page.locator('link[rel="alternate"][type="application/atom+xml"]')).toHaveAttribute("href", /feed\.xml$/);
});
