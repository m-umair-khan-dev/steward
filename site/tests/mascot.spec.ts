// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-11 (P6-T35): the Steward shows up where it helps you take the next
// step: after a download (with the install steps for that file), when a
// search finds nothing (with words to try), and on a missing page (with the
// way back). It stands still with reduced motion.
//
// E6-17 (P14-T82): on the Try page it guides the demo's tour.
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

test("on the homepage the Steward plays peek-a-boo behind the page, section by section", async ({ page }) => {
  await page.setViewportSize({ width: 1680, height: 950 });
  await page.goto("./");
  const steward = page.locator(".home-steward");
  await expect(steward).toBeVisible();
  // Behind the page: at body level, under main.
  expect(await page.evaluate(() => document.querySelector(".home-steward")!.parentElement === document.body)).toBe(true);
  expect(await page.evaluate(() => getComputedStyle(document.querySelector(".home-steward")!).zIndex)).toBe("0");
  // It is there from the moment the page loads, peeking over the app window.
  await expect(steward).toHaveAttribute("data-state", "peek", { timeout: 1000 });
  // It notices you and startles, ducks, creeps back up, then pops out and waves.
  await expect(steward).toHaveAttribute("data-act", "startle", { timeout: 2000 });
  await expect(page.locator(".hs-mascot .x-alert")).toBeVisible();
  await expect(steward).toHaveAttribute("data-state", "hidden", { timeout: 2000 });
  await expect(steward).toHaveAttribute("data-act", "sneak", { timeout: 2000 });
  await expect(steward).toHaveAttribute("data-state", "out", { timeout: 3000 });
  await expect(steward).toHaveAttribute("data-act", "wave", { timeout: 3000 });
  const onTop = async (sel: string) => page.evaluate((s) => {
    const m = document.querySelector(".hs-mascot")!.getBoundingClientRect(), b = document.querySelector(s)!.getBoundingClientRect();
    const feet = m.top + m.height * 0.89;
    return Math.abs(feet - b.top) < 8 && m.left + m.width / 2 > b.left && m.left + m.width / 2 < b.right;
  }, sel);
  expect(await onTop(".hero-demo .win")).toBe(true);
  // At "Calm by design" it sits on the second card.
  await page.evaluate(() => document.querySelector(".promises")!.scrollIntoView({ block: "center" }));
  // There it peeks, ducks, then comes out and sits on the second card.
  await expect(steward).toHaveAttribute("data-state", "peek", { timeout: 5000 });
  await expect(steward).toHaveAttribute("data-act", "sit", { timeout: 8000 });
  expect(await onTop(".pillars .card:nth-child(2)")).toBe(true);
});

