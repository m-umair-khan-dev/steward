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

## Screenshots and sample content

These rules apply to every picture of the app: the site, the README, the
App Center listing and the click-through demo.

1. **Capture, never mock up.** Every picture comes from the running app:
   `make shots` (then copy the captures `docs/screenshots/` already uses),
   `make store-images`, `make demo` and `make readme-gif`. Run all four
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
