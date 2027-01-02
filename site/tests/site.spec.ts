// E6-08: Steward's website. The landing page loads without errors and shows
// every feature's animation with a name; the theme and motion buttons work
// and are remembered; reduced motion starts still with everything visible;
// animations play only on screen; search finds the guide; the download page
// offers a .deb for each Ubuntu release; nothing scrolls sideways on a phone.
import { expect, test } from "@playwright/test";

test("the landing page loads cleanly with every feature animation named", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
  await page.goto("./");
  await expect(page.getByRole("heading", { level: 1 })).toContainText("calm and in order");
  await expect(page.getByRole("img", { name: /Steward tidies a messy Downloads folder/ })).toBeVisible();
  const demos = page.locator(".bento .demo");
  await expect(demos).toHaveCount(13);
  for (const label of await demos.evaluateAll((els) => els.map((e) => e.getAttribute("aria-label")))) {
    expect(label).toMatch(/^Animation: /);
  }
  expect(errors).toEqual([]);
});

test("the AI page shows both optional features, honestly, and its scenes rest when paused", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("ai/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("AI that asks first");
  await expect(page.getByText("Search by meaning · in 1.9")).toBeVisible();
  await expect(page.getByRole("img", { name: /^Animation: an AI assistant reaches Steward/ })).toBeVisible();
  await expect(page.getByRole("img", { name: /^Animation: typing “pdf from last week/ })).toBeVisible();
  // With motion off the log is all there to read.
  await expect(page.getByText("✕ REFUSED · secret file")).toBeVisible();
  // Search by meaning rests on its result: no word matches, three by meaning.
  const meaning = page.getByRole("img", { name: /^Animation: typing “rental contract” finds no file by its words/ });
  await expect(meaning).toBeVisible();
  await expect(meaning.locator(".sm-results li")).toHaveText([/Lease agreement\.pdf/, /Mietvertrag 2025\.pdf/, /Tenancy terms\.odt/]);
  await expect(meaning.locator(".sm-results li").first()).toHaveCSS("opacity", "1");
  await expect(page.getByText("Steward guards its own door")).toBeVisible();
  expect(errors).toEqual([]);
  // The home page's band leads here.
  await page.goto("./");
  await page.getByRole("link", { name: "Explore the AI features" }).click();
  await expect(page).toHaveURL(/\/ai\/$/);
});

test("the click-through demo is the real window and its controls lead somewhere", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
  await page.goto("try/");
  const demo = page.locator(".live-demo");
  await expect(demo.locator(".ld-title b")).toHaveText("Your home folder");
  await expect(demo.locator(".ld-shot")).toHaveAttribute("src", /home-(light|dark)\.webp$/);
  // Every control in the picture is a button with its own name.
  expect(await demo.locator(".ld-spot").count()).toBeGreaterThan(20);
  // A folder in the sidebar opens it; Escape comes back.
  await demo.getByRole("button", { name: "Documents", exact: true }).first().click();
  await expect(demo.locator(".ld-title b")).toHaveText("A folder as cards");
  await demo.getByRole("button", { name: "List", exact: true }).first().click();
  await expect(demo.locator(".ld-title b")).toHaveText("List view");
  await page.keyboard.press("Escape");
  await expect(demo.locator(".ld-title b")).toHaveText("A folder as cards");
  // A control the demo does not follow says so instead of doing nothing.
  await demo.getByRole("button", { name: /^Minimize \(not in this demo\)$/ }).first().click();
  await expect(demo.locator(".ld-toast")).toContainText("works in Steward itself");
  await demo.getByRole("button", { name: "Start again" }).click();
  await expect(demo.locator(".ld-title b")).toHaveText("Your home folder");
  expect(errors).toEqual([]);
});

test("the demo's tour: chapters, Next stop, Show me where, and Back after a jump", async ({ page }) => {
  // E6-16 (P14-T81).
  await page.goto("try/");
  const demo = page.locator(".live-demo");
  await expect(demo.locator(".ld-title b")).toHaveText("Your home folder");
  await expect(demo.locator(".ld-progress")).toHaveText(/^1 of \d+ screens seen$/);
  const browse = demo.locator(".ld-chapter").first();
  await expect(browse).toHaveAttribute("aria-current", "step");
  // Next stop walks the tour in order.
  await demo.getByRole("button", { name: "Next stop", exact: true }).click();
  await expect(demo.locator(".ld-title b")).toHaveText("A folder as cards");
  await expect(demo.locator(".ld-progress")).toHaveText(/^2 of \d+ screens seen$/);
  // A chapter jumps to its first screen not seen yet, and Back still works.
  await demo.getByRole("button", { name: /^Tidy: 0 of 2 screens seen$/ }).click();
  await expect(demo.locator(".ld-title b")).toHaveText("A messy Downloads");
  await expect(demo.locator(".ld-chapter").nth(2)).toHaveAttribute("aria-current", "step");
  await demo.locator(".ld-tools").getByRole("button", { name: "Back", exact: true }).click();
  await expect(demo.locator(".ld-title b")).toHaveText("Your home folder");
  // Show me where outlines what leads on, and says it is on.
  const reveal = demo.getByRole("button", { name: "Show me where", exact: true });
  await reveal.click();
  await expect(reveal).toHaveAttribute("aria-pressed", "true");
  await expect(demo.locator(".ld-spots")).toHaveClass(/ld-show/);
  // What was seen stays seen on the next visit.
  await page.reload();
  await expect(demo.locator(".ld-progress")).toHaveText(/^3 of \d+ screens seen$/);
});