test("the homepage Steward is there on a phone too, smaller", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("./");
  const steward = page.locator(".home-steward");
  await expect(steward).toBeVisible();
  const width = await page.locator(".hs-mascot").evaluate((el) => el.getBoundingClientRect().width);
  expect(width).toBeLessThanOrEqual(80);
  // Never past the screen's edge.
  await expect(steward).toHaveAttribute("data-state", "out", { timeout: 6000 });
  const box = await page.locator(".hs-mascot").boundingBox();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(390);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test("with reduced motion the homepage Steward stands still at each spot", async ({ browser }) => {
  const context = await browser.newContext({ reducedMotion: "reduce", viewport: { width: 1680, height: 950 } });
  const page = await context.newPage();
  await page.goto("./");
  const steward = page.locator(".home-steward");
  await expect(steward).toBeVisible();
  await expect(steward).toHaveAttribute("data-state", "out");
  await page.evaluate(() => document.querySelector(".promises")!.scrollIntoView({ block: "center" }));
  await expect(steward).toHaveAttribute("data-act", "sit", { timeout: 5000 });
  expect(await steward.evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await context.close();
});

test("at Pivot's section the homepage Steward does magic with a wand: JPG turns into PNG (P14-T115)", async ({ page, browser }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1680, height: 950 });
  await page.goto("./");
  const steward = page.locator(".home-steward");
  await expect(steward).toHaveAttribute("data-act", "wave", { timeout: 8000 });
  await page.evaluate(() => document.querySelector("#pivot")!.scrollIntoView({ block: "center" }));
  await expect(steward).toHaveAttribute("data-act", "magic", { timeout: 12000 });
  await expect(steward.locator(".a-wand")).toBeVisible();
  await expect(steward.locator(".a-rest")).toBeHidden();
  expect(await steward.locator(".a-wand").evaluate((el) => getComputedStyle(el).animationName)).toBe("hs-wand");
  expect(await steward.locator(".x-tag text.tag-png").evaluate((el) => getComputedStyle(el).animationName)).toBe("hs-tag-png");
  // It stands over Pivot's window, behind the page, and never over the words.
  const s = (await steward.locator(".hs-mascot").boundingBox())!;
  const win = (await page.locator(".pv-demo .win").boundingBox())!;
  const words = (await page.locator(".pv-text").boundingBox())!;
  expect(s.x + s.width / 2).toBeGreaterThan(win.x);
  expect(s.x + s.width / 2).toBeLessThan(win.x + win.width);
  expect(s.x).toBeGreaterThanOrEqual(words.x + words.width - 4);

  // Motion off: wand up, the tag already says PNG, nothing moves.
  const context = await browser.newContext({ reducedMotion: "reduce", viewport: { width: 1680, height: 950 } });
  const still = await context.newPage();
  await still.goto("./");
  await still.evaluate(() => document.querySelector("#pivot")!.scrollIntoView({ block: "center" }));
  const quiet = still.locator(".home-steward");
  await expect(quiet).toHaveAttribute("data-act", "magic", { timeout: 5000 });
  await expect(quiet.locator(".a-wand")).toBeVisible();
  expect(await quiet.locator(".x-tag text.tag-png").evaluate((el) => getComputedStyle(el).opacity)).toBe("1");
  expect(await quiet.locator(".x-tag text.tag-jpg").evaluate((el) => getComputedStyle(el).opacity)).toBe("0");
  expect(await quiet.evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await context.close();
});

test("the homepage Steward walks from block to block, feet moving, facing the way it goes", async ({ page }) => {
  await page.setViewportSize({ width: 1680, height: 950 });
  await page.goto("./");
  const steward = page.locator(".home-steward");
  await expect(steward).toHaveAttribute("data-act", "wave", { timeout: 8000 });
  await page.locator(".promises").scrollIntoViewIfNeeded();
  await expect(steward).toHaveAttribute("data-act", "walk", { timeout: 4000 });
  // Walking is a steady glide with stepping feet, not a hop.
  await expect(page.locator(".hs-hop")).not.toHaveClass(/hopping/);
  expect(await page.locator(".hs-mascot .f1").evaluate((el) => getComputedStyle(el).animationName)).toBe("hs-step");
  expect(await page.locator(".hs-move").evaluate((el) => parseFloat(getComputedStyle(el).transitionDuration))).toBeGreaterThanOrEqual(0.7);
  await expect(steward).toHaveAttribute("data-act", "sit", { timeout: 9000 });
});

test("the welcome brings the Steward, with a different entrance each visit", async ({ page }) => {
  // Four visits plus nine screen sizes, each playing the welcome once.
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1366, height: 768 });
  const ways: string[] = [];
  for (let i = 0; i < 4; i++) {
    await page.goto("./?intro");
    const stew = page.locator("#intro .intro-steward");
    await expect(stew).toBeVisible();
    ways.push((await stew.getAttribute("data-way"))!);
    // The welcome itself is unchanged: the name, the layers, Skip.
    await expect(page.locator("#intro .intro-word")).toBeVisible();
    await expect(page.getByRole("button", { name: "Skip intro" })).toBeFocused();
    await expect(page.locator("#intro")).toHaveCount(0, { timeout: 6000 });
  }
  for (let i = 1; i < ways.length; i++) expect(ways[i]).not.toBe(ways[i - 1]);
  // It sits beside the name (under it on a phone), inside the screen, and
  // never on the name, the layers or the tagline, on every kind of screen.
  for (const size of [{ width: 1920, height: 1080 }, { width: 1440, height: 900 }, { width: 1366, height: 768 }, { width: 1280, height: 720 },
    { width: 1024, height: 768 }, { width: 768, height: 1024 }, { width: 390, height: 844 }, { width: 844, height: 390 }, { width: 320, height: 640 }]) {
    await page.setViewportSize(size);
    await page.goto("./?intro");
    await expect(page.locator(".intro-steward")).toBeVisible();
    await expect.poll(async () => (await page.locator(".is-move").evaluate((el) => getComputedStyle(el).transform))).toMatch(/none|matrix\(1, 0, 0, 1, 0, 0\)|matrix\(-?1/);
    const s = (await page.locator(".intro-steward").boundingBox())!;
    expect(s.x).toBeGreaterThanOrEqual(0);
    expect(s.x + s.width).toBeLessThanOrEqual(size.width);
    expect(s.y + s.height).toBeLessThanOrEqual(size.height);
    for (const sel of [".intro-word", ".intro-layers", ".intro-line", ".intro-skip"]) {
      const t = (await page.locator(sel).boundingBox())!;
      const overlaps = s.x < t.x + t.width && t.x < s.x + s.width && s.y < t.y + t.height && t.y < s.y + s.height;
      expect(overlaps, `${size.width}x${size.height}: the Steward on ${sel}`).toBe(false);
    }
    await page.getByRole("button", { name: "Skip intro" }).click();
  }
});

