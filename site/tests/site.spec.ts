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
  await expect(demos).toHaveCount(12);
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
  await expect(page.getByText("Meaning model · in development")).toBeVisible();
  await expect(page.getByRole("img", { name: /^Animation: an AI assistant reaches Steward/ })).toBeVisible();
  await expect(page.getByRole("img", { name: /^Animation: typing “pdf from last week/ })).toBeVisible();
  // With motion off the log is all there to read.
  await expect(page.getByText("✕ REFUSED · secret file")).toBeVisible();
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
  // On every page, in the footer; and after a download.
  await expect(page.locator("footer").getByRole("link", { name: /Buy me a coffee/ })).toBeVisible();
  await page.goto("download/");
  await expect(page.getByRole("link", { name: /Buy me a coffee/ }).first()).toBeVisible();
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

test("a feature animation plays only while it is on screen", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  const last = page.locator(".bento .demo").last();
  await expect(last).not.toHaveClass(/is-playing/);
  await last.scrollIntoViewIfNeeded();
  await expect(last).toHaveClass(/is-playing/);
  await page.evaluate(() => window.scrollTo(0, 0));
  await expect(last).not.toHaveClass(/is-playing/);
});

test("search finds the guide page for a known word", async ({ page }) => {
  await page.goto("search/?q=tidy");
  await expect(page.locator(".pagefind-ui__result-link").first()).toBeVisible();
  const titles = await page.locator(".pagefind-ui__result-link").allTextContents();
  expect(titles.join(" ")).toMatch(/Tidy/);
});

test("the download page offers a .deb for each Ubuntu release, a snap for 22.04, a Flatpak for other Linux and the App Center", async ({ page }) => {
  await page.goto("download/");
  // Each button is the file itself, of the newest release (one click).
  const links = await page.getByRole("link", { name: "Download .deb" }).evaluateAll((els) =>
    els.map((e) => [e.getAttribute("data-ubuntu"), e.getAttribute("href")]));
  expect(links.map(([ubuntu]) => ubuntu)).toEqual(["26.10", "26.04", "24.04"]);
  // A download opens in a new tab, so the install steps stay on screen.
  for (const target of await page.getByRole("link", { name: /^Download (\.deb|snap|Flatpak)$/ }).evaluateAll((els) => els.map((e) => e.getAttribute("target")))) {
    expect(target).toBe("_blank");
  }
  for (const [ubuntu, href] of links) {
    expect(href).toMatch(new RegExp(`github\\.com/m-umair-khan-dev/steward/releases/download/v[0-9.]+/steward_[0-9.]+-1\\.ubuntu${ubuntu.replace(".", "\\.")}_amd64\\.deb$`));
    await expect(page.getByText(href!.split("/").pop()!, { exact: true })).toBeVisible();
  }
  const snap = page.getByRole("link", { name: "Download snap" });
  await expect(snap).toHaveAttribute("href", /releases\/download\/v[0-9.]+\/steward_[0-9.]+_amd64\.snap$/);
  await expect(page.getByRole("link", { name: "Open in App Center" })).toHaveAttribute("href", "snap://steward");
  await expect(page.getByText("sudo snap install --dangerous")).toBeVisible();
  // Any other Linux: the Flatpak file, and how to install it.
  const flatpak = page.getByRole("link", { name: "Download Flatpak" });
  await expect(flatpak).toHaveAttribute("href", /releases\/download\/v[0-9.]+\/steward_[0-9.]+_x86_64\.flatpak$/);
  await expect(page.getByRole("heading", { name: /install the Flatpak/ })).toBeVisible();
  await expect(page.getByText(/^flatpak install --user \.\/steward_[0-9.]+_x86_64\.flatpak$/)).toBeVisible();
  // Where it runs (P9-T04): logos on the card, and each family's way to get Flatpak.
  const runsOn = page.getByRole("list", { name: "Runs on" });
  for (const name of ["Fedora", "openSUSE", "Arch Linux", "Debian", "Linux Mint"]) await expect(runsOn.getByText(name)).toBeAttached();
  for (const family of ["RPM-based", "Arch-based", "Debian-based", "Others"]) {
    await expect(page.getByRole("heading", { name: new RegExp(`^${family}`) })).toBeVisible();
  }
  for (const cmd of ["sudo zypper install flatpak", "sudo dnf install flatpak", "sudo pacman -S flatpak", "sudo apt install flatpak"]) {
    await expect(page.getByText(cmd, { exact: true }).first()).toBeVisible();
  }
  await expect(page.getByText(/There’s no \.rpm package/)).toBeVisible();
  await expect(page.getByText(/trademarks of their owners/)).toBeVisible();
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
    for (const path of ["./", "ai/", "try/", "reviews/", "download/", "docs/", "docs/tabs/", "changelog/", "search/"]) {
      await page.goto(path);
      const wider = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      expect(wider, `${path} scrolls sideways`).toBeLessThanOrEqual(0);
    }
    await page.goto("./");
    // A compact header, with every link reachable (on a phone, by swiping the row).
    const header = await page.locator("header.top").boundingBox();
    expect(header!.height).toBeLessThanOrEqual(110);
    for (const name of ["Guide", "AI", "Try it", "Download", "What’s new", "Contribute", "Search"]) {
      await expect(page.getByRole("navigation", { name: "Site" }).getByRole("link", { name })).toBeAttached();
    }
    // The feature cards: one column on a phone, three of the small ones a row on bigger screens.
    const xs = await page.locator(".bento > .card:not(.wide)").evaluateAll((els) =>
      [...new Set(els.map((e) => Math.round(e.getBoundingClientRect().left)))]);
    expect(xs.length).toBe(screen.columns);
    // The hero window fits the screen and is big enough to follow.
    const hero = await page.locator(".win").boundingBox();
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
    expect(fits.length).toBe(13);
    for (const fit of fits) {
      expect(fit.width).toBeLessThan(3);
      expect(fit.height).toBeLessThan(3);
    }
    await page.screenshot({ path: `test-results/shots/${screen.name}.png`, fullPage: true });
  });
}