// E6-18 (P14-T82): the Try page end to end. Show me where leads through
// the whole tour one control at a time; every photo opens; the window's
// Back and Forward, its light and dark style and its colours work.
test.describe("the Try page, end to end", () => {
  const title = (page) => page.locator(".live-demo .ld-title b");
  const spot = (page, name: string) => page.locator(`.live-demo .ld-spot[data-name="${name}"]`).first();

  test("Show me where leads through every screen of the tour, one control at a time", async ({ page }) => {
    await page.goto("try/");
    const demo = page.locator(".live-demo");
    await expect(title(page)).toHaveText("Your home folder");
    await demo.getByRole("button", { name: "Show me where", exact: true }).click();
    const coach = demo.locator(".ld-coach");
    await expect(coach).toBeVisible();
    await expect(demo.locator(".ld-ckick")).toHaveText(/^Browse · 2 of 4$/);
    await expect(demo.locator(".ld-cdo")).toHaveText("Click “Documents”");
    await expect(demo.locator(".ld-cwhy")).toHaveText("to see “A folder as cards”");
    await expect(demo.locator(".ld-coach-say")).toHaveText("Next: Documents, for “A folder as cards”.");
    // The spotlight sits on the control it names.
    const next = demo.locator(".ld-spot.next");
    await expect(next).toHaveCount(1);
    await expect(next).toHaveAttribute("data-name", "Documents");
    // Follow it to the end: each press is the one it shows.
    const over = demo.locator(".ld-coach[hidden]");
    for (let i = 0; i < 40; i++) {
      // The next control is marked, or the tour is over.
      await expect(next.or(over)).toHaveCount(1);
      if (await over.count()) break;
      const before = await title(page).textContent();
      const name = (await demo.locator(".ld-cdo").textContent())!.slice(7, -1);
      await expect(next).toHaveAttribute("data-name", name);
      await next.click();
      await expect(title(page)).not.toHaveText(before!);
    }
    await expect(coach).toBeHidden();
    await expect(demo.locator(".ld-coach-say")).toHaveText("You have seen every screen of the tour.");
    await expect(demo.locator(".ld-progress")).toHaveText("You have seen every screen in the demo.");
    await expect(demo.getByRole("button", { name: "Show me where", exact: true })).toHaveAttribute("aria-pressed", "false");
  });

  test("every photo opens in Peek, and every ⋮ opens its properties", async ({ page }) => {
    await page.goto("try/");
    await expect(title(page)).toHaveText("Your home folder");
    await spot(page, "Pictures").click();
    await spot(page, "Holiday 2026").click();
    await expect(title(page)).toHaveText("Photos as thumbnails");
    for (const n of [4100, 4101, 4102, 4103, 4104]) {
      await spot(page, `IMG_${n}.jpg`).click();
      await expect(title(page)).toHaveText("Peek");
      await page.keyboard.press("Escape");
      await expect(title(page)).toHaveText("Photos as thumbnails");
      await spot(page, `More for IMG_${n}.jpg`).click();
      await expect(title(page)).toHaveText("Properties");
      await page.keyboard.press("Escape");
      await expect(title(page)).toHaveText("Photos as thumbnails");
    }
    // None of them says it is not in the demo.
    await expect(page.locator('.ld-spot[aria-label$="(not in this demo)"][data-name^="IMG_"]')).toHaveCount(0);
  });

  test("the window's Back and Forward, its light and dark style, and its colours", async ({ page }) => {
    await page.goto("try/");
    await expect(title(page)).toHaveText("Your home folder");
    const shot = page.locator(".live-demo .ld-shot");
    await spot(page, "Documents").click();
    await expect(title(page)).toHaveText("A folder as cards");
    await spot(page, "Back").click();
    await expect(title(page)).toHaveText("Your home folder");
    await spot(page, "Forward").click();
    await expect(title(page)).toHaveText("A folder as cards");
    // Dark in the main menu: the demo goes dark, the page does not.
    await spot(page, "Main menu").click();
    await expect(title(page)).toHaveText("The main menu");
    await spot(page, "Dark").click();
    await expect(shot).toHaveAttribute("src", /-dark(@2x)?\.webp$/);
    await expect(page.locator("html")).not.toHaveAttribute("data-theme", "dark");
    await spot(page, "Light").click();
    await expect(shot).toHaveAttribute("src", /-light(@2x)?\.webp$/);
    // A colour in Preferences › Appearance shows the page in that colour.
    await spot(page, "Preferences").click();
    await expect(title(page)).toHaveText("Preferences");
    await spot(page, "Appearance").click();
    await expect(title(page)).toHaveText("Appearance");
    await spot(page, "Blue").click();
    await expect(title(page)).toHaveText("Appearance: Blue");
    await expect(shot).toHaveAttribute("src", /accent-blue-light(@2x)?\.webp$/);
    await spot(page, "Aubergine").click();
    await expect(title(page)).toHaveText("Appearance");
  });

  test("every place that leads on can be seen whole in its picture", async ({ page }) => {
    // A link cut off by the window's edge (Tidy Downloads… under the status
    // bar, until P14-T82) would have Show me where point at a sliver.
    const doc = await (await page.request.get("demo/demo.json")).json();
    const cut: string[] = [];
    for (const [id, state] of Object.entries<any>(doc.states)) {
      for (const spot of state.spots) {
        const [x, y, w, h] = spot.box;
        if (spot.to && (x + w >= doc.width - 1 || y + h >= doc.height - 1 || h < 12)) cut.push(`${id}: ${spot.name}`);
      }
    }
    expect(cut).toEqual([]);
  });

  test("the window fits the screen, on laptops at any scale and after a zoom", async ({ browser }) => {
    // P14-T83: the owner's Latitude 7420 at 150 % (1280 x 585 in the
    // browser) had the window run off the bottom.
    const context = await browser.newContext({ viewport: { width: 1920, height: 947 } });
    const page = await context.newPage();
    await page.goto("try/");
    await expect(title(page)).toHaveText("Your home folder");
    const demo = page.locator(".live-demo");
    // Measured without checking, so a wait can try again until the window
    // has been fitted to the new size.
    const measure = async () => {
      // At once: the site scrolls smoothly otherwise.
      await demo.evaluate((el) => el.scrollIntoView({ behavior: "instant" }));
      return page.evaluate(() => {
        const frame = document.querySelector(".ld-frame")!.getBoundingClientRect();
        const header = document.querySelector("header.top")!.getBoundingClientRect();
        const demo = document.querySelector<HTMLElement>(".live-demo")!;
        return { top: frame.top, bottom: frame.bottom, width: frame.width, below: header.bottom, height: innerHeight,
          rail: demo.classList.contains("ld-rail"), room: demo.clientWidth };
      });
    };
    const fits = async () => {
      const r = await measure();
      expect(r.top, "the window starts below the header").toBeGreaterThanOrEqual(r.below - 1);
      expect(r.bottom, "the whole window is on screen").toBeLessThanOrEqual(r.height + 1);
      return r;
    };
    // A 1080p window: the tour above the window, as before, and the window
    // large: at least the 72 % of the demo's width below which the tour goes
    // beside it (the width itself depends on the fonts' heights).
    let r = await fits();
    expect(r.rail).toBe(false);
    expect(r.width).toBeGreaterThanOrEqual(r.room * 0.72 - 1);
    // The same page, now a 14" laptop at 150 % (or zoomed in): the tour
    // goes beside the window and the window still fits.
    for (const [w, h] of [[1280, 585], [1366, 633], [1536, 730]]) {
      await page.setViewportSize({ width: w, height: h });
      await expect.poll(async () => (await measure()).bottom).toBeLessThanOrEqual(h + 1);
      r = await fits();
      expect(r.width, `${w} x ${h}: still a usable window`).toBeGreaterThanOrEqual(600);
    }
    // Short: beside the tour, or above it and still that large.
    expect(r.rail || r.width >= r.room * 0.72 - 1).toBe(true);
    // And back: wide and tall again, above it again.
    await page.setViewportSize({ width: 1920, height: 947 });
    await expect(demo).not.toHaveClass(/ld-rail/);
    await fits();
    await context.close();
  });

  test("on a phone, the next place to go is the highlighted button", async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    const page = await context.newPage();
    await page.goto("try/");
    const demo = page.locator(".live-demo");
    await expect(title(page)).toHaveText("Your home folder");
    await demo.getByRole("button", { name: "Show me where", exact: true }).click();
    await expect(demo.locator(".ld-chip.next")).toHaveText("Documents");
    await expect(demo.locator(".ld-coach-say")).toBeVisible();
    await demo.locator(".ld-chip.next").click();
    await expect(title(page)).toHaveText("A folder as cards");
    await context.close();
  });
});