test("the download cards lift and light up under the pointer and the keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("download/");
  for (const kind of ["dl-ubuntu", "dl-flatpak", "dl-snap", "dl-arch"]) {
    const card = page.locator(`.downloads .card.${kind}`).first();
    await card.scrollIntoViewIfNeeded();
    await page.mouse.move(5, 5);
    await expect.poll(() => card.evaluate((el) => getComputedStyle(el).transform)).toMatch(/none|matrix\(1, 0, 0, 1, 0, 0\)/);
    await card.hover();
    // It lifts 3 px, its badge tilts and its platform mark shows.
    await expect.poll(() => card.evaluate((el) => new DOMMatrix(getComputedStyle(el).transform).m42)).toBeCloseTo(-3, 0);
    await expect.poll(() => card.locator(".dl-badge").first().evaluate((el) => getComputedStyle(el).transform)).not.toMatch(/^none$|matrix\(1, 0, 0, 1, 0, 0\)/);
    await expect.poll(() => card.locator(":scope > .dl-mark").evaluate((el) => parseFloat(getComputedStyle(el).opacity))).toBeCloseTo(0.2, 1);
    // The same from the keyboard.
    await page.mouse.move(5, 5);
    await card.locator("a").first().focus();
    await expect.poll(() => card.locator(".dl-badge").first().evaluate((el) => getComputedStyle(el).transform)).not.toMatch(/^none$|matrix\(1, 0, 0, 1, 0, 0\)/);
    await page.locator("body").evaluate(() => (document.activeElement as HTMLElement).blur());
  }
  // With reduced motion nothing moves.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.reload();
  const card = page.locator(".downloads .card.dl-arch").first();
  await card.hover();
  expect(await card.evaluate((el) => getComputedStyle(el).transform)).toMatch(/none|matrix\(1, 0, 0, 1, 0, 0\)/);
});

