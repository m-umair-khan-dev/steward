# Steward's website (P6-T10)

Published on GitHub Pages at <https://m-umair-khan-dev.github.io/steward/>
by `.github/workflows/pages.yml` on every push to main that changes the site
or `docs/screenshots/` (ADR 0018).

| Command | What it does |
|---|---|
| `make site` | Build into `site/dist`, index it for search, check every link |
| `make site-test` | Every site scenario: Chromium first, then every page on 35 screens (Chromium and WebKit) and a click through all 46 demo screens |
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

## Fitting every screen and zoom (P14-T83)

The rules are in [docs/ux-guidelines.md §10](../docs/ux-guidelines.md)
(items 5 and 6). Where they live in the code:

- **Header** (`src/layouts/Base.astro`, the inline script after the glide):
  tries no class, then `nav-snug`, then `nav-snug nav-tight`, then
  `nav-stack`, and keeps the first that puts the links on one row. It sets
  `--header-h` on `<html>` (0 when the header scrolls away, under 500 px
  tall). The CSS for those classes is in `public/styles.css`; the old fixed
  breakpoints apply only without script (`html:not(.js)`).
- **Anything below the header** (sticky side lists, jump targets, Inside's
  bar) uses `var(--header-h, …)`, never a fixed rem.
- **The Try page's window** (`src/components/LiveDemo.astro`, `fit()`):
  sets `--fit-w` to the widest window that fits the height left, picks the
  stacked or the side-column layout (`.ld-rail`) or compact buttons
  (`.ld-compact`), and re-picks the 1x or `@2x` pictures. It runs from a
  `ResizeObserver` and on `resize` (which zoom fires too). A call made
  while one runs waits for the next frame or 100 ms, whichever comes first.
- **Tests**: `tests/display.spec.ts` (every page on every screen in
  `screens`, including the laptop sizes and zoom levels) and the "window
  fits the screen" and "every place that leads on can be seen whole" tests
  in `tests/site.spec.ts`. Add a screen to `screens` rather than a one-off test.
- **Looking at it**: `DISPLAY_SHOTS=1` with the `display` projects writes
  `test-results/display/<screen>/<page>.png`, with animations drawn
  finished. In the container's headless WebKit no animation frame runs, so
  anything that waits for one looks stuck there but not in Safari.
- **Running alongside another run**: give Playwright a config with its own
  port and `outputDir`. Do not run `make site` while a test run serves
  `dist/`: the rebuild makes pages fail mid-run.

## Screenshots and sample content

These rules apply to every picture of the app: the site, the README, the
App Center listing and the click-through demo.

1. **Capture, never mock up.** Every picture comes from the running app:
   `make shots` (then copy the captures `docs/screenshots/` already uses),
   `make store-images`, `make demo` (`make demo only="downloads prefs"`
   for some screens) and `make readme-gif`. Run all four
   together, so the site, the README and the listing show the same release.
   Never edit a capture by hand.
2. **Change what the app shows in the fixture home, not in a capture
   script.** Files come from `docker/scripts/make-fixture-home`; a capture
   script may arrange windows, but must not repaint, replace or add files
   (the demo once repainted the photos, and its Peek showed something no
   screenshot did).
3. **Sample content looks real and looks like Steward.** Photos, wallpapers
   and videos are illustrations drawn by `tests/tools/make_fixture_media.py`
   in Steward's colours; PDFs are laid-out documents (an invoice, a boarding
   pass, a statement); screenshots and screen recordings are Steward's own.
   No flat colours, placeholders or stock photos, and nothing copied from
   anywhere (AGENTS.md rule 12). Each new file goes in that script and in
   `tests/fixtures/media/SOURCES.md`.
4. **Keep what the tests read.** A file keeps its name, size, times and
   text; duplicates stay identical. Bump `RECIPE_VERSION`, then run
   `tests/fixtures` and the scenarios that open the changed folders.
5. **A file that should show a thumbnail needs a thumbnailer.** Steward
   thumbnails any type the system has a thumbnailer for. Install it in the
   dev image (`docker/desktop.Dockerfile`), as an Ubuntu desktop has it, and
   check the card shows it (E14-57 does PDFs and videos).
6. **Look before you commit.** Open the new captures in light and dark and
   check that every card shows a thumbnail where a desktop would.
7. **The mascot** (the folder icon with a face) appears only where the owner
   has approved it; see `docs/progress/human-checks.md`.