test("reviews invite one, and the coffee is a plain link with a free alternative", async ({ page }) => {
  await page.goto("./");
  const reviews = page.locator("#reviews");
  await expect(reviews.getByRole("heading", { name: "What people say" })).toBeVisible();
  await expect(reviews.getByRole("link", { name: "Write a review" }))
    .toHaveAttribute("href", "https://github.com/m-umair-khan-dev/steward/discussions/new?category=reviews");
  const coffee = reviews.getByRole("link", { name: "Buy me a coffee", exact: true });
  await expect(coffee).toHaveAttribute("href", "https://buymeacoffee.com/umairkhandev");
  // Leaving for GitHub or Buy Me a Coffee keeps the site open in its tab.
  await expect(reviews.getByRole("link", { name: "Write a review" })).toHaveAttribute("target", "_blank");
  await expect(coffee).toHaveAttribute("target", "_blank");
  // On a computer, the QR code is there to pay from a phone; it leads to the same page.
  await expect(reviews.getByRole("link", { name: /^QR code for Buy me a coffee/ }))
    .toHaveAttribute("href", "https://buymeacoffee.com/umairkhandev");
  await expect(reviews.getByText(/A star on GitHub/)).toBeVisible();
  // Beside it, monthly support on Patreon: a plain link, without tracking.
  const patreon = reviews.getByRole("link", { name: "Support monthly on Patreon" });
  await expect(patreon).toHaveAttribute("href", "https://www.patreon.com/StewardFileManager");
  await expect(patreon).toHaveAttribute("target", "_blank");
  await expect(patreon).toHaveAttribute("rel", /noopener/);
  await expect(page.locator("footer").getByRole("link", { name: /Patreon/ })).toHaveAttribute("href", "https://www.patreon.com/StewardFileManager");
  // On every page, in the footer; and after a download.
  await expect(page.locator("footer").getByRole("link", { name: /Buy me a coffee/ })).toBeVisible();
  await page.goto("download/");
  await expect(page.getByRole("link", { name: /Buy me a coffee/ }).first()).toBeVisible();
  await expect(page.getByRole("link", { name: "Support monthly on Patreon" })).toBeVisible();
  await page.goto("reviews/");
  await expect(page.getByRole("heading", { level: 2, name: "Reviews" })).toBeVisible();
  // The README's badge reads this.
  const badge = await (await page.request.get("badge/rating.json")).json();
  expect(badge.schemaVersion).toBe(1);
  expect(badge.label).toBe("reviews");
});