test("the homepage Steward costs a slow phone almost nothing", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "CPU throttling is a Chromium feature");
  test.setTimeout(420_000);
  await page.setViewportSize({ width: 390, height: 844 });
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });
  await cdp.send("Performance.enable");
  // Scroll the whole homepage in steps over ten seconds and count what it costs.
  async function run(withSteward: boolean) {
    await page.unroute("**/home-steward.js");
    if (!withSteward) await page.route("**/home-steward.js", (r) => r.abort());
    await page.goto("./");
    // Both runs start measuring from the same point: the page fully loaded.
    await page.waitForLoadState("networkidle");
    if (withSteward) await expect(page.locator(".home-steward")).toHaveAttribute("data-state", /peek|out|hidden/, { timeout: 8000 });
    const before = (await cdp.send("Performance.getMetrics")).metrics;
    const r = await page.evaluate(() => new Promise<{ frames: number; long: number; ms: number }>((done) => {
      let frames = 0, long = 0, step = 0;
      const t0 = performance.now();
      const obs = new PerformanceObserver((l) => l.getEntries().forEach((e) => (long += e.duration)));
      obs.observe({ type: "longtask", buffered: false });
      (function tick() { frames++; if (step < 40) requestAnimationFrame(tick); })();
      const max = document.documentElement.scrollHeight - innerHeight;
      const timer = setInterval(() => {
        step++;
        scrollTo(0, (max * step) / 40);
        if (step >= 40) { clearInterval(timer); obs.disconnect(); done({ frames, long, ms: performance.now() - t0 }); }
      }, 250);
    }));
    const after = (await cdp.send("Performance.getMetrics")).metrics;
    const get = (m: typeof after, n: string) => m.find((x) => x.name === n)!.value;
    return { ...r, script: (get(after, "ScriptDuration") - get(before, "ScriptDuration")) * 1000, task: (get(after, "TaskDuration") - get(before, "TaskDuration")) * 1000 };
  }
  // Five of each, alternating, and the middle value of each: a single run's
  // long tasks vary by hundreds of milliseconds on their own (three were
  // not enough to settle them).
  const runs: { without: Awaited<ReturnType<typeof run>>[]; with: Awaited<ReturnType<typeof run>>[] } = { without: [], with: [] };
  for (let i = 0; i < 5; i++) { runs.without.push(await run(false)); runs.with.push(await run(true)); }
  const mid = (list: Awaited<ReturnType<typeof run>>[]) => {
    const m = (k: "frames" | "long" | "script" | "task") => list.map((r) => r[k]).sort((a, b) => a - b)[2];
    return { frames: m("frames"), long: m("long"), script: m("script"), task: m("task"), ms: list[0].ms };
  };
  const without = mid(runs.without);
  const withIt = mid(runs.with);
  console.log(`STEWARD-COST without=${JSON.stringify(without)} with=${JSON.stringify(withIt)}`);
  // Over ten seconds on a phone four times slower: under 150 ms more script,
  // no frame rate lost to speak of, and no long freezes of its own.
  expect(withIt.script - without.script).toBeLessThan(150);
  expect(withIt.frames).toBeGreaterThanOrEqual(without.frames * 0.9);
  expect(withIt.long - without.long).toBeLessThan(200);
});

