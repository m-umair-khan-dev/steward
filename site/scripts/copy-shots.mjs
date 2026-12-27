// Before every build: the app's screenshots (docs/screenshots, written by
// `make shots` and kept in the repository) go to public/screens, so the site
// and the README show the same pictures without keeping two copies.
//
// Each PNG also becomes WebP at its full size and, when it is wider than
// 1600 px, at half size: the captures are drawn at twice the window's size,
// so a 1080p screen takes the half-size copy and a Retina, 1440p or 4K
// screen the full one (Shot.astro's srcset). A store image comes with its
// own twice-size WebP (<name>@2x.webp), used as its large copy.
// public/screens/sizes.json records each picture's widths for Shot.astro.
// A copy newer than its PNG is kept, so a rebuild converts only what changed.
import { cpSync, existsSync, mkdirSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import sharp from "sharp";

const from = new URL("../../docs/screenshots/", import.meta.url).pathname;
const to = new URL("../public/screens/", import.meta.url).pathname;
mkdirSync(to, { recursive: true });
const fresh = (src, dest) => existsSync(dest) && statSync(dest).mtimeMs >= statSync(src).mtimeMs;
const sizes = {};
let n = 0;
for (const name of readdirSync(from)) {
  if (!name.endsWith(".png")) continue;
  const src = join(from, name);
  const base = name.slice(0, -4);
  cpSync(src, join(to, name));
  const { width, height } = await sharp(src).metadata();
  // A store image keeps its twice-size drawing beside it (store-images.mjs).
  const double = join(from, `${base}@2x.webp`);
  const widths = existsSync(double) ? [width, width * 2] : width > 1600 ? [Math.round(width / 2), width] : [width];
  for (const w of widths) {
    const dest = join(to, `${base}-${w}.webp`);
    if (w === width * 2) {
      cpSync(double, dest);
      continue;
    }
    if (fresh(src, dest)) continue;
    // Quality 90 keeps the window's thin lines and small text crisp.
    await sharp(src).resize({ width: w }).webp({ quality: 90, smartSubsample: true, effort: 5 }).toFile(dest);
  }
  sizes[base] = { width, height, widths };
  n += 1;
}
writeFileSync(join(to, "sizes.json"), JSON.stringify(sizes));
console.log(`copied ${n} screenshots to public/screens, with WebP copies for each screen`);