test("the theme switches and is remembered", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("./");
  const html = page.locator("html");
  await expect(html).toHaveAttribute("data-theme", "light");
  await page.getByRole("button", { name: "Switch between light and dark" }).click();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(html).toHaveAttribute("data-theme", "dark");
});

test("the pause button stops every animation and is remembered", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("./");
  const html = page.locator("html");
  await expect(html).toHaveAttribute("data-motion", "on");
  const pause = page.getByRole("button", { name: "Pause the animations" });
  await expect(pause).toHaveAttribute("aria-pressed", "false");
  await pause.click();
  await expect(html).toHaveAttribute("data-motion", "off");
  const play = page.getByRole("button", { name: "Play the animations" });
  await expect(play).toHaveAttribute("aria-pressed", "true");
  const states = await page.locator(".win .h-file, .bento .demo .fcard, .ambient .glyph").evaluateAll((els) =>
    els.map((e) => getComputedStyle(e).animationPlayState));
  expect(new Set(states)).toEqual(new Set(["paused"]));
  await page.reload();
  await expect(html).toHaveAttribute("data-motion", "off");
  await play.click();
  await expect(html).toHaveAttribute("data-motion", "on");
});

test("with reduced motion the page starts still and every section is there", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("./");
  await expect(page.locator("html")).toHaveAttribute("data-motion", "off");
  const hidden = await page.locator(".reveal").evaluateAll((els) =>
    els.filter((e) => getComputedStyle(e).opacity !== "1").length);
  expect(hidden).toBe(0);
});

