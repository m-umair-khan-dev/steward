// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// E6-14 (P14-T78): every page of the site on the screens people have.
// 1080p, 1440p and 4K at the scales Windows and GNOME use, the MacBook Air
// and Pro Retina screens, the owner's own 27" 1440p screen at 125 %, and
// phones and tablets upright and on their side: iPhones (the 13 Pro first)
// and iPads in WebKit, Safari's engine, Android phones, a foldable and
// tablets in Chromium. On each: nothing runs off the side, body text stays
// readable, lines of text stay a readable length, every picture has enough
// pixels for the screen's density (no blur on Retina, 4K or a phone), and
// on touch screens every control is big enough to tap (WCAG 2.5.8: 24 px,
// links inside a sentence aside). DISPLAY_SHOTS=1 also saves a screenshot of each page on
// each screen to test-results/display/ for a person to look through.
import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { test, expect, type Page } from "@playwright/test";

type Screen = { name: string; width: number; height: number; dpr: number; touch?: boolean; apple?: boolean };
// Width and height are what the browser sees (logical pixels): a 4K screen
// at 200 % is 1920 x 1080 at a pixel ratio of 2.
const SCREENS: Screen[] = [
  { name: "1080p", width: 1920, height: 1080, dpr: 1 },
  { name: "1440p", width: 2560, height: 1440, dpr: 1 },
  { name: "1440p-125", width: 2048, height: 1152, dpr: 1.25 },
  { name: "4k-100", width: 3840, height: 2160, dpr: 1 },
  { name: "4k-150", width: 2560, height: 1440, dpr: 1.5 },
  { name: "4k-200", width: 1920, height: 1080, dpr: 2 },
  { name: "macbook-air-13", width: 1470, height: 956, dpr: 2 },
  { name: "macbook-pro-14", width: 1512, height: 982, dpr: 2 },
  { name: "macbook-pro-16", width: 1728, height: 1117, dpr: 2 },
  // What a browser window really gets (P14-T83): the screen less the
  // taskbar, tabs and address bar. The owner's Latitude 7420 (14", 1080p)
  // at Windows' 150 % and at 125 %, a 1366 x 768 laptop, a 1080p monitor,
  // and the 150 % laptop zoomed in to 133 % and out to 67 %.
  { name: "laptop-1080p-150", width: 1280, height: 585, dpr: 1.5 },
  { name: "laptop-1080p-125", width: 1536, height: 730, dpr: 1.25 },
  { name: "laptop-768p", width: 1366, height: 633, dpr: 1 },
  { name: "1080p-window", width: 1920, height: 947, dpr: 1 },
  { name: "laptop-150-zoom-133", width: 960, height: 440, dpr: 2 },
  { name: "laptop-150-zoom-67", width: 1910, height: 875, dpr: 1 },
  // Phones and tablets: touch, and the browser's mobile layout rules.
  ...([
    { name: "iphone-13-pro", width: 390, height: 844, dpr: 3, apple: true },
    { name: "iphone-se", width: 375, height: 667, dpr: 2, apple: true },
    { name: "iphone-15-pro-max", width: 430, height: 932, dpr: 3, apple: true },
    { name: "pixel-8", width: 412, height: 915, dpr: 2.625 },
    { name: "galaxy-s24", width: 360, height: 780, dpr: 3 },
    { name: "galaxy-z-fold-folded", width: 344, height: 882, dpr: 3 },
    { name: "ipad-mini", width: 744, height: 1133, dpr: 2, apple: true },
    { name: "ipad-pro-13", width: 1032, height: 1376, dpr: 2, apple: true },
    { name: "galaxy-tab-s9", width: 800, height: 1280, dpr: 2 },
  ] as Screen[]).flatMap((d) => [
    { ...d, touch: true },
    { ...d, name: `${d.name}-landscape`, width: d.height, height: d.width, touch: true },
  ]),
];