test("shake the mouse and the homepage Steward chases it, then gives up and goes back (Easter egg)", async ({ page }) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("./");
  const steward = page.locator(".home-steward");
  await expect(steward).toHaveAttribute("data-act", "wave", { timeout: 8000 });
  // Every act it goes through, in order. A grab lasts 380 ms and a trip
  // 650 ms, shorter than the gaps between Playwright's checks, so the test
  // reads this record instead of hoping to look at the right moment.
  await steward.evaluate((el) => {
    const w = window as unknown as { acts: string[] };
    w.acts = [];
    new MutationObserver(() => { const a = el.getAttribute("data-act") || ""; if (w.acts[w.acts.length - 1] !== a) w.acts.push(a); })
      .observe(el, { attributes: true, attributeFilter: ["data-act"] });
  });
  const acts = () => page.evaluate(() => (window as unknown as { acts: string[] }).acts);
  // True once the acts so far hold these steps in this order (others may
  // come between: it runs again after a grab, and trips on the way).
  const inOrder = async (steps: RegExp[], timeout: number) => {
    await expect.poll(async () => {
      let k = 0;
      for (const a of await acts()) if (k < steps.length && steps[k].test(a)) k++;
      return k === steps.length;
    }, { timeout, message: `acts in order: ${steps.join(" then ")}` }).toBe(true);
  };
  // One quick shake, sent in one go: moved one call at a time, a busy test
  // machine spreads the ten moves over two seconds, slower than any real
  // shake, and the Steward rightly does not notice.
  const shake = async () => {
    await page.mouse.move(300, 500);
    await page.evaluate(() => {
      for (let i = 0; i < 10; i++) document.dispatchEvent(new PointerEvent("pointermove", { pointerType: "mouse", clientX: i % 2 ? 1100 : 300, clientY: 500, bubbles: true }));
    });
  };
  await shake();
  // It notices: startled, then running after the pointer, which is a ghost now.
  await expect(steward).toHaveAttribute("data-chase", "on");
  await inOrder([/^startle$/, /^run$/], 2000);
  expect(await page.evaluate(() => getComputedStyle(document.body).cursor)).toContain("url(");
  // Links keep their own pointer and still work: it is behind the page.
  const guide = page.locator("header.top nav a").first();
  const linkCursor = await guide.evaluate((el) => getComputedStyle(el).cursor);
  expect(linkCursor).toContain("pointer");
  expect(linkCursor).not.toContain("data:image");
  expect(await steward.evaluate((el) => getComputedStyle(el).pointerEvents)).toBe("none");
  // Hold still: it catches up and grabs; dash off: it trips or huffs.
  await page.mouse.move(720, 450);
  await inOrder([/^startle$/, /^run$/, /^grab$/], 6000);
  await page.mouse.move(80, 860);
  await inOrder([/^startle$/, /^run$/, /^grab$/, /^(stumble|huff)$/], 3000);
  // After a few seconds it gives up, catches its breath and goes back.
  await expect(steward).toHaveAttribute("data-act", "tired", { timeout: 9000 });
  await expect(page.locator(".hs-mascot .x-sweat")).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.classList.contains("steward-chase"))).toBe(false);
  await expect(steward).not.toHaveAttribute("data-chase", "on", { timeout: 3000 });
  await expect(steward).toHaveAttribute("data-act", "wave", { timeout: 9000 });
  // Not again straight away: it stays a surprise.
  await shake();
  await expect(steward).not.toHaveAttribute("data-chase", "on");
  expect(await steward.getAttribute("data-act")).not.toBe("run");
});

test("the chase never starts from touch or with reduced motion", async ({ browser }) => {
  // Touch: a finger sweeping back and forth is scrolling, not a game.
  const touch = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const phone = await touch.newPage();
  await phone.goto("./");
  await expect(phone.locator(".home-steward")).toHaveAttribute("data-state", "out", { timeout: 8000 });
  await phone.evaluate(() => {
    for (let i = 0; i < 12; i++) document.dispatchEvent(new PointerEvent("pointermove", { pointerType: "touch", clientX: i % 2 ? 360 : 20, clientY: 400, bubbles: true }));
  });
  await expect(phone.locator(".home-steward")).not.toHaveAttribute("data-chase", "on");
  await touch.close();
  // Reduced motion: it stays where it is.
  const calm = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });
  const page = await calm.newPage();
  await page.goto("./");
  await expect(page.locator(".home-steward")).toHaveAttribute("data-state", "out");
  for (let i = 0; i < 10; i++) await page.mouse.move(i % 2 ? 1100 : 300, 500);
  await expect(page.locator(".home-steward")).not.toHaveAttribute("data-chase", "on");
  expect(await page.evaluate(() => document.documentElement.classList.contains("steward-chase"))).toBe(false);
  await calm.close();
});