test("Pivot's section shows the wheel, says plainly what works today, and rests on the wheel when paused (P14-T115)", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("./");
  const section = page.locator("#pivot");
  await section.scrollIntoViewIfNeeded();
  await expect(section.getByRole("heading", { level: 2 })).toContainText("Turn any file into another");
  await expect(section.getByRole("img", { name: /Pivot's wheel of formats opens under the pointer/ })).toBeVisible();
  await expect(section.getByRole("list", { name: "Works in these file managers" }).getByRole("listitem")).toHaveText(
    ["Files", "Dolphin", "Nemo", "Caja", "PCManFM", "Steward · soon"]);
  await expect(section).toContainText("Converting inside Steward comes in a later release.");
  await expect(section.getByRole("link", { name: "Get Pivot" })).toHaveAttribute("href", "https://github.com/m-umair-khan-dev/pivot/releases/latest");
  await expect(section.getByRole("link", { name: "How it works with Steward" })).toHaveAttribute("href", /github\.com\/m-umair-khan-dev\/pivot#with-steward$/);
  // Motion off: the picture rests with the wheel open and PNG chosen.
  await expect(page.locator("html")).toHaveAttribute("data-motion", "off");
  await expect.poll(() => section.locator(".pv-wheel").evaluate((e) => getComputedStyle(e).opacity)).toBe("1");
  const pick = await section.locator(".pv-slice.pick path").evaluate((e) => getComputedStyle(e).fill);
  const other = await section.locator(".pv-slice:not(.pick) path").first().evaluate((e) => getComputedStyle(e).fill);
  expect(pick).not.toBe(other);
  // Pivot's icon is served from the site.
  const icon = await page.request.get(await section.locator(".kicker img").evaluate((e) => (e as HTMLImageElement).src));
  expect(icon.ok()).toBe(true);
});

test("a feature animation plays only while it is on screen and its tab is chosen", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  const tour = page.getByRole("tablist", { name: "Features" });
  const first = page.locator(".tour-stage .demo").first();
  const last = page.locator(".tour-stage .demo").last();
  await expect(first).not.toHaveClass(/is-playing/);
  await tour.scrollIntoViewIfNeeded();
  await tour.getByRole("tab", { name: /^Tabs/ }).click();
  await expect(first).toHaveClass(/is-playing/);
  await expect(last).toBeHidden();
  // Picking another feature shows it at work, and the first one rests.
  await tour.getByRole("tab", { name: /^Make it yours/ }).click();
  await expect(last).toHaveClass(/is-playing/);
  await expect(first).toBeHidden();
  await expect(first).not.toHaveClass(/is-playing/);
  // The arrow keys move along the list.
  await page.keyboard.press("ArrowUp");
  await expect(tour.getByRole("tab", { name: /^Peek/ })).toHaveAttribute("aria-selected", "true");
  await page.evaluate(() => window.scrollTo(0, 0));
  await expect(last).not.toHaveClass(/is-playing/);
});

test("the tour plays each feature once, then moves on; picking one ends it (P6-T21)", async ({ page }) => {
  test.setTimeout(60000);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  const tour = page.getByRole("tablist", { name: "Features" });
  await tour.scrollIntoViewIfNeeded();
  const first = tour.getByRole("tab", { name: /^Tabs/ });
  // The bar runs for the demo's own loop (Tabs: 10 s), not a fixed time.
  await expect(first).toHaveAttribute("aria-selected", "true");
  const loop = await first.evaluate((t) => parseFloat(getComputedStyle(t).getPropertyValue("--loop")));
  const demo = await page.locator("#ft-tabs").evaluate((p) => Math.max(...p.getAnimations({ subtree: true })
    .map((a) => a.effect!.getComputedTiming()).filter((t) => t.iterations === Infinity).map((t) => Number(t.duration))));
  expect(loop).toBe(demo);
  await expect(tour.getByRole("tab", { name: /^Column view/ })).toHaveAttribute("aria-selected", "true", { timeout: loop + 4000 });
  // The new feature starts from the beginning of its demo.
  const time = await page.locator("#ft-columns").evaluate((p) => Math.max(...p.getAnimations({ subtree: true }).map((a) => Number(a.currentTime))));
  expect(time).toBeLessThan(3000);
  // Picking a feature ends the tour.
  await tour.getByRole("tab", { name: /^Peek/ }).click();
  await expect(page.locator(".tour")).not.toHaveClass(/autoplay/);
});

test("without JavaScript every section is there, one after another (P6-T19)", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto("./");
  for (const text of ["Keep several folders open in one window", "Turn off the features you don’t use",
    "A messy Downloads, sorted in one breath", "Gigabytes back, and you know why", "Light or dark, in your colours"]) {
    await expect(page.getByText(text).first()).toBeVisible();
  }
  await expect(page.getByRole("region", { name: "Screenshots" })).toBeVisible();
  await expect(page.getByRole("tablist")).toHaveCount(0);
  await page.goto("download/");
  for (const name of ["Install the .deb", "Ubuntu 22.04: install the snap file", /install the Flatpak/]) {
    await expect(page.getByRole("heading", { name })).toBeVisible();
  }
  await expect(page.getByText("sudo zypper install flatpak", { exact: true })).toBeVisible();
  await context.close();
});

test("scrolling keeps its work small: no page-wide restyle, no live blur on cards (P6-T20)", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("./");
  await page.mouse.wheel(0, 1600);
  // The parallax moves each background layer itself; a variable on the root
  // once made the browser restyle the whole page on every frame.
  await expect.poll(() => page.locator(".ambient .layer").first().evaluate((e) => e.style.transform)).toMatch(/translate3d\(0(px)?, -[0-9.]+px/);
  expect(await page.evaluate(() => document.documentElement.style.getPropertyValue("--scroll"))).toBe("");
  // Live blur only on the header: under the moving background, every blurred card was redrawn each frame.
  const blurred = await page.evaluate(() => [...document.querySelectorAll("body *")].filter((e) => getComputedStyle(e).backdropFilter !== "none").map((e) => e.matches("header.top") ? "header.top" : e.tagName.toLowerCase() + "." + e.className));
  expect(blurred).toEqual(["header.top"]);
  // Each animated scene keeps its layout to itself.
  for (const contain of await page.locator(".mini, .sf-scene").evaluateAll((els) => els.map((e) => getComputedStyle(e).contain))) {
    expect(contain).toMatch(/layout|content|strict/);
  }
});

test("the guide: cards to choose from, and pages with a list, \"On this page\" and a way on (P6-T22)", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("docs/");
  await expect(page.getByRole("heading", { level: 1, name: "Steward guide" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Start here" })).toBeVisible();
  for (const section of ["Start", "Everyday", "Tools", "Reference"]) await expect(page.getByRole("heading", { level: 2, name: section, exact: true })).toBeVisible();
  // Every page has a card.
  const cards = await page.locator(".g-cards a").count();
  expect(cards).toBe(26);
  // Searching from the guide lands on the search page with the words.
  await page.getByRole("searchbox", { name: "Search the guide" }).fill("tidy");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page).toHaveURL(/search\/\?q=tidy/);
  // A page: where it sits, its parts, and the next page.
  await page.goto("docs/assistants/");
  await expect(page.getByRole("navigation", { name: "Guide" }).getByRole("link", { name: "AI assistants, safely" })).toHaveAttribute("aria-current", "page");
  const toc = page.getByRole("complementary", { name: "On this page" });
  await expect(toc.getByRole("link", { name: "Approve the changes" })).toBeVisible();
  await toc.getByRole("link", { name: "The honest limit" }).click();
  await expect(page).toHaveURL(/#the-honest-limit$/);
  await expect(toc.getByRole("link", { name: "The honest limit" })).toHaveClass(/on/);
  // The jump marks where it went even where that section can't reach the top of the window.
  await toc.getByRole("link", { name: "Approve the changes" }).click();
  await expect(toc.getByRole("link", { name: "Approve the changes" })).toHaveClass(/on/);
  await expect(toc.locator("a.on")).toHaveCount(1);
  await expect(page.getByRole("navigation", { name: "More of the guide" }).getByRole("link", { name: /Next/ })).toBeVisible();
  // A page about something you can see shows it.
  await page.goto("docs/tidy/");
  await expect(page.locator(".g-shot img")).toHaveAttribute("alt", /Tidy plan/);
  expect(errors).toEqual([]);
});

test("what's new: a timeline, newest first, with every change and older releases on request (P6-T23)", async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 900 });
  await page.goto("changelog/");
  const entries = page.locator(".cl-entry");
  const ids = await entries.evaluateAll((els) => els.map((e) => e.id));
  expect(ids[0]).toBe(await page.locator(".cl-latest b").textContent().then((v) => `v${v}`));
  // Same day, higher version first.
  expect(ids.indexOf("v1.3.2")).toBeLessThan(ids.indexOf("v1.3.1"));
  await expect(page.locator(".cl-entry").first().getByText("Latest", { exact: true })).toBeVisible();
  // An older release shows its summary, and its changes when asked.
  const old = page.locator("#v1\\.0\\.0");
  await expect(old.getByText("The first release of a file manager")).toBeVisible();
  await expect(old.getByText("Folder sizes")).toBeHidden();
  await old.getByText(/Show the \d+ changes/).click();
  await expect(old.getByText("Folder sizes")).toBeVisible();
  // A link to a release opens it, and the side list follows.
  await page.goto("changelog/#v1.3.1");
  await expect(page.locator("#v1\\.3\\.1 details")).toHaveAttribute("open", "");
  await expect(page.getByRole("navigation", { name: "Versions" }).locator("a.on")).toContainText("1.3.1");
});