// Every built page, from dist/ (the search index's own files aside).
function pages(dir = "dist", prefix = ""): string[] {
  const found: string[] = [];
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (name === "pagefind" || name === "_astro") continue;
      found.push(...pages(path, `${prefix}${name}/`));
    } else if (name === "index.html") {
      found.push(prefix);
    }
  }
  return found.sort();
}
const PAGES = pages();

async function measure(page: Page, dpr: number) {
  // Lazy pictures load as they come near the screen: load them all first.
  await page.evaluate(async () => {
    const imgs = [...document.images];
    imgs.forEach((img) => { img.loading = "eager"; });
    await Promise.all(imgs.map((img) => (img.complete ? null : img.decode().catch(() => null))));
  });
  return page.evaluate((ratio) => {
    const doc = document.scrollingElement!;
    const blurry: string[] = [];
    for (const img of [...document.images]) {
      const box = img.getBoundingClientRect();
      const style = getComputedStyle(img);
      if (!img.currentSrc || box.width < 96 || style.display === "none" || style.visibility === "hidden") continue;
      if (/\.svg(\?|$)/.test(img.currentSrc)) continue;
      // The file's own pixels. With a width-descriptor srcset the browser
      // reports naturalWidth divided by the density it chose, so take the
      // width the srcset gives the file it picked.
      const picked = img.srcset.split(",").map((c) => c.trim().split(/\s+/))
        .find(([url]) => new URL(url, location.href).href === img.currentSrc);
      const pixels = picked && /w$/.test(picked[1] ?? "") ? parseInt(picked[1]) : img.naturalWidth;
      const tall = (pixels * img.naturalHeight) / img.naturalWidth;
      // object-fit: cover crops the picture: what counts is the scale it is drawn at.
      const scale = Math.max(box.width / pixels, box.height / tall);
      const need = style.objectFit === "cover" ? scale * ratio : (box.width * ratio) / pixels;
      if (need > 1.05) blurry.push(`${img.currentSrc.split("/").pop()} drawn ${Math.round(box.width)}px wide at ${ratio}x from ${pixels}px`);
    }
    // The longest line of running text, in characters of the body font.
    let longest = 0, where = "";
    for (const p of document.querySelectorAll("main p, main li")) {
      const el = p as HTMLElement;
      if (!el.offsetParent || el.textContent!.trim().length < 120) continue;
      const size = parseFloat(getComputedStyle(el).fontSize);
      // The widest line the text actually wraps to, not the box around it:
      // each text node's line boxes, joined per line (by their top) within
      // the block they flow in (a flex row's separate items stay apart).
      const rows = new Map<string, [number, number]>();
      const blocks = new Map<Element, number>();
      const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
      for (let node = walk.nextNode(); node; node = walk.nextNode()) {
        if (!node.textContent!.trim()) continue;
        let block = node.parentElement!;
        while (block !== el && getComputedStyle(block).display.startsWith("inline") && block.parentElement) block = block.parentElement;
        if (!blocks.has(block)) blocks.set(block, blocks.size);
        const range = document.createRange();
        range.selectNodeContents(node);
        for (const r of range.getClientRects()) {
          const key = `${blocks.get(block)}:${Math.round(r.top / 4)}`;
          const [l, rt] = rows.get(key) ?? [r.left, r.right];
          rows.set(key, [Math.min(l, r.left), Math.max(rt, r.right)]);
        }
      }
      const chars = Math.max(0, ...[...rows.values()].map(([l, r]) => r - l)) / (size * 0.5);
      if (chars > longest) {
        longest = chars;
        where = `${el.tagName.toLowerCase()}.${[...el.classList].join(".")} in .${[...(el.parentElement?.classList ?? [])].join(".")}`;
      }
    }
    const main = document.querySelector("main");
    return {
      overflow: doc.scrollWidth - innerWidth,
      body: parseFloat(getComputedStyle(document.body).fontSize),
      blurry,
      longest: Math.round(longest),
      where,
      // Controls smaller than 24 x 24 px, with no 24 px of room around them
      // (WCAG 2.5.8). A link inside running text is exempt.
      small: [...document.querySelectorAll("a[href], button, input, select, summary, [role=button], [role=tab]")]
        .filter((el) => {
          const box = el.getBoundingClientRect();
          const style = getComputedStyle(el);
          if (!box.width || !box.height || style.visibility === "hidden" || el.closest("[hidden], [aria-hidden=true]")) return false;
          if (el.tagName === "A" && el.closest("p, li, td, dd, figcaption, blockquote") && style.display === "inline") return false;
          if (box.width >= 24 && box.height >= 24) return false;
          // Room around it: a 24 px circle centred on it touches no other control.
          const cx = box.left + box.width / 2, cy = box.top + box.height / 2;
          return [...document.querySelectorAll("a[href], button, input, select, summary, [role=button], [role=tab]")]
            .some((other) => {
              if (other === el || other.contains(el) || el.contains(other)) return false;
              const o = other.getBoundingClientRect();
              if (!o.width || !o.height) return false;
              const dx = Math.max(o.left - cx, 0, cx - o.right), dy = Math.max(o.top - cy, 0, cy - o.bottom);
              return Math.hypot(dx, dy) < 12;
            });
        })
        .map((el) => `${el.tagName.toLowerCase()} "${(el.getAttribute("aria-label") || el.textContent || "").trim().slice(0, 30)}"`),
      mainWidth: main ? main.getBoundingClientRect().width : 0,
    };
  }, dpr);
}

