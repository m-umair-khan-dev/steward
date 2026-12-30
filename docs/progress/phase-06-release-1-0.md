# Phase 6: Release 1.0 (complete on 26.10, website on hold)

| ID | Task | Status | Notes |
|---|---|---|---|
| P6-T01 | Welcome on first run: demo, tour, make it yours | done | E6-01 |
| P6-T02 | What's New once after an update, from the release notes | done | E6-02 |
| P6-T03 | Preferences: General, Appearance, Shortcuts, Search and Index | done | Preferences pages test; E6-04 |
| P6-T04 | Translations: gettext everywhere, drafts in five languages, pseudo-locale | done | E6-03 |
| P6-T05 | Accessibility pass | done | E6-04 |
| P6-T06 | Desktop file with actions, AppStream, placeholder icons | done | E6-07 (metadata); desktop-actions test |
| P6-T07 | Optional default file manager: FileManager1, folder handler | done | E6-09 |
| P6-T08 | Packaging: cargo-deb, user unit for the indexer, lintian | done | E6-05 (`make deb-test`: apt install in a clean Ubuntu, 6 smoke scenarios); lintian no errors or warnings |
| P6-T09 | apt repository tooling: aptrepo image, publish-apt, dev key, apt-install-e2e | done | E6-06 (`make apt-e2e`: install 1.0.0-1, upgrade to 1.0.0.1-1) |
| P6-T10 | Website | done (in 1.9.0) | Resumed by the product owner on 2026-12-13 and hosted on GitHub Pages (ADR 0018). Astro site in the app's aubergine and cream: an animated hero (Tidy on a loop), twelve feature cards that each show their feature moving, shapes drifting at three depths under every page, scroll reveals, real screenshots, guide pages for the 1.5 features, a download page for the .debs. Motion pauses with a header button, starts paused under reduced motion, and plays only on screen. Layout checked on a phone, a laptop and a monitor. `make site`, `make site-test`, `make site-preview`; CI job `site` in the gate; `.github/workflows/pages.yml` publishes from main. E6-08 Download page (2026-12-14): each button is the file of the newest release (version and date read from the metainfo at build), a snap file for 22.04, the Ubuntu App Center, Copy on every command. The site test was changed, not weakened: it expected the buttons to lead to the releases page and file names with `~ubuntu`, but GitHub publishes them with `.ubuntu`, so the page named files that do not exist; it now checks each button is the right file, shown by its real name, plus the snap and App Center links. |
| P6-T11 | Screenshot generator (`make shots`) | done | 8 screens, light and dark, in artifacts/shots/. The captures' home is /home/alex (a tmpfs in the e2e service), so the path bar shows a real-looking path; docs/screenshots/ retaken after the rename. 2026-12-14: 13 screens with the 1.5 features (palette, columns, archive, tabs, tags); taken on GitHub by the Screenshots workflow (shots.yml, artifact `shots`); `make store-images` frames them into the App Center and README images from site/store/store.html (1920x1200, under 1 MB each) |
| P6-T12 | Release workflow; compose.yaml, compose.test.yaml, compose.prod.yaml | done | Product owner's request (2026-11-24): a merged pull request that raises the version in Cargo.toml releases it: .debs for 24.04, 26.04, 26.10, tag, GitHub Release with SHA256SUMS, snap to edge (docs/release/releasing.md). The apt-repository publish and -dry tags are out until the repository is hosted; `make deb deb-test apt-e2e` still covers it locally. HUMAN: the SNAPCRAFT_STORE_CREDENTIALS secret (docs/release/snap.md) |
| P6-T13 | Report a Bug; SECURITY.md; code of conduct | done | Report-a-bug test |
| P6-T14 | Performance pass, docs/performance/perf.md | done | Search met; launch, big folder and memory missed, explained with issues to file (docs/performance/perf.md) |

E6-10 (the full regression on 24.04 and 26.04) is the final task after
Phase 9 (ADR 0007), not part of this phase's gate.

Decisions and findings:
- Version 1.0.0. Release notes live in site/src/content/changelog/<version>.md
  and feed What's New, the Debian changelog and (later) the site; a version
  without notes does not build.
- Test builds skip the welcome unless STEWARD_NO_WELCOME is set empty (E6-01
  does); release builds always show it on a first run.
- QML strings go through `p.t()` (gettext on the presenter); the five
  catalogs are AI drafts, marked so in their headers (HUMAN review).
  Some messages are sentence fragments joined in code; whole sentences with
  placeholders are a later improvement.
- Steward has one window, so the desktop file's "New Window" brings the window
  forward at the Home folder. A second launch hands its request to the
  running Steward over org.gtk.Actions.
- FileManager1 is served only while Steward runs and Files does not own the
  name; no D-Bus activation file, because it would clash with Nautilus's.
- Smoke scenarios (tests/e2e/test_smoke.py) use only public interfaces so
  they run against the installed release build, which has no Test1. E0-01
  and E1-01 lost the smoke mark: they need Test1.
- Lintian runs in the package stage; the clean install-test image has only
  what a user's machine would.
- Docker's Ubuntu image skips translations; the install-test image re-enables
  them so the test sees what a desktop gets.
- Performance: two fixes; three targets missed and explained in docs/performance/perf.md
  (measured on software OpenGL in a container).
- Scenario change (rule 7): E1-14 accepts a shortcut row named
  "Back: Alt+Left": since P6-T05 each row's accessible name carries its keys,
  so screen readers hear them.
- Bug found by the gate under load: reloading the folder on screen briefly
  emptied the list and dropped the selection (E1-03). The selection is now
  pruned only once a listing is complete.
- Scenario change (rule 7): E3-11 opens the Search and Index page before
  clicking Pause indexing, because P6-T03 moved the index settings there.