test("the welcome: Steward sorts itself out on every load of the home page; a key or Skip ends it (P6-T24)", async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 768 });
  // Test robots don't see it unless asked, so the other tests start on the page itself.
  await page.goto("./");
  await expect(page.locator("#intro")).toHaveCount(0);
  // Asked for, it plays, then lifts away by itself.
  await page.goto("./?intro");
  const intro = page.getByRole("dialog", { name: "Welcome to Steward" });
  await expect(intro).toBeVisible();
  await expect(page.getByRole("button", { name: "Skip intro" })).toBeFocused();
  await expect(intro).toHaveCount(0, { timeout: 6000 });
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  // It plays again on every load, a refresh included.
  await page.reload();
  await expect(intro).toBeVisible();
  // Skip ends it at once.
  await page.goto("./?intro");
  await page.getByRole("button", { name: "Skip intro" }).click();
  await expect(intro).toHaveCount(0);
  // With motion off it never plays.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(() => localStorage.removeItem("motion"));
  await page.goto("./?intro");
  await expect(page.locator("#intro")).toHaveCount(0);
});

test("the menu's Home link opens the homepage without the welcome; the Steward logo keeps it", async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 768 });
  await page.goto("docs/");
  const menu = page.getByRole("navigation", { name: "Site" });
  const home = menu.getByRole("link", { name: "Home" });
  await expect(home).toBeVisible();
  await expect(menu.locator("a").first()).toHaveText("Home");
  await expect(home).not.toHaveAttribute("aria-current", "page");
  // Home asks the next page to skip the welcome, even when it would play.
  await home.click();
  await expect(page).toHaveURL(/\/steward\/$/);
  await expect(page.getByRole("navigation", { name: "Site" }).getByRole("link", { name: "Home" })).toHaveAttribute("aria-current", "page");
  await page.evaluate(() => sessionStorage.setItem("skip-intro", "1"));
  await page.goto("./?intro");
  await expect(page.locator("#intro")).toHaveCount(0);
  // Only once: the next opening of the homepage plays it again.
  await page.goto("./?intro");
  await expect(page.getByRole("dialog", { name: "Welcome to Steward" })).toBeVisible();
  // The logo is unchanged: it does not skip.
  await page.goto("docs/");
  await page.locator(".brand").click();
  await expect(page).toHaveURL(/\/steward\/$/);
  expect(await page.evaluate(() => sessionStorage.getItem("skip-intro"))).toBeNull();
});

test("contribute: ways to help, issues to start with, five steps and the house rules (P6-T30)", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.setViewportSize({ width: 1366, height: 900 });
  await page.goto("contribute/");
  await expect(page.getByRole("heading", { level: 1, name: "Help make Steward better" })).toBeVisible();
  await expect(page.getByRole("link", { name: /Find a first issue/ })).toHaveAttribute("href", /\/contribute$/);
  const ways = page.locator(".c-way");
  // Eight ways to help, then monthly support on Patreon as a full-width strip (P6-T49).
  await expect(ways).toHaveCount(9);
  await expect(page.getByRole("link", { name: /Support monthly/ })).toHaveAttribute("href", "https://www.patreon.com/StewardFileManager");
  const strip = await page.locator(".c-wide").boundingBox(), list = await page.locator(".c-ways").boundingBox();
  expect(Math.abs(strip!.width - list!.width)).toBeLessThan(2);
  await expect(page.getByRole("link", { name: /Suggest a feature/ })).toHaveAttribute("href", /category=feature-requests/);
  await expect(page.getByRole("link", { name: /Report a bug/ })).toHaveAttribute("href", /issues\/new\/choose/);
  // Without a token the list is unknown, and the page sends people to GitHub's.
  await expect(page.locator(".c-empty, .c-issues").first()).toBeVisible();
  await expect(page.locator(".c-step")).toHaveCount(5);
  await expect(page.getByRole("heading", { name: "Open a pull request into main" })).toBeVisible();
  await expect(page.locator(".c-rules li")).toHaveCount(6);
  expect(errors).toEqual([]);
});