for (const screen of SCREENS) {
  test.describe(`on a ${screen.name} screen`, () => {
    test.use({ viewport: { width: screen.width, height: screen.height }, deviceScaleFactor: screen.dpr,
      isMobile: !!screen.touch, hasTouch: !!screen.touch });
    // Apple's screens in WebKit (the webkit project), the rest in Chromium.
    test.beforeEach(({ browserName }) => test.skip((browserName === "webkit") !== !!screen.apple, "another engine's screen"));
    for (const path of PAGES) {
      test(`/${path} fits, reads well and stays sharp`, async ({ page }) => {
        test.setTimeout(60_000);
        await page.goto(`./${path}`);
        await page.waitForLoadState("load");
        const m = await measure(page, screen.dpr);
        expect(m.overflow, "nothing runs off the side").toBeLessThanOrEqual(1);
        expect(m.body, "body text at least 16 px").toBeGreaterThanOrEqual(16);
        // About 90 characters is the longest comfortable line; 0.5 em per
        // character is a generous average, so this allows a little more.
        expect(m.longest, `lines of text stay a readable length (${m.where})`).toBeLessThanOrEqual(120);
        expect(m.blurry, "every picture has enough pixels for this screen").toEqual([]);
        // The header's links on one row above phone width, and the page's
        // jump margin is the header's own height (P14-T83).
        const head = await page.evaluate(() => {
          const links = [...document.querySelectorAll<HTMLElement>("header.top nav a")];
          const top = document.querySelector<HTMLElement>("header.top")!;
          return { rows: new Set(links.map((a) => a.offsetTop)).size, sticky: getComputedStyle(top).position === "sticky",
            height: document.querySelector<HTMLElement>("header.top")!.offsetHeight,
            published: parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--header-h")) };
        });
        // (The narrowest phones, under 360 px, wrap them on purpose.)
        if (screen.width >= 360) expect(head.rows, "the header's links stay on one row").toBe(1);
        expect(head.published, "what the header covers is known to the page").toBe(head.sticky ? head.height : 0);
        // On a very short screen it scrolls away instead of staying put.
        expect(head.sticky, "the header stays put only where there is room").toBe(screen.height > 500);
        if (screen.touch) expect(m.small, "every control is big enough to tap").toEqual([]);
        if (process.env.DISPLAY_SHOTS) {
          // Entrance animations are drawn finished: headless WebKit in the
          // container never runs an animation frame, so they would stay at
          // their first, see-through frame.
          await page.screenshot({
            path: `test-results/display/${screen.name}/${path.replace(/\//g, "_") || "home"}.png`,
            animations: "disabled",
          });
        }
      });
    }
  });
}
