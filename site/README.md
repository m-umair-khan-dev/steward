# Steward's website (P6-T10)

Published on GitHub Pages at <https://m-umair-khan-dev.github.io/steward/>
by `.github/workflows/pages.yml` on every push to main that changes the site
or `docs/screenshots/` (ADR 0018).

| Command | What it does |
|---|---|
| `make site` | Build into `site/dist`, index it for search, check every link |
| `make site-test` | E6-08 in headless Chromium: phone, laptop and monitor |
| `make site-preview` | Serve the build at <http://127.0.0.1:4321/steward/> |

- `src/pages/` the pages; `src/content/docs/` the guide; `src/content/changelog/`
  the release notes, which are also the app's What's New and the Debian
  changelog (keep `summary:` free of ": ", it is read as plain text there).
- `src/components/HeroDemo.astro` and `FeatureDemo.astro` draw the animations
  in HTML and CSS (`public/demos.css`); `Ambient.astro` the drifting shapes.
- `public/theme.js` picks light or dark and motion on or off before the page
  paints; `public/motion.js` plays the animations only on screen.
- Screenshots come from `docs/screenshots/` (`make shots`), copied in before
  each build; they are not kept twice.
- Links inside the site go through `u()` in `src/lib/url.ts`, so it works at
  `/` and under `/steward/`. The guide's Markdown uses relative links.