test("search finds the guide page for a known word", async ({ page }) => {
  await page.goto("search/?q=tidy");
  await expect(page.locator(".pagefind-ui__result-link").first()).toBeVisible();
  const titles = await page.locator(".pagefind-ui__result-link").allTextContents();
  expect(titles.join(" ")).toMatch(/Tidy/);
});

test("the search page floats the guide's words; picking one searches for it", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("search/");
  // The words drift up behind the field, and a still row offers the same to the keyboard.
  const floating = page.locator(".sx-word");
  expect(await floating.count()).toBeGreaterThan(15);
  expect(await floating.first().evaluate((el) => getComputedStyle(el).animationName)).toBe("sx-rise");
  await page.getByRole("group", { name: "Try a word" }).getByRole("button", { name: "tabs" }).click();
  await expect(page.locator(".pagefind-ui__result-link").first()).toBeVisible();
  expect((await page.locator(".pagefind-ui__result-link").allTextContents()).join(" ")).toMatch(/Tabs/);
  await expect(page).toHaveURL(/search\/\?q=tabs/);
  await expect(page.getByLabel("Search Steward's website and guide")).toHaveValue("tabs");
  // A floating word searches too.
  await page.locator('.sx-word[data-word="undo"]').dispatchEvent("click");
  await expect(page.getByLabel("Search Steward's website and guide")).toHaveValue("undo");
  await expect(page).toHaveURL(/search\/\?q=undo/);
});

test("with reduced motion the search page's words rest and nothing types", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("search/");
  const word = page.locator(".sx-word").first();
  expect(await word.evaluate((el) => getComputedStyle(el).animationName)).toBe("none");
  await expect(word).toBeInViewport();
  const field = page.getByLabel("Search Steward's website and guide");
  await expect(field).toHaveAttribute("placeholder", "Search the guide");
});