test("after the welcome the hero window rises in on a short screen, with the Steward on it, without scrolling", async ({ page }) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 1612, height: 761 });
  // Under the welcome nothing rises yet.
  await page.goto("./?intro");
  await expect(page.locator("#intro")).toBeVisible();
  await expect(page.locator(".hero-demo")).not.toHaveClass(/\bin\b/);
  // As it lifts, the window rises in: no scrolling needed.
  await expect(page.locator("#intro")).toHaveCount(0, { timeout: 8000 });
  await expect(page.locator(".hero-demo")).toHaveClass(/\bin\b/, { timeout: 2000 });
  await expect.poll(() => page.locator(".hero-demo").evaluate((el) => +getComputedStyle(el).opacity)).toBe(1);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
  // The Steward ends up standing on its top edge.
  await expect(page.locator(".home-steward")).toHaveAttribute("data-act", "wave", { timeout: 8000 });
  const onEdge = await page.evaluate(() => {
    const m = document.querySelector(".hs-mascot")!.getBoundingClientRect(), b = document.querySelector(".hero-demo .win")!.getBoundingClientRect();
    return Math.abs(m.top + m.height * 0.89 - b.top) < 8;
  });
  expect(onEdge).toBe(true);
  // Without the welcome (a test robot, or the Home link) it is there at once.
  await page.goto("./");
  await expect(page.locator(".hero-demo")).toHaveClass(/\bin\b/, { timeout: 1000 });
});

test("on the Try page the Steward guides the tour: beside the window, a reaction to each thing you do, still with motion off", async ({ page, browser }) => {
  // E6-17 (P14-T82).
  await page.goto("try/");
  const demo = page.locator(".live-demo");
  const art = demo.locator(".ld-guide-art");
  await expect(demo.locator(".ld-title b")).toHaveText("Your home folder");
  // It says hello once, then rests.
  await expect(art).toHaveAttribute("data-act", "wave");
  await expect(art).toHaveAttribute("data-act", "", { timeout: 4000 });
  // Above the window, never over it, and hidden from screen readers: the
  // count of screens beside it says what it means.
  // (Above it, or beside it on a short screen since P14-T83: never over it.)
  const guide = (await art.boundingBox())!, frame = (await demo.locator(".ld-frame").boundingBox())!;
  const apart = guide.y + guide.height <= frame.y || guide.x + guide.width <= frame.x;
  expect(apart, "the guide never covers the window").toBe(true);
  await expect(art.locator("svg")).toHaveAttribute("aria-hidden", "true");
  await expect(demo.locator(".ld-guide .ld-progress")).toHaveText(/^1 of \d+ screens seen$/);
  // A new screen: a small hop.
  await demo.getByRole("button", { name: "Next stop", exact: true }).click();
  await expect(demo.locator(".ld-title b")).toHaveText("A folder as cards");
  await expect(art.locator(".hs-hop")).toHaveClass(/hopping/);
  // A control the demo does not have: it thinks about it.
  await demo.locator(".ld-spot:not(.go)").first().click();
  await expect(demo.locator(".ld-toast")).toHaveClass(/on/);
  await expect(art).toHaveAttribute("data-act", "think");
  // Show me where: it points.
  await demo.getByRole("button", { name: "Show me where", exact: true }).click();
  await expect(art).toHaveAttribute("data-act", "point");
  // A chapter seen to the end: joy.
  await demo.getByRole("button", { name: /^Tidy: 0 of 2 screens seen$/ }).click();
  await demo.getByRole("button", { name: "Next stop", exact: true }).click();
  await expect(demo.getByRole("button", { name: /^Tidy: 2 of 2 screens seen$/ })).toBeVisible();
  await expect(art).toHaveAttribute("data-act", "joy");

  // With reduced motion it stands still, resting, whatever you do.
  const calm = await browser.newContext({ reducedMotion: "reduce" });
  const still = await calm.newPage();
  await still.goto("try/");
  const calmDemo = still.locator(".live-demo"), calmArt = calmDemo.locator(".ld-guide-art");
  await expect(calmDemo.locator(".ld-title b")).toHaveText("Your home folder");
  await calmDemo.getByRole("button", { name: "Next stop", exact: true }).click();
  await expect(calmDemo.locator(".ld-title b")).toHaveText("A folder as cards");
  await expect(calmArt).toHaveAttribute("data-act", "");
  expect(await calmArt.evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await calm.close();
});
