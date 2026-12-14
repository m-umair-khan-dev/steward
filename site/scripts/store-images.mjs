// Renders Steward's store images (P6-T11) from store/store.html: one
// 1920x1200 PNG per slide, framing the captures `make shots` left in
// artifacts/shots/. Written to docs/screenshots/ for the README, the website
// and the App Center listing. Run through `make store-images`.
import { chromium } from "@playwright/test";
import { existsSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const page_url = pathToFileURL(join(here, "..", "store", "store.html")).href;
const out = join(here, "..", "..", "docs", "screenshots");
const shots = join(here, "..", "..", "artifacts", "shots");
if (!existsSync(shots)) throw new Error("No captures in artifacts/shots: run `make shots` first.");

const browser = await chromium.launch({ args: ["--allow-file-access-from-files"] });
const page = await browser.newPage({ viewport: { width: 1920, height: 1200 } });
await page.goto(page_url);
const slides = await page.evaluate(() => window.SLIDES);
for (const name of slides) {
  await page.goto(`${page_url}#${name}`);
  await page.reload();
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all([...document.images].map((img) => img.decode()));
  });
  await page.screenshot({ path: join(out, `${name}.png`) });
  console.log(`docs/screenshots/${name}.png`);
}
await browser.close();
