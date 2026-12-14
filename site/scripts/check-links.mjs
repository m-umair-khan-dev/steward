// E6-08: every link and picture inside the built site leads somewhere.
// Reads dist/ and checks each local href and src against the files there.
// The base folder (BASE_PATH, "/steward/" on GitHub Pages) is taken off
// first. Links to other sites are not fetched.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const dist = process.argv[2] || "dist";
const base = (process.env.BASE_PATH || "/").replace(/\/?$/, "/");
const pages = [];
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) walk(path);
    else if (name.endsWith(".html")) pages.push(path);
  }
};
walk(dist);

const broken = [];
for (const page of pages) {
  const html = readFileSync(page, "utf8");
  for (const [, url] of html.matchAll(/(?:href|src)="([^"#?]+)[^"]*"/g)) {
    if (/^(https?:|mailto:|data:|\/\/)/.test(url) || !url.startsWith("/")) continue;
    if (!url.startsWith(base)) { broken.push(`${page}: ${url} is outside ${base}`); continue; }
    const rest = url.slice(base.length);
    const file = join(dist, rest);
    const ok = existsSync(file) && (statSync(file).isFile() || existsSync(join(file, "index.html")));
    if (!ok) broken.push(`${page}: ${url}`);
  }
}
if (broken.length) {
  console.error(`${broken.length} broken links:\n${broken.join("\n")}`);
  process.exit(1);
}
console.log(`${pages.length} pages, every local link and picture found`);