test("the download page offers a .deb for each Ubuntu release, a snap for 22.04, a Flatpak for other Linux and the App Center", async ({ page }) => {
  await page.goto("download/");
  // Each button is the file itself, of the newest release (one click).
  const links = await page.getByRole("link", { name: "Download .deb" }).evaluateAll((els) =>
    els.map((e) => [e.getAttribute("data-ubuntu"), e.getAttribute("href")]));
  expect(links.map(([ubuntu]) => ubuntu)).toEqual(["26.10", "26.04", "24.04"]);
  // A download opens in a new tab, so the install steps stay on screen.
  for (const target of await page.getByRole("link", { name: /^Download (\.deb|snap|Flatpak|Arch package)$/ }).evaluateAll((els) => els.map((e) => e.getAttribute("target")))) {
    expect(target).toBe("_blank");
  }
  for (const [ubuntu, href] of links) {
    expect(href).toMatch(new RegExp(`github\\.com/m-umair-khan-dev/steward/releases/download/v[0-9.]+/steward_[0-9.]+-1\\.ubuntu${ubuntu.replace(".", "\\.")}_amd64\\.deb$`));
    await expect(page.getByText(href!.split("/").pop()!, { exact: true })).toBeVisible();
  }
  const snap = page.getByRole("link", { name: "Download snap" });
  await expect(snap).toHaveAttribute("href", /releases\/download\/v[0-9.]+\/steward_[0-9.]+_amd64\.snap$/);
  await expect(page.getByRole("link", { name: "Open in App Center" })).toHaveAttribute("href", "snap://steward");
  // How to install: one tab per kind of file, and "how to install" opens the right one.
  const install = page.getByRole("tablist", { name: "How to install" });
  await expect(install.getByRole("tab", { name: /^\.deb/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByText("sudo apt install ./steward_*_amd64.deb")).toBeVisible();
  await page.locator(".dl").filter({ hasText: "Ubuntu 22.04 LTS" }).getByRole("link", { name: "how to install" }).click();
  await expect(install.getByRole("tab", { name: /^Snap file/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByText("sudo snap install --dangerous")).toBeVisible();
  // Any other Linux: the Flatpak file, and how to install it.
  const flatpak = page.getByRole("link", { name: "Download Flatpak" });
  await expect(flatpak).toHaveAttribute("href", /releases\/download\/v[0-9.]+\/steward_[0-9.]+_x86_64\.flatpak$/);
  await page.locator(".dl-flatpak").getByRole("link", { name: "how to install" }).click();
  await expect(install.getByRole("tab", { name: /^Flatpak/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("heading", { name: /install the Flatpak/ })).toBeVisible();
  await expect(page.getByText(/^flatpak install --user \.\/steward_[0-9.]+_x86_64\.flatpak$/)).toBeVisible();
  // Where it runs (P9-T04): logos on the card, and a picker with each distribution's way to get Flatpak.
  const runsOn = page.getByRole("list", { name: "Runs on" });
  for (const name of ["Fedora", "openSUSE", "Arch Linux", "Debian", "Linux Mint"]) await expect(runsOn.getByText(name)).toBeAttached();
  const pick = page.getByRole("tablist", { name: "Your Linux" });
  await expect(pick.getByRole("tab", { name: "Fedora" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "Fedora" }).getByText("Flatpak is already installed.")).toBeVisible();
  for (const [name, cmd] of [["openSUSE", "sudo zypper install flatpak"], ["Rocky Linux", "sudo dnf install flatpak"],
    ["Arch Linux", "sudo pacman -S flatpak"], ["Debian", "sudo apt install flatpak"], ["Gentoo", "sudo emerge --ask sys-apps/flatpak"]]) {
    await pick.getByRole("tab", { name }).click();
    await expect(page.getByRole("tabpanel", { name }).getByText(cmd, { exact: true })).toBeVisible();
  }
  await expect(page.getByText(/There’s no \.rpm package/)).toBeVisible();
  await expect(page.locator(".distro-credit")).toContainText("trademarks of their owners");
  await expect(page.locator(".dl-credit")).toContainText("trademarks of their owners");
  // Arch Linux and the systems based on it (P14-T56): the Arch package, installed with pacman.
  const arch = page.getByRole("link", { name: "Download Arch package" });
  await expect(arch).toHaveAttribute("href", /releases\/download\/v[0-9.]+\/steward-file-manager-[0-9.]+-1-x86_64\.pkg\.tar\.zst$/);
  for (const name of ["Arch Linux", "CachyOS", "EndeavourOS", "Manjaro"]) await expect(page.getByRole("list", { name: "For" }).getByText(name)).toBeAttached();
  await page.locator(".dl-arch").getByRole("link", { name: "how to install" }).click();
  await expect(install.getByRole("tab", { name: /^Arch package/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByText("sudo pacman -U ./steward-file-manager-*-x86_64.pkg.tar.zst")).toBeVisible();
});

// The same page on a phone, a laptop and a large monitor.
const screens = [
  { name: "phone", width: 390, height: 844, columns: 1 },
  { name: "laptop", width: 1366, height: 768, columns: 3 },
  { name: "monitor", width: 2560, height: 1440, columns: 3 },
];
for (const screen of screens) {
  test(`the layout fits a ${screen.name} (${screen.width}x${screen.height})`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.setViewportSize({ width: screen.width, height: screen.height });
    for (const path of ["./", "ai/", "inside/", "try/", "reviews/", "download/", "docs/", "docs/tabs/", "changelog/", "search/"]) {
      await page.goto(path);
      const wider = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      expect(wider, `${path} scrolls sideways`).toBeLessThanOrEqual(0);
    }
    await page.goto("./");
    // A compact header, with every link reachable (on a phone, by swiping the row).
    const header = await page.locator("header.top").boundingBox();
    expect(header!.height).toBeLessThanOrEqual(110);
    for (const name of ["Guide", "AI", "Inside", "Try it", "What’s new", "Contribute", "Search", "Download"]) {
      await expect(page.getByRole("navigation", { name: "Site" }).getByRole("link", { name })).toBeAttached();
    }
    // Download, the main action, ends the row.
    await expect(page.getByRole("navigation", { name: "Site" }).getByRole("link").last()).toHaveText(/Download/);
    // The feature tour: the list beside the feature on bigger screens, above it on a phone.
    const list = (await page.getByRole("tablist", { name: "Features" }).boundingBox())!;
    const shown = (await page.locator(".tour-stage > .card:not([hidden])").boundingBox())!;
    if (screen.columns === 1) expect(shown.y).toBeGreaterThan(list.y + list.height - 1);
    else expect(shown.x).toBeGreaterThan(list.x + list.width - 1);
    // The hero window fits the screen and is big enough to follow.
    const hero = await page.locator(".hero-demo .win").boundingBox();
    expect(hero!.x).toBeGreaterThanOrEqual(0);
    expect(hero!.x + hero!.width).toBeLessThanOrEqual(screen.width);
    expect(hero!.height).toBeGreaterThan(screen.name === "phone" ? 200 : 450);
    // Each mockup is drawn on a fixed canvas scaled to fill its box exactly
    // (its words once took the page's width and grew huge on wide screens).
    const fits = await page.locator(".win, .mini").evaluateAll((boxes) => boxes.map((box) => {
      const outer = box.getBoundingClientRect();
      const stage = box.querySelector(":scope > .stage")!.getBoundingClientRect();
      return { width: Math.abs(stage.width - outer.width), height: Math.abs(stage.height - outer.height) };
    }));
    // The hero, the 13 feature cards and Pivot's window (P14-T115).
    expect(fits.length).toBe(15);
    for (const fit of fits) {
      expect(fit.width).toBeLessThan(3);
      expect(fit.height).toBeLessThan(3);
    }
    await page.screenshot({ path: `test-results/shots/${screen.name}.png`, fullPage: true });
  });
}
