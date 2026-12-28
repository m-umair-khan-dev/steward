// E6-08: the built site in a headless browser (DESIGN.md §6.2). Serves dist/
// with `astro preview` under the same base folder as GitHub Pages.
import { defineConfig, devices } from "@playwright/test";

const base = (process.env.BASE_PATH || "/steward/").replace(/\/?$/, "/");

export default defineConfig({
  testDir: "tests",
  timeout: 30_000,
  retries: 0,
  reporter: [["list"]],
  outputDir: "test-results",
  use: { baseURL: `http://127.0.0.1:4321${base}`, trace: "retain-on-failure" },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"] }, testIgnore: ["display.spec.ts", "try-crawl.spec.ts"] },
    // E6-14, every page on every screen: a pass of its own (`--project=display
    // --project=display-webkit`), so its two thousand pages do not share the
    // machine with the timing tests above. WebKit is Safari's engine, for the
    // iPhone and iPad screens.
    { name: "display", use: { ...devices["Desktop Chrome"] }, testMatch: "display.spec.ts" },
    { name: "display-webkit", use: { ...devices["Desktop Safari"] }, testMatch: "display.spec.ts" },
    // E6-18's crawl over the Try page's 46 screens: also in the second pass.
    { name: "crawl", use: { ...devices["Desktop Chrome"] }, testMatch: "try-crawl.spec.ts" },
  ],
  webServer: {
    command: "npx astro preview --host 127.0.0.1 --port 4321",
    url: `http://127.0.0.1:4321${base}`,
    reuseExistingServer: false,
    timeout: 60_000,
    env: { BASE_PATH: base },
  },
});
