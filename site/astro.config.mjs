import { defineConfig } from "astro/config";

// Static site (DESIGN.md §6.2), hosted on GitHub Pages (ADR 0018).
// SITE_URL is the public origin; BASE_PATH the folder it is served from:
// "/steward/" on m-umair-khan-dev.github.io, "/" on a domain of its own.
// The guide's Markdown links to its pages with relative paths, so it needs
// no rewriting for the base folder.
const base = process.env.BASE_PATH || "/";

export default defineConfig({
  site: process.env.SITE_URL || "https://m-umair-khan-dev.github.io",
  base,
  output: "static",
  trailingSlash: "always",
  build: { format: "directory" },
});
