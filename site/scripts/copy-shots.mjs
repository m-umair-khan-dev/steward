// Before every build: the app's screenshots (docs/screenshots, written by
// `make shots` and kept in the repository) go to public/screens, so the site
// and the README show the same pictures without keeping two copies.
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const from = new URL("../../docs/screenshots/", import.meta.url).pathname;
const to = new URL("../public/screens/", import.meta.url).pathname;
mkdirSync(to, { recursive: true });
let n = 0;
for (const name of readdirSync(from)) {
  if (name.endsWith(".png")) {
    cpSync(join(from, name), join(to, name));
    n += 1;
  }
}
console.log(`copied ${n} screenshots to public/screens`);
