# Progress

Read this first in every session (AGENTS.md rule 2). Update it before stopping.

## Current phase

**Phase 8: Around the desktop**, complete on 26.10 for what can be built
without a human (gate green 2026-11-22: lint, 137 unit and integration
tests, 119 end-to-end scenarios). Not done: P8-T05 (Shell extension, waits
for spike P8-S1 and decision O4) and the phone tasks (on hold by the
product owner's decision). The desktop checks are on the HUMAN list.
**Phase 9: Reach** started 2026-11-22 at the product owner's request.

## Release targets

Develop and gate on **Ubuntu 26.10** (ADR 0007). 24.04 and 26.04 are tested once
the whole project is complete. Code stays within the 24.04 APIs (ADR 0001).

## Phase 0: Foundations, harness and spikes (complete)

| ID | Task | Status | Notes |
|---|---|---|---|
| P0-T01 | Repository skeleton | done | |
| P0-T02 | Cargo workspace | done | |
| P0-T03 | Docker images, Compose, Makefile | done | Images for 24.04, 26.04, 26.10 |
| P0-T04 | Hello window | done | |
| P0-T05 | Fixture home and guard | done | 13 generator tests |
| P0-T06 | Headless runner and end-to-end harness | done | Real key presses work (ADR 0003) |
| P0-T07 | CI workflow | done | Runs on GitHub on every pull request and push to main: the full gate on 26.10 and the .deb for 24.04, 26.04 and 26.10; `gate` is the required check on main (docs/releasing.md). GitHub's Ubuntu 24.04 runners block unprivileged user namespaces, which bwrap needs (thumbnails, search inside files: E1-09, E1-15, E7-08, E7-09 failed there); the workflow turns that AppArmor restriction off on the runner. The first GitHub runs also found: E2-03/E2-04 moved on before Ctrl+C took effect (they now wait for it, as E2-06 does); and Store::open could fail with "database is locked" when two processes opened a new app.db at once, because SQLite does not wait through busy_timeout for the WAL switch (220 of 300 local runs of the store race test failed; now it retries, 0 of 300). fixture_agreement's the_listing_follows_changes_on_disk then failed on GitHub: a file lookup that finished after a rename put the old name back in the listing; the folder model now drops lookups overtaken by a newer change to the same name (2 of 60 runs failed under load before, 0 of 200 after). E2-10 then failed the same way as E2-03 (the paste went to the folder before the copy had registered, so no "Could not" toast); every Ctrl+C/Ctrl+X in E2-05, E2-07, E2-10, E2-11 and E2-12 now waits for canPaste, and E2-12 waits for the paste before stopping the app |
| P0-S1 | Spike: library versions | done | ADR 0001 |
| P0-S2 | Spike: headless compositor | done | ADR 0002: mutter default, weston fallback |
| P0-S3 | Spike: accessibility tree and input | done | ADR 0003: both work |
| P0-S4 | Spike: GUI from the container | done | ADR 0004: Broadway on Docker Desktop |
| P0-S5 | Spike: bwrap in containers | done | ADR 0005: works without a fresh /proc |
| P0-S6 | Spike: Trash and monitors | done | ADR 0006: work on tmpfs |

Gate results on 26.10: lint ok; 6 Rust and 13 fixture tests pass; end-to-end
E0-01 to E0-05 plus the key-press harness test pass. The same also passed on
24.04 before ADR 0007.

Scenario fix recorded under rule 7: E0-02 first targeted a "Close" button by
role "button" (AT-SPI calls it "push button" on 24.04) and without a scope (the
window has its own "Close"). It now targets `within="About"`, and the helper
treats role names that changed between releases as the same.

## Phase 1: Browse (complete on 26.10, pending HUMAN sign-off)

Gate on Ubuntu 26.10, 2026-11-19: `make check` green. Lint ok; 35 Rust tests
and 13 fixture tests pass; end-to-end E0-01 to E0-05, the key-press harness
test and E1-01 to E1-18 pass.

| ID | Task | Status | Notes |
|---|---|---|---|
| P1-T01 | Folder listing in core | done | `FolderModel` (L2) |
| P1-T02 | Kind table | done | Adds an Audio kind |
| P1-T03 | Grid and list views | done | E1-01, E1-02, E1-08 |
| P1-T04 | Navigation | done | E1-03 |
| P1-T05 | Path bar | done | E1-04 (real keys, Tab completion) |
| P1-T06 | app.db, sidebar | done | E1-10 |
| P1-T07 | Grouping, summary, chips, status | done | E1-01, E1-05 |
| P1-T08 | Thumbnails | done | E1-09 |
| P1-T09 | Preview pane | done | E1-03 |
| P1-T10 | Live refresh, hidden files, sort, per-folder memory | done | E1-02, E1-06, E1-07 |
| P1-T11 | Open and Open With | done | E1-12 |
| P1-T12 | Settings and Preferences | done | E1-02, E1-13 |
| P1-T13 | Empty, denied, gone, loading states | done | E1-11 |
| P1-T14 | Menus, shortcuts window, About | done | E1-14, E0-02 |
| P1-T15 | Qt/QML front end (ADR 0009) | done | All earlier scenarios pass on the Qt build |
| P1-T16 | Reference look (ADR 0008) | done, HUMAN sign-off | Review `artifacts/screens/` against `fileosmac/screenshots/smart-downloads.png` |
| P1-T17 | "Filter this folder" | done | E1-16 |
| P1-T18 | Collapsible sidebar and rail | done | E1-17; hover slide-out is on the HUMAN list |
| P1-T19 | Motion | done | E1-18 |

T15 to T19 share one commit: they were built as one QML tree and do not split
into working pieces.

Scenario fixes recorded under rule 7 (toolkit switch, ADR 0009):
- E0-02 expected the dialog type "AdwAboutDialog"; the Qt build reports "about".
- E1-14 expected GTK accelerator names (`<Control>l`); the table now uses Qt
  key-sequence syntax (`Ctrl+L`). The shortcuts themselves are unchanged.

Bugs found and fixed while bringing up the Qt build:
- The test state could say "ready" one main-loop turn before the controller
  rebuilt its item list, so `Select` right after loading found nothing (E1-03).
  The controller now reports the load state as of its own last rebuild.
- A grid rebuild could cancel the thumbnails the new cards had just asked for:
  Qt destroys old cards after creating new ones. Cards now report on-screen by
  file URI with a count (E1-15 caught it).
- Ctrl- and Shift-click read modifiers from the wrong object and never worked.

Review screenshots: `docker compose -f compose.desktop.yaml run --rm e2e
docker/scripts/run-e2e python3 tests/tools/capture_screens.py` writes
`artifacts/screens/`.

## Phase 2: File operations and Undo (complete on 26.10)

Gate on Ubuntu 26.10, 2026-11-19: `make check` green. Lint ok (with the E2-13
ops check); 64 Rust tests (22 engine L2 tests) and 13 fixture tests pass;
end-to-end E0-01 to E2-14 (38 scenarios) pass.

| ID | Task | Status | Notes |
|---|---|---|---|
| P2-T01 | `core::ops`: operations, batches, queue, progress, cancel | done | L2 tests per operation |
| P2-T02 | Journal, undo and redo, never overwrite, partial batches | done | L2 tests for every undo edge case |
| P2-T03 | New folder, rename in place, Move to Trash, duplicate | done | E2-01, E2-02 |
| P2-T04 | Clipboard: text/uri-list and gnome-copied-files | done | E2-03, E2-04, E2-08 (verified headless with wl-paste/wl-copy) |
| P2-T05 | Drag and drop | done, HUMAN | L2 for the decision; the gesture is on the HUMAN list |
| P2-T06 | Clash dialog | done | E2-05 |
| P2-T07 | Queue UI with progress and Cancel | done | E2-07 |
| P2-T08 | Toasts with Undo; Ctrl+Z, Ctrl+Shift+Z; menu names the undo | done | E2-01 to E2-04 |
| P2-T09 | Trash view: list, Put Back, Empty Trash asks | done | E2-09 |
| P2-T10 | Context menus | done | Items, selection, background, Trash |
| P2-T11 | Failure handling | done | E2-10; disk full reported (seen in E2-07's first run) |
| P2-T12 | Crash safety | done | E2-11, E2-12 |
| P2-T13 | Static ops check in `make lint` | done | E2-13 |

Decisions:
- ADR 0010: the Trash is implemented directly (FreeDesktop spec) instead of
  `g_file_trash`, so Undo knows each item's exact place.
- Copies use our own block loop (not `g_file_copy`): precise progress and
  cancel, and holes stay holes. GIO's copy filled the test tmpfs with a 2 GB
  sparse file.
- Undo of a copy sends the copy to the Trash rather than deleting it, so Undo
  itself never loses data.
- Test hook `STEWARD_OPS_STEP_DELAY_MS` (e2e builds only) slows each step so a
  test can cancel or kill midway (E2-07, E2-11).

Harness fix (rule 7, not a weaker test): the compositor could drop the very
first key press after launch; the harness now sends a lone Shift once the
window is active, before the test's keys.

UI follow-up from the product owner (2026-11-19): the sidebar was restyled
closer to the reference (larger app row, headings and rows, lighter panel,
collapsible "Locations ›"). The reference's Workspaces, Bookmarks and Tools
sections arrive with Phases 4, 5 and 7.

## Phase 3: Index, folder sizes, search and Peek (complete on 26.10)

Gate on Ubuntu 26.10, 2026-11-20: `make check` green. Lint ok; 74 Rust tests
and 13 fixture tests pass; end-to-end E0-01 to E3-12 (49 scenarios) pass.
E3-10: one million entries, p95 32 to 36 ms against a 50 ms limit
(`artifacts/perf/E3-10.json`).

| ID | Task | Status | Notes |
|---|---|---|---|
| P3-T01 | `steward-indexer`: crawl at idle priority, batched writes, exclusions | done | L2 count equals the manifest |
| P3-T02 | `index.db` with a trigram name index | done | L2 |
| P3-T03 | Size and count roll-up, incremental | done | L2, E3-02 |
| P3-T04 | Watching (GIO monitors, inotify); timed re-crawls past the limit; Notify from the app | done | E3-05, E3-06 |
| P3-T05 | D-Bus control; systemd user unit and activation file | done | E3-11, E3-12; unit and service file in `data/` |
| P3-T06 | Folder cards with count and size; two-level outline | done | E3-02 |
| P3-T07 | Search overlay on Ctrl+K | done | E3-03 |
| P3-T08 | Ranking; a new keystroke supersedes the last query | done | L1, E3-10 |
| P3-T09 | Result keys | done | E3-04 |
| P3-T10 | Folder names in the path bar | done | E3-09 |
| P3-T11 | Peek: images, PDF, text and code, audio and video, Info | done | E3-08 |
| P3-T12 | Preferences › Search and index | done | E3-11 |
| P3-T13 | The index skips ~/.cache and ~/.vscode/extensions (product owner's decision, 2026-11-26) | done (CI) | After a fresh install the indexer kept working: other apps (VS Code's extension updates, GNOME Software's icon cache, browsers) rewrite those folders all the time. Rules::for_home now skips all of ~/.cache (it was only Steward's and the thumbnails) and ~/.vscode/extensions; Free Up Space measures caches itself, so it is unaffected. The home folder's rolled-up size no longer counts caches. Unit test for the rules; E3-01's expected count leaves out the fixture's cache files. The Rust test of the same name (crates/core/tests/index.rs) was missed and failed on main after the merge; it now subtracts the same files. From 2026-11-26 tests run only in GitHub's CI, not on the product owner's machine |

Scenario adjustment (rule 7): E3-01 and E3-07 compare the index with the
manifest plus `.config/dconf/user`, the settings database that the session
writes into the home as soon as a setting changes. The manifest only knows
the planted files; that database is real user data and the index is right
to count it. Two harness leaks were fixed instead of adjusting the test:
Mesa's shader cache (written by the app) and mutter's session state no
longer land in the test home.

Bugs found while bringing it up:
- The indexer's Pause handler re-entered its own state through the
  settings "changed" signal; settings reactions now wait a main-loop turn.
- Search first read full rows for up to 10,000 candidates (p95 53 ms); it
  now ranks on names and reads full rows only for the results shown.
- The E3-10 timing test starved a file-monitor test when run in parallel;
  nextest now runs it alone (`.config/nextest.toml`).

## Phase 4: Smart Downloads, Dual pane and Workspaces (complete on 26.10)

Gate on Ubuntu 26.10, 2026-11-20: `make check` green. Lint ok; 82 Rust tests
and 13 fixture tests pass; end-to-end E0-01 to E4-14 (64 scenarios) pass.

| ID | Task | Status | Notes |
|---|---|---|---|
| P4-T01 | `core::plan`, fake clock `STEWARD_FAKE_NOW` | done | L1 |
| P4-T02 | Tidy planner | done | L1 against the manifest |
| P4-T03 | Tidy plan dialog and run; one Undo; Ctrl+Shift+O | done | E4-01 to E4-05 |
| P4-T04 | `core::dupes` with a hash cache | done | L2 with planted duplicates |
| P4-T05 | Downloads panel: space by kind, suggestions (`PackageDb`) | done | E4-06, E4-07 |
| P4-T06 | Preference: which folder is Downloads | done | E4-08 |
| P4-T07 | Dual pane | done | E4-09, E4-10 |
| P4-T08 | Workspaces: model, sidebar, page, add by menu or drop | done | E4-11 |
| P4-T09 | Workspace resilience: inode, Locate…, unplugged, Alt+1–9 | done | E4-12, E4-13 |
| P4-T10 | Folder symbols and colours, attributes with a database fallback | done | E4-14 |

Decisions and findings:
- Index schema 2 (rebuilt by itself): a size index for duplicate candidates
  and the filesystem and inode of each entry for re-finding workspace items.
- Folder-symbol rules run in this order: chosen, special folders, projects
  (.git or a build file), name words, majority kind. Name words come before
  the majority kind because E4-14 wants "Invoices" (three PDFs) to show the
  receipt symbol and a mostly-PDF folder the PDF symbol.
- The fixture plants no Git repository; E4-14 creates `.git` in "School" so
  the rule is shown to work on contents, not names.
- E4-11's second volume is `/dev/shm`, a separate tmpfs in the container.
- Test environment: the e2e container's `/tmp` now allows running programs
  (Docker's tmpfs default is noexec), so tests can put stand-ins such as
  `dpkg-query` on PATH as DESIGN.md §10.2 intends.

Bugs found and fixed:
- Return in the rename field also reached the folder view (Qt's TextInput
  passes Return on after "accepted") and opened the item just renamed. Seen
  as "No app could open notes.txt" in E2-01 since Phase 2; E2-01 now checks.
- The workspace banner rendered dark grey: the colour helper did not accept
  colour names.

## Phase 5: Smart Clean, Installed and About This Computer (complete on 26.10)

Gate on Ubuntu 26.10, 2026-11-20: `make check` green. Lint ok; 107 Rust tests
and 13 fixture tests pass; end-to-end E0-01 to E5-11 (75 scenarios) pass.

| ID | Task | Status | Notes |
|---|---|---|---|
| P5-S1 | Spike: last-launched date; system sizes without root | done | ADR 0011: no trustworthy date, "Unused apps" dropped |
| P5-T01 | `Suggester` trait, registry, scan that reports each card | done | L2 `crates/core/tests/clean.rs` |
| P5-T02 | Disk overview: free space, parts, the ring | done | E5-01 |
| P5-T03 | Eight suggesters; allow-list in `data/clean/dev-caches.toml` | done | L2 per card against the manifest; E5-01 to E5-04 |
| P5-T04 | Overview: two groups with totals, Looking…, Look Again, headline | done | E5-01 |
| P5-T05 | Review page: reasons, ticks, Tick all, Keep, Peek, Show in folder, sticky bar | done | E5-04 |
| P5-T06 | Move to Trash as one batch, sized toast, Undo; Trash and Empty Trash on the page | done | E5-05, E5-06 |
| P5-T07 | "Needs administrator": sizes and commands to copy, nothing run | done | E5-07 |
| P5-T08 | `core::packages`: ten sources, parsers on recorded output | done | L1 `crates/core/tests/packages.rs` |
| P5-T09 | Installed view: tool chips, filters, why, sizes, Save List, remove command | done | E5-08, E5-09 |
| P5-T10 | `core::sysinfo`: `SysProbe` with real and fixture probes | done | L1 with `tests/data/sysinfo/fixture.json` |
| P5-T11 | About This Computer: Hide Names, Copy as Text, from the computer row | done | E5-10; E5-11 read-only proof |

Decisions and findings:
- Smart Clean has eight cards (ADR 0011). Each path belongs to the first card
  that finds it (cards are in the overview's order), so no size is counted
  twice. Big files are files of 256 MB or more outside hidden folders.
- The disk bar shows "Your files", "Apps" (dpkg's installed sizes, Snap
  images, system Flatpaks; only when /usr is on the home disk), "In the
  Trash" and "System and other". DESIGN.md §4.3 lists System and Other
  separately; telling them apart needs root, so they are one part.
- Battery facts come from `/sys/class/power_supply` (readable by everyone)
  rather than UPower; the numbers are the same, and the cycle count is only
  there anyway.
- Installed asks each tool read-only, and makes sure asking writes nothing:
  - Cargo runs only when its install records exist, because
    `cargo install --list` creates them otherwise.
  - npm runs with logs and the update check off.
  - pip runs without its version check.
  - Homebrew is told not to update itself.
  - pipx is read from each venv's `pipx_metadata.json`, because running pipx
    logs the run.
- Hashing for duplicates opens files with `O_NOATIME`: reading a file to
  compare it is not opening it, and "not opened for 90 days" must stay true.
- The Trash folders are made when something is first trashed or the Trash is
  opened, no longer at start-up: starting the app and only reading must
  change nothing (E5-11).
- Tool pages (Free Up Space, Installed, About) cover the folder like a
  workspace page. The header shows the tool's name, the folder controls and
  path bar hide, and Back returns to the folder.
- Fixture recipe 2 adds the following, plus every card's expected items in
  the manifest:
  - folders called `cache` that are not on the allow-list (E5-03);
  - a symlink to Documents inside the npm cache (E5-06);
  - Snap and Flatpak leftovers, one of them still installed;
  - two more duplicate sets.

Test harness fixes:
- Each test's home is a `cp -a` copy of the fixture. Copying reads every
  file, which moves the source's access times to now, and `cp -a` carries
  those over. So the planted "not opened for 200 days" never reached a test.
  The harness now records the planted times when the fixture is built and
  puts them back on every copy.
- `tests/e2e/harness/fakes.py`: stand-ins for system tools that log every
  call and answer with recorded output (longest matching arguments win).
  E5-07 checks from that log that nothing was run as administrator.
- E2-08's docstring named an ADR 0011 about the clipboard that was never
  written. The reference is removed; the test still skips when the
  compositor offers no clipboard to other clients.
- Qt's shader cache (`~/.cache/qtshadercache-*`) counts as the app's own
  data in read-only checks.

## Phase 6: Release 1.0 (complete on 26.10, website on hold)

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
| P6-T10 | Website | in CI | Resumed by the product owner on 2026-12-13 and hosted on GitHub Pages (ADR 0018). Astro site in the app's aubergine and cream: an animated hero (Tidy on a loop), twelve feature cards that each show their feature moving, shapes drifting at three depths under every page, scroll reveals, real screenshots, guide pages for the 1.5 features, a download page for the .debs. Motion pauses with a header button, starts paused under reduced motion, and plays only on screen. Layout checked on a phone, a laptop and a monitor. `make site`, `make site-test`, `make site-preview`; CI job `site` in the gate; `.github/workflows/pages.yml` publishes from main. E6-08 Download page (2026-12-14): each button is the file of the newest release (version and date read from the metainfo at build), a snap file for 22.04, the Ubuntu App Center, Copy on every command. The site test was changed, not weakened: it expected the buttons to lead to the releases page and file names with `~ubuntu`, but GitHub publishes them with `.ubuntu`, so the page named files that do not exist; it now checks each button is the right file, shown by its real name, plus the snap and App Center links. |
| P6-T11 | Screenshot generator (`make shots`) | done | 8 screens, light and dark, in artifacts/shots/. The captures' home is /home/alex (a tmpfs in the e2e service), so the path bar shows a real-looking path; docs/screenshots/ retaken after the rename. 2026-12-14: 13 screens with the 1.5 features (palette, columns, archive, tabs, tags); taken on GitHub by the Screenshots workflow (shots.yml, artifact `shots`); `make store-images` frames them into the App Center and README images from site/store/store.html (1920x1200, under 1 MB each) |
| P6-T12 | Release workflow; compose.yaml, compose.test.yaml, compose.prod.yaml | done | Product owner's request (2026-11-24): a merged pull request that raises the version in Cargo.toml releases it: .debs for 24.04, 26.04, 26.10, tag, GitHub Release with SHA256SUMS, snap to edge (docs/releasing.md). The apt-repository publish and -dry tags are out until the repository is hosted; `make deb deb-test apt-e2e` still covers it locally. HUMAN: the SNAPCRAFT_STORE_CREDENTIALS secret (docs/snap.md) |
| P6-T13 | Report a Bug; SECURITY.md; code of conduct | done | Report-a-bug test |
| P6-T14 | Performance pass, docs/perf.md | done | Search met; launch, big folder and memory missed, explained with issues to file (docs/perf.md) |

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
- Performance: two fixes; three targets missed and explained in docs/perf.md
  (measured on software OpenGL in a container).
- Scenario change (rule 7): E1-14 accepts a shortcut row named
  "Back: Alt+Left": since P6-T05 each row's accessible name carries its keys,
  so screen readers hear them.
- Bug found by the gate under load: reloading the folder on screen briefly
  emptied the list and dropped the selection (E1-03). The selection is now
  pruned only once a listing is complete.
- Scenario change (rule 7): E3-11 opens the Search and Index page before
  clicking Pause indexing, because P6-T03 moved the index settings there.

## Phase 7: Developer and content tools (complete on 26.10)

| ID | Task | Status | Notes |
|---|---|---|---|
| P7-S1 | Spike: Git library | done | gix 0.90, read-only (status, sha1) |
| P7-T01 | Git chip | done | E7-01, E7-02 |
| P7-T02 | Open In | done | E7-03 |
| P7-T03 | Path-bar commands | done | E7-03 |
| P7-T04 | core::agents | done | ADR 0013; E7-04 |
| P7-T05 | Local servers with Stop | done | E7-05 |
| P7-T06 | AI Agents view | done | E7-04, E7-05 |
| P7-T07 | Markdown view | done | E7-06. Remote images (inline, reference and `<img>`) are removed before QML renders; local images only from the document's folder |
| P7-T08 | Bookmarks | done | E7-07. `ureq` (rustls) fetches title and picture, bounded in time and size; the Preferences switch turns it off. Four views; paste, drop, Add Link (Ctrl+Shift+L) |
| P7-T09 | Content search | done | E7-08, E7-09. The indexer reads text in `bwrap` (ADR 0005 profile) by running itself as `steward-indexer extract FILE`; 20 s limit; Home only, plus the `content-folders` setting (no Preferences UI for it yet). `poppler-utils` added to the image and to Recommends; `bubblewrap` added to Depends |
| P7-T10 | `steward` command-line tool | done | E7-10. Commands live in `steward_core::cli`; `steward` forwards them to the running window (or runs them at start-up); `steward-cli` does the same without Qt and starts `steward` when none runs (not packaged). Desktop action "Add Link". Man page updated |
| P7-T11 | Customisable shortcuts | done | E7-11. Changes are kept in the `shortcuts` setting (a{sas}) over the built-in table; Preferences › Shortcuts records a key (app shortcuts pause meanwhile), clears one, restores defaults, and refuses a key already in use with a message. A filter field finds a shortcut |

Notes:
- Scenario change (rule 7), E7-06: the check that "a remote image causes no
  request" looks at image syntax in the preview text, because a reference
  definition line (`[r]: http://…`) stays in the text as a link target and
  loads nothing; the test server's request log is the real proof.
- Scenario change (rule 7), E1-18: the scenario now takes up to four frames
  during the flight and needs one that differs from both the start and the
  end, instead of a single frame. One screenshot takes about a fifth of the
  0.7 s flight, so on a loaded machine the single frame sometimes landed at
  take-off (differences 0.56 to 0.97 against the 1.0 threshold). What it
  checks is unchanged: motion over several frames, not a jump.
- Fix found by the gate: when the index changed while search was open, the
  query ran again and the selection jumped back to the first result, so
  Enter could open a different file than the one chosen (E3-04 failed under
  load). A re-run now keeps the chosen result.
- Product owner's request (2026-11-22), outside DESIGN's task list: colour
  options. Style "System" takes Ubuntu's accent colour (GNOME 47+
  `accent-color`, or the Yaru variant on 24.04), live; Light and Dark offer
  Steward's own colours (purple, blue, teal, green, orange, rose, graphite),
  each with a light and a dark shade; folders follow the colour.
- 2026-11-21: the product owner deleted all Docker images and volumes to free
  disk space; the dev image and fixture were rebuilt.

## Phase 8: Around the desktop (complete on 26.10, HUMAN checks pending)

| ID | Task | Status | Notes |
|---|---|---|---|
| P8-S1 | Spike: shortcut, tray, extension | deferred to HUMAN | Built on the named fallbacks until checked on real 24.04/26.04 (ADR 0014) |
| P8-S2 | Spike: phones | on hold | Product owner's decision |
| P8-T01 | Shelf window | done | E8-01 to E8-04. Its own window; pins (defaults until chosen), Holding in app.db (migration 6), latest downloads, quick access, result line with Undo; `app.shelf`, `steward shelf`; "Add to Holding" and "Pin to Shelf" in the item menu |
| P8-T02 | Shelf shortcut; "Shelf and tray" page | done | E8-07. GNOME custom keybinding running `steward shelf` (ADR 0014), off by default, removed when turned off; default Ctrl+Alt+Space, changeable on the new "Shelf and Tray" page |
| P8-T03 | Tray icon; open at login | done | E8-06. StatusNotifierItem with its own bus name (off by default); click toggles the Shelf, middle click shows the window; re-registers when the panel appears. Open at login writes an autostart entry that runs `steward --background` (no window). With the icon on, closing the window keeps Steward running |
| P8-T04 | Shell search provider | done | E8-05. org.gnome.Shell.SearchProvider2 on the app's bus name for workspaces, collections and links (a switch each, on the Search page); ini and a D-Bus service file (starts `steward --background`) packaged |
| P8-T05 | Shell extension | waits for P8-S1 and decision O4 | HUMAN |
| P8-T06 to P8-T08 | Phone | on hold | Product owner's decision |

## Phase 9: Reach (in progress)

| ID | Task | Status | Notes |
|---|---|---|---|
| P9-T01 | Capability detection | done | E9-01. `steward_core::sandbox` detects Flatpak, Snap or the test switch; the Installed page, the installers and leftovers cards and the administrator rows explain why |
| P9-T02 | Flatpak manifest and build | built offline; Flathub lint clean but for the public repo; E9-02 open | ADR 0015. `make flatpak` builds offline from cargo-sources.json (packaging/flatpak/cargo-sources.py, from Cargo.lock) on KDE 6.11. flatpak-builder-lint: manifest clean; the repo check's remaining errors (screenshots, homepage) need the public GitHub repo. Next: E9-02 (smoke scenarios inside the bundle) |
| P9-T03 | The Flatpak with every release (product owner, 2026-12-15) | in review (CI) | The release workflow builds the Flatpak after the GitHub Release exists (`make flatpak`, as locally), with cargo-sources.json regenerated from Cargo.lock first so it cannot go stale, and attaches `steward_<version>_x86_64.flatpak` and its .sha256; a last job then rebuilds the website, so the download page shows the new files (a release made with the workflow token starts no workflow by itself). `docker/scripts/build-flatpak` passes STEWARD_ONEDRIVE_CLIENT_ID/TENANT into the build through a temporary copy of the manifest (flatpak-builder passes no environment), so the Flatpak has the built-in OneDrive sign-in like the .deb. 1.6.0 was built locally (10.5 MB) and checked in the build container: installs as 1.6.0, has steward, steward-indexer, steward-cloud, pdftotext and five translations, and runs (`steward mcp` reads its settings). Not yet checked on a desktop; E9-02 (the smoke scenarios inside the bundle) stays open |
| P9-T04 | Download page: where the Flatpak runs (product owner, 2026-12-15) | done | Logos of 16 distributions (Simple Icons 16.41.0, kept in `site/src/lib/distros.ts`, no outside requests) on the Flatpak card; the install steps group them as RPM-based, Arch-based, Debian-based and others, each with its own command to get Flatpak, and say there is no .rpm. A note credits the logos and says they are their owners' trademarks. The Red Hat logo is left out (its trademark rules are strict); RHEL is named in text. Site test extended. |
| P9-T03 | Translation workflow; more languages | on hold | Product owner's decision (2026-11-23): both more languages and the hosted translation service |
| P9-T05 | Snap for the Snap Store and App Center (product owner's request, 2026-11-23) | built; revision 1 uploaded, awaiting store review | `snap/snapcraft.yaml`, docs/snap.md. Builds in LXD and installs; starts, owns its bus name and creates its window (this machine had no monitor connected, so the window was not seen). Revision 1 (1.0.0) uploaded with `--release=edge`; held for manual review because of the two dbus slots. HUMAN: post the review request on forum.snapcraft.io (store-requests), check the window on a real screen, then `snapcraft release steward 1 stable` |
| P9-T04 | Browser extension (optional) | done (manual check pending) | `browser-extension/`: toolbar button and link menu; native host runs `steward add-link` (web addresses only, no shell); tested by feeding the host a message. Firefox host manifest packaged; Chromium needs the store ID (HUMAN) |

## Phase 10: The UI with the real mouse (product owner's request, 2026-11-24)

Accessibility actions call a control's handler directly, so the earlier
scenarios could not see bugs in Qt's pointer delivery. Phase 10 clicks with
the real pointer (mutter's remote desktop) in three passes: a targeted
scenario per reported bug, a sweep that clicks every control on every screen
and dialog, and a long random run.

| ID | Task | Status | Notes |
|---|---|---|---|
| P10-T01 | Real pointer clicks in the harness; Preferences tabs | done | E10-01. `App.click_at`/`mouse_click` click at a control's centre (AT-SPI SCREEN extents, which on Wayland are the main window's; Qt counts WINDOW extents from the nearest dialog). Mutter drops the first pointer motion of a remote-desktop session, so the harness spends it on a move first. Found and fixed: a tap on a Preferences tab also reached the Sheet backdrop's TapHandler and closed the dialog (every Sheet; only a tap outside the card closes it now); `dialogData` was `null` while no dialog was open, so WorkspaceDialog and FolderStyleDialog logged TypeErrors at start-up. E10-01 fails without the Sheet fix |
| P10-T02 | Sweep: every control on every screen | done | E10-02, one test per screen (27: folders, two panes, search, Peek, the five tool pages, every Preferences tab, nine dialogs, four menus), harness/sweep.py. About 830 real clicks; after each: the app runs, goes idle within 10 s, logs no QML error, and a dialog stays open when a setting is changed. Clean after P10-T01's fixes. Open With needs an app for text files: the sweep writes two harmless .desktop files and a mimeinfo.cache (GIO matches types through it) into the fixture home. Runs about 35 minutes |
| P10-T03 | Each control does what its label says | done | E10-03 (13 scenarios, real pointer): four Preferences settings change and survive a restart; Pause indexing; header View, Sort, Descending, Larger; sidebar places, Back, Forward, the three tools, Collapse; the background menu (New Folder, Select All, Show Hidden Files); the item menu (Duplicate, Copy, Move to Trash, then Undo from the main menu); the main menu opens Preferences, Keyboard Shortcuts and About, and Close closes them; Light and Dark. Found: at 800 px the sidebar's Tools list scrolls under the Computer row, and accessibility still calls AI Agents "showing" (2 px of it are); the scenario scrolls the sidebar first. The sweep cannot tell such a clipped control from a visible one, so its click there lands on the Computer row (reported as "changed the screen", not as a problem) |
| P10-T04 | Long random run | done | E10-04 (tests/e2e/test_p10_monkey.py): random clicks on showing controls, right-clicks, the wheel, keys and typing from a seed; after every step the app runs, goes idle within 10 s and logs no QML error; steps in artifacts/e2e/monkey/steps.jsonl. The gate runs 200 steps (seed 20261124, about 5 minutes); `make e2e k=E10_04 steps=N seed=S` for longer runs. 2000 steps with seed 7 passed (42 minutes). The window's own Close button is left out while no dialog is open: it quits the app, as it should |
| P10-T05 | Sweep setup waits for the listing (first GitHub run) | done | E10-02 "symbol and colour dialog" failed on GitHub: at start-up the app is already in the home folder, but its listing was still loading, so selecting Documents did nothing. The setup now waits for the listing and retries the selection until it holds; the selecting screens pass with every core busy |

## Phase 11: Feedback from GitHub issues (product owner's request, 2026-11-26)

| ID | Task | Status | Notes |
|---|---|---|---|
| P11-T01 | Sidebar: hidden Favorites come back from Preferences; keep the sidebar open (issue #4) | done (CI) | Preferences › General has a Sidebar section: "Keep sidebar open" (the sidebar-visible setting), a switch per Favorites entry (hidden ones included, in the user's order) and Restore Sidebar. Hiding from the right-click menu shows "<name> hidden. Bring it back in Preferences › General." with Undo; that Undo runs win.sidebar-show, not the operations journal (new ToastWithUndo event). The slide-out sidebar's button, hidden before, now reads "Keep sidebar open" and locks it open; the rail's logo has an "Expand sidebar" tooltip. E11-01 to E11-05 (real pointer). Issue #4's "a left-click opens a menu" is waiting for the reporter's details |
| P11-T02 | Extract Here for archives (issue #5) | done (CI) | `steward_core::ops::archive` + `Request::Extract` / journal action `extract`: bsdtar (libarchive-tools: ZIP, 7z, RAR 4/5, tar.gz/bz2/xz/zst, ISO, CAB) unpacks into a hidden staging folder beside the archive, then the result moves into place under a free name; one top folder is used as is. Undo trashes the folder, Redo extracts again; Cancel kills bsdtar and removes the staging. bsdtar refuses ".." and absolute names. Right-click › Extract Here (enabled when every selected item is an archive) and double-click (not .iso, which the system mounts). Password-protected, damaged and unknown archives say so in the toast. libarchive-tools: a deb dependency, staged in the snap, in the dev image. Not yet in the Flatpak (the toast says to install it). E11-06 to E11-10 |
| P11-T03 | Colours: WCAG 2.2 AA everywhere, roles only, OKLCH (colour assessment, fixes 1 to 7) | done (CI) | Assessment 2026-11-26 found faint text at 2.8 to 3.4:1 (55 places), white on dark-mode accent fills at 2.5 to 4.2:1, the system accent used as text unchanged (Ubuntu orange 3.6:1), kind colours under 3:1 on dark cards, the danger red equal to the PDF colour, and 30 colours written outside Theme.qml. Theme.qml now does WCAG contrast and OKLCH maths: faint and muted moved in OKLCH lightness to 4.6:1 and 7:1 on the darkest surface (a new disabled role keeps the old faint for disabled items); accentFill is the accent darkened until white (onAccent) reaches 4.6:1, accentText is lifted to 4.5:1, both also for the system's colour; badge(kind) carries white text at 4.5:1; dark-mode kind colours are lifted to 3:1 on cards; light tints share one OKLCH lightness; PDFs are terracotta and danger is its own role. New roles: disabled, segment, accentFill(Hover), onAccent, danger(Hover/Text), success(Fill/Line/Text), warning, chart, scrim(), onFill(), caption, shadow, paper, device, placeholder(). Every QML colour is a Theme role (FxShadow's effect default aside). tests/theme/test_theme_contrast.py (in `make test`) repeats the maths in Python and checks every rule, Ubuntu's 11 accents included. The first build did not open: a property named onAccent (and the function onFill) reads as a signal handler in QML ("on" + capital letter), so Theme.qml failed to load; renamed accentInk and fillInk, and the theme test now rejects such names |
| P11-T06 | Report a Bug shows a dialog (issue #11) | done (CI) | The menu item opened GitHub in the browser and showed nothing in Steward, so a browser that opened behind the window, or none at all (the failure only went to the log), looked like nothing happening. It now opens a dialog: reports are written on GitHub (a free account), the details Steward fills in (version, Ubuntu release), Copy Details, Cancel and Open GitHub. If no browser starts, the link is copied and a toast says so. The P6-T13 scenario clicks Open GitHub in the dialog; the new messages are translated |
| P11-T07 | A lighter indexer | done (CI) | Measured on a real home (260,000 entries): about 50% of a core long after the start-up crawl. Causes and fixes: (1) after every folder refresh, the search for text to read scanned every file in the home, and files it cannot read (images, video, installers) were never marked, so each refresh walked them all again: they are now recorded as "skipped" (index schema 4, rebuilt once), and a refresh only looks inside its own folder; (2) every start stat-ed every file: a quick crawl now trusts folders whose time is unchanged and only walks into their subfolders, with a full crawl when the index is incomplete, a crawl was stopped, the rules changed, or the last full one is over a week old; (3) node_modules, .git, __pycache__, .venv and folders tagged with CACHEDIR.TAG are indexed but not watched, and a quick crawl every 30 minutes keeps them current; (4) a burst of changes is handled within 2 s even if it continues, and one folder is refreshed at most every 5 s. Unit tests for the quick crawl, stopped crawls and the skipped state |
| P11-T09 | Indexer CPU cap; lighter, not paused, on battery | done (CI) | The systemd unit adds `CPUWeight=idle` and `CPUQuota=25%`: at most a quarter of one core even on an idle machine. On battery the indexer no longer stops: names and folder sizes stay current and reading the text inside documents waits for the charger (a quick crawl then catches up). The setting keeps its key (`index-pause-on-battery`); Preferences calls it "Lighter on battery"; Status reports `light`. Following Power Saver (power-profiles-daemon) is left for later |
| P11-T08 | Release packages built for the wrong Ubuntu | done (CI) | The 1.1.0 release failed: "deb (Ubuntu 24.04)" built the 26.10 package. The Makefile's `-include .env` remakes .env from .env.example when it is missing (also on CI), and its plain `UBUNTU_VERSION = 26.10` overrode the matrix's environment value, so every CI and release package job built 26.10 (CI did not notice; the release's upload step did). Values from the environment now win over .env (UBUNTU_VERSION, CARGO_BUILD_JOBS, E2E_MARK, STEWARD_COMPOSITOR); `make -n` gives 24.04/26.04/26.10 as asked |
| P11-T05 | CI after the Phase 11 merges | done (CI) | The first full run (on the 1.1.0 pull request) found: 10 new messages missing from the de, es, fr, ja and zh_CN catalogs (E6-03; translated, `docker/scripts/i18n` extract/update/pseudo); and the sidebar switches at the end of Preferences › General sit below the visible part of the dialog, which accessibility still reports as showing. The sweep clicked them there, which landed on the backdrop and (correctly) closed the dialog; E11-02/03/05 scrolled a fixed amount and clicked while the list was still gliding. The sweep now only clicks controls whose centre is inside the dialog (or the window); E11 scrolls each control into view and waits until it stops moving |
| P11-T10 | Aqua Splash, a featured colour with six palettes (product owner's request, 2026-12-03) | done (local) | Preferences › Appearance gets a card of its own below Colour: Aqua Splash, the colour of the year 2027, marked "New · Free". On, it wins over the chosen colour and over Ubuntu's accent; the chosen colour is kept (separate setting `featured-colour`), and picking a colour above turns Aqua Splash off. On, the card opens the six palettes as a list (overlapping colour dots, name, a line of our own, a round selection mark): Surf & Turf (the default, setting `featured-palette`), A Place in Space, A Treasured Medley, Destinations, Birds of a Feather, Pool Party; the choice is remembered. Each palette is a whole theme in light and dark (`Theme.palettes`: 12 surface and text roles, accent marks, a preview), generated in OKLCH from each palette's own hues and checked by tests/theme/test_theme_contrast.py with the same WCAG rules as every other colour (145 checks: ink 12.9 to 15.5:1, muted about 7:1, faint 4.6:1 or more, accent text 7:1 or more, focus 3.4:1 or more, white on the fill 4.6:1). Each palette also colours the rest of the window (product owner, 2026-12-03: "each palette shows its whole range"): folders take Aqua Splash (#45b3b8 for the glass), every file type (cards, badges, chips, list dots, Peek, search) a colour from the palette's own range chosen as a mid-tone near the type's usual hue and kept apart from the others (OKLab distance at least 0.055), the chart its palette colour; red stays for danger, so Racing Red and Tibetan Red are not used for file types. The Aqua accent (#1a8d93 light, #85ced1 dark) is the same in every palette; Aqua Splash itself is decoration only on light surfaces (1.6:1). Palette contents come from Pantone's palette page (saved by the product owner; the site refuses automated readers); the preview colours are measured from Pantone's palette images, since exact Pantone values are licensed. Named "Aqua Splash", without the PANTONE mark (a registered trademark), as the product owner agreed on 2026-12-03. E11-11 to E11-13 |
| P11-T16 | Right-click menus laid out like Windows 11's (product owner, 2026-12-04) | done (local preview; CI pending) | MenuPopup (every menu) gains icons, shortcuts read from the shortcut table (the user's own keys included; an entry may give `keys`), submenus (`submenu: [...]`, real cascading Qt menus, opening on whichever side has room) and a row of large buttons on top (`quick`); entries with `visible: false` are left out with the separators they leave doubled or at the ends; the icon column appears only when an entry has an icon or a tick; the width follows the longest label and shortcut, within the window (220 to 420 px). Item menu: Cut, Copy, Rename, Share (OneDrive folders only), Move to Trash on top (menu items named for their command, so tests and screen readers see "Rename…", "Move to Trash"); then Open, Open With, Extract Here (archives only), Duplicate, Symbol and Colour, Open in Terminal/Editor and Pin to Shelf (folders only), Add to Holding, Add to Workspace › and OneDrive › (sharing, versions, keep or free space). Background menu: View › (Grid, List, sizes), Sort By ›, Reload, Undo (when there is one), Paste, New Folder, Open in Terminal/Editor, Select All, Show Hidden Files. Nine new line icons of our own (open, open-with, extract, duplicate, palette, eye, select-all, share, pin). Two new messages translated in de, es, fr, ja, zh_CN. The quick buttons are reached by pointer and screen reader; from the keyboard their commands keep their shortcuts (the arrow keys move through the list below them). Checked with an offscreen qmltestrunner preview (light, dark, with and without OneDrive, submenus); the first run caught a fractional font size that stopped the menu from loading. E11-14 to E11-16 |
| P11-T18 | Markdown preview as GitHub reads it (product owner, 2026-12-04) | done (CI pending) | Libraries instead of Qt's own Markdown (md4c, which Qt builds without footnotes, alerts or math): comrak 1.3 parses (a port of GitHub's cmark-gfm: 670/670 GFM and 652/652 CommonMark spec tests) with tables, task lists, strikethrough, autolinks, alerts, footnotes, `$math$`, front matter and emoji shortcodes; syntect 5.3 (pure-Rust regex) colours code by token role, and the window's palette gives each role its colour, so code follows light, dark and every accent; ammonia 4.2 sanitizes the whole result, the document's own HTML included (tags Qt draws, no scripts, frames or forms, links limited to http, https, mailto, file and copy, images only from the document's folder, CSS limited to properties that load nothing); imagesize keeps images within the page. Qt's rich text draws it (still no web engine): alerts and quotes as boxes with a coloured bar, code blocks with their language and a Copy link (`copy:N`, the code to the clipboard, "Copied"), tables with a header row and the columns' alignment, task boxes, footnotes with links both ways, front matter as a small table, a rule under the top headings, Mermaid and math fences labelled (drawing them waits for a native renderer: RaTeX or latex-rust, merman). The page sends its colours (`win.md-theme`); the preview is cached per text and colours. The preview is now a read-only TextEdit, so text can be selected; links to headings and footnotes (`#name`, GitHub's names) scroll there, and the outline jumps to the heading's own text instead of a share of the length. Theme roles infoText and importantText for Note and Important. Eight new messages translated. E11-17 |
| P11-T19 | Release 1.3.2: What's New covers everything since 1.3.0 (product owner, 2026-12-04) | done (CI) | The 1.3.1 notes left out the Report a Bug dialog (P11-T06, merged in the same release). 1.3.2 carries the full list, so What's New after an update from 1.3.0 shows the menus, the Report a Bug dialog and the snap's home folder. |
| P11-T20 | Steward keeps a log (product owner, 2026-12-05) | done (CI) | A 1.3.0 window froze with nothing on record: the app only printed to standard error. Each process (steward, steward-indexer, steward-cloud) now writes `~/.local/state/steward/<process>.log` (the snap: its own folder), starting afresh at 1 MiB and keeping one old file; `STEWARD_LOG=debug` gives more detail. Panics are written with a backtrace, GLib and GTK warnings and fatal errors go in too, and a watchdog thread writes down a window that has not responded for 5 s (again at 30 s, then every 2 minutes) with the command it was busy with; every command is marked, and a slow one (over 1 s) is noted when it ends. Report a Bug gains Show Log (the log's folder in Steward, steward.log selected) and lists the log in the details. Scenario E11-18; the harness counts `.local/state/steward` as the app's own. |
| P11-T21 | Folders open without the 2 s wait (product owner, 2026-12-05) | done (CI) | Measured on the owner's PC: listing a folder takes 15–20 ms, yet a folder opened from the sidebar showed after about 2 s. Each refresh built the JSON of all 18 parts of the window and dropped the unchanged ones, so the preferences were built several times per folder; they list the sidebar's favourites, and reading the sidebar asked GIO for a volume monitor, which GIO makes anew when nobody holds one: five monitor services started over D-Bus, about 0.5 s each time (30 service starts for one folder). The bridge now builds only the parts marked changed (what reaches QML is unchanged), and one volume monitor lives as long as the app; the mount-added/removed signals Steward connected at start-up were on a monitor dropped at once and never fired, and now reach the sidebar. Scenario E11-19 counts preference and sidebar builds across four folder openings. Afterwards the owner still saw folders "load first": a folder lists in about 20 ms, but the content area switched to the loading page and its spinner at once, so every folder flashed a spinner. The spinner now waits 400 ms (as GNOME Files and Finder do), so only a folder that is really slow shows one. |
| P11-T22 | As sharp as the screen: icons and thumbnails on high-DPI monitors (product owner, 2026-12-05) | done (CI) | Icons and images were rasterised at a fixed 2×, and thumbnails were always the FreeDesktop large size (256 px), which a medium card or the 320 px preview stretches on a 125 % or 200 % screen. QML now sends the window's pixel ratio (win.pixel-ratio, again when the window changes screen). On a screen above 1×, the thumbnail size covers the card or preview width times the ratio: x-large (512) or xx-large (1024), made by the same sandboxed thumbnailers into the shared cache and shown in place of the smaller one once ready; an ordinary screen keeps large, as before. Listings ask GIO for the x-large and xx-large paths (GLib 2.76+, within the 24.04 baseline) and take the biggest valid one. Icons, card and preview images, the sidebar, rail and About art are rasterised at max(2, pixel ratio), so nothing gets coarser and very high-DPI screens get sharper. Scenario E11-20. |
| P11-T23 | Release 1.4.0 (product owner, 2026-12-05) | done (CI) | Raises the version and adds the 1.4.0 notes for What's New, the metainfo and the site: faster folders (P11-T21), the GitHub-style Markdown preview (P11-T18), sharper thumbnails and icons on high-DPI screens (P11-T22), drives updating the sidebar, the lighter indexer (P11-T07), the log (P11-T20) and OneDrive in the snap (P12-T21). The snap's new D-Bus name and auto-connections (P12-T21) may hold the upload for the Snap Store's review. |
| P11-T26 | End-to-end runs log every action (2026-12-05) | in progress | E10-02 failed on main and on the 1.4.0 pull request, on different screens: after the sweep clicked Back, then the header's Maximize, the app quit cleanly (code 0), and the next click (Close) found no app. Close quits by design (the tray icon is off by default), but Maximize should not. Earlier runs' artifacts could not say which action ran, so e2e apps now run with STEWARD_LOG=debug (every action in app.log, P11-T20) and the sweep's failures name the point it clicked. The cause and fix follow from that run. |
| P11-T24 | CI reuses its images (product owner, 2026-12-05) | done (CI) | Every CI job built its image from nothing: the dev image (about 3.5 min) and, in each of the three .deb jobs, the toolchain stage. With CI_CACHE=1 (set only in the workflows) the dev image's layers come from and go to GitHub Actions' cache (compose.ci.yaml, one scope per Ubuntu release), and the .deb jobs cache the toolchain stages (`debtools`: Ubuntu packages, Rust, lintian, cargo-deb) on their own, built with buildx's builder because Docker's built-in driver cannot export to that cache (the first run failed on it), since the compiled stages change with every commit and would crowd it out of the 10 GB cache. An image is rebuilt only when what it is built from changes. Local `make` is unchanged. Caches written on main serve every pull request; a pull request's own cache serves only its later runs. |
| P11-T25 | CI keeps crates and compiled dependencies (product owner, 2026-12-05) | done (CI) | Every run downloaded about 300 crates and compiled every dependency again, in lint, tests, the end-to-end build and each .deb build, because the cargo folders were fresh volumes on each runner. Following current practice (Swatinem/rust-cache, Docker's GitHub Actions cache guide), the check job mounts host folders for the registry and build folder (compose.ci.yaml, CARGO_CI_CACHE) and restores and saves them with actions/cache, keyed on Cargo.lock, the toolchain, the Dockerfile and docker/versions.env; before saving it drops the unpacked sources, Steward's own crates and incremental files, and CARGO_INCREMENTAL=0 in CI. The .deb jobs (ci.yml and release.yml) keep the release build's cache mounts the same way through reproducible-containers/buildkit-cache-dance. A new cache is written only when the key changes, so the 10 GB limit holds. Local `make` is unchanged. |
| P11-T27 | CI runs its parts at the same time (product owner, 2026-12-05) | done (CI) | One job ran lint, the tests and all 197 end-to-end scenarios one after another: about 70 minutes, 39 of them end-to-end tests that each start their own compositor, D-Bus, accessibility bus and app (that isolation stays). Lint, test and end-to-end are now separate jobs that run at once, and the end-to-end suite is split over four machines (`make e2e shard=N/4`, E2E_SHARD): tests are dealt out by their measured times (tests/e2e/durations.json, longest first to the least loaded part, as pytest-split's least_duration does), about 10 minutes each; tests/tools/e2e_durations.py refreshes the times from the parts' junit.xml. Each kind of job keeps its own cargo cache (.github/actions/dev-env, cargo-save). `gate` needs every part. Local `make e2e` still runs everything. |
| P11-T28 | Caches written only by main (product owner, 2026-12-05) | done (CI) | The caches reached 11 GB of GitHub's 10 GB and GitHub evicted the crate caches, so jobs downloaded every crate again. Every pull request wrote its own copies (a pull request's cache serves only that pull request) and every job of a run exported the dev image again. Now, as GitHub's and Docker's cache guides advise, only main writes: one job per image (CI_CACHE_WRITE: lint for the dev image, compose.ci-write.yaml; each .deb job for its release's `debtools` and the new `install-base` stage), the cargo caches only from main (one per kind of job), and release.yml only reads. Pull requests read main's caches. |
| P11-T29 | Dragging cards works on the desktop (product owner, 2026-12-07) | done (CI) | The owner found no drag on folders. Drag and drop (P2-T05) was only tested through the drop handler, never with a pointer. Two causes: the drag is the compositor's (Drag.Automatic) and had no image, so nothing followed the pointer on Wayland; and the cards sit in a scrolling ListView, which takes a vertical mouse drag (to scroll) from a MouseArea unless it sets preventStealing (Qt's advice for a draggable MouseArea in a Flickable). DragSource now keeps the drag and shows a picture of the card (grabToImage when the button goes down, hot spot where it was pressed). The harness gained real-pointer drags (keys.move_by, App.drag_at, App.mouse_drag). Scenario E11-21: a file card and a folder card dragged onto a folder card in a scrolling folder move on disk. |
| P11-T30 | Folder counts readable on the glass (product owner, 2026-12-07) | done (CI) | The owner found the white count on folders ("13 items") hard to read. Measured on a screenshot it was about 2:1 (1.1:1 over the lightest spots); WCAG 1.4.3 asks 4.5:1 for 11 px text, and guides on frosted glass (NN/Group, W3C F83) say to test the lightest spot behind light text and prefer dark text on light glass. The owner chose dark ink: the count and the "i" take Theme.glass(kind), the folder's colour darkened only as far as 4.5:1 against the lightest spot (the light tint at 70% over a white sheet; the light tint has one lightness in both modes). Steward's aubergine needs no change (5.7:1). The folder symbol is decorative (the name is the label) and the size line sits on the darker bottom; both stay white. tests/theme checks all 54 folder colours (kinds, accents, Ubuntu's accents, Aqua Splash). |
| P11-T32 | Folder counts measured against the darkest glass (product owner, 2026-12-07) | done (CI) | P11-T30 measured the ink against the lightest spot behind the count (the glass over a white sheet), but dark text is measured against the darkest spot (W3C F83). The owner's screenshot of P11-T30 gave about 4.6:1 on most of the glass and 2.7 to 3.2:1 where the glass covers the folder's deep back. Theme.glass() now aims for 4.8:1 against that darkest spot (the light tint at 70% over the folder's back, lifted in dark mode; the margin covers blur and antialiasing), which turns Steward's aubergine count into a deeper plum (#490043: 4.9:1 darkest, 9.3:1 lightest). tests/theme checks both spots for all 54 folder colours, in light and dark mode. |
| P11-T31 | Release 1.4.1 (product owner, 2026-12-07) | done (CI) | Raises the version to 1.4.1 for drag and drop on the desktop (P11-T29) and readable folder counts (P11-T30); metainfo and site changelog entries. 1.4.0 (revision 5) never reached the Snap Store's channels: the store holds it for manual review because 1.4.0 added a third D-Bus slot (io.github.m_umair_khan_dev.steward.Cloud, the OneDrive client) and every D-Bus name a snap claims needs the store's approval. HUMAN: the owner asks for that name on forum.snapcraft.io (store-requests); until then 1.4.1 is held the same way. |
| P11-T33 | Every version's changes in Preferences (product owner, 2026-12-08) | done (CI) | What's New showed once after an update, with that version's notes only. Preferences has a seventh page, What's New, listing every version newest first (version, date in the locale's words, summary, items) from the same release-notes files as the dialog and the website: build.rs gathers site/src/content/changelog/*.md into RELEASES, read through Presenter.releases() when the page is first shown. win.whats-new opens Preferences on that page; the What's New dialog's All Versions button uses it. The dialog is 720 px wide so all seven page names fit in one row. New strings translated (de, es, fr, ja, zh_CN, pseudo). Scenario E11-22; the sweep (E10-02) covers the page. The .deb for 26.04 (Qt 6.10) first crashed at start-up: the new `releases` invokable sat in the middle of the Presenter's, moving `t` and the rest one place, and QML compiled ahead of time called the old place (seen with gdb on the CI .deb). New invokables now go last, which bridge.rs says. |
| P11-T34 | The window's state through every move (product owner, 2026-12-09) | done (CI) | Asked whether state is handled right after the By kind animation replayed on opening Downloads. E11-23..27 check what belongs to a folder (view, sort, grouping: goes with it), to a visit (filters, a queued select or rename: ends with it) and to the window (preview pane, hidden files: stays); that every way of moving updates path bar, title, sidebar and Back/Forward; and that tool pages and dialogs leave the folder as it was. The first CI run, with the scenarios alone, failed four of five. E11-25 passed. E11-23: opening a folder grouped by kind animated it (3 flights where 1 was right): FolderGrid compared only the grouping, not the folder. E11-24: Back, Forward and Up cleared the selection and scrolled to the top. E11-27: a click on Preferences' Close also ran `filter-kind archives`, the chip behind it: the dialog's scrim used a TapHandler, which never stops a tap, so a click in any of the 24 dialogs also reached what was under it. E11-26 failed on the scenario: it expected the path bar to call the home folder "Home"; the bar shows the folder's name and the title says Home; fixed in the scenario. Fixed: the animation needs the same folder and its rows; history remembers each folder's selection and restores it once listed (skipping items that are gone; Up selects the folder it came from), which also scrolls it into view; navigating drops queued selects and renames; while a dialog is open the window under it is disabled (a MouseArea scrim was tried first and did not help: Qt 6 still gives the press to every pointer handler under it after an item accepted it), buttons fade only when they themselves are off, and a closed dialog gives the keyboard back to the folder (unconditionally: reading `win.activeFocusItem` in that handler crashed Qt 6.4 on 24.04, seen with gdb on the CI .deb). The state reports `flights` (times the grid started moving), outside the big json! block, which one more key took past the macro recursion limit. |
| P11-T35 | Tabs (product owner, 2026-12-12) | in CI | Asked for after a comparison with Files, Dolphin, Finder and File Explorer. Ctrl+T opens a tab on this folder, "Open in New Tab" on a selected folder, Ctrl+W closes one (the last stays), Ctrl+Tab / Ctrl+Shift+Tab and Ctrl+Page Down / Up cycle, a middle click closes. Only the tab on screen has a live folder; the others keep their folder, Back/Forward history, remembered selections and selection, and come back as they were. The bar shows from two tabs on. Scenarios E11-28, E11-28b. |
| P11-T36 | Compress (product owner, 2026-12-12) | in CI | "Compress…" on the selection asks for a name and a format (.zip, .tar.xz, .7z) and packs with bsdtar (libarchive-tools, already used by Extract Here) into a staging file beside the selection, renamed to a free name when done. An operation: Undo trashes the archive, Redo brings it back from the Trash. Core tests; scenario E11-29. |
| P11-T37 | Properties (product owner, 2026-12-12) | in CI | Ctrl+I / Alt+Return or the menus: kind, size, where, link target, dates, owner and group; access for owner, group and others (None, Read, Read and Write; folders get the search bit with read); "Allow running as a program"; and the app that opens every file of this kind (the desktop's default, via GIO). Only the owner may change permissions. Changes are an operation (SetMode, journalled with the mode before and after; migration 7), so Undo and Redo work. Core tests; scenario E11-30. The first full CI run caught a crash on opening Properties (E11-30 and the sweep of the item menu): the link target was read from every file, and GIO only sets it on links, which is a fatal critical in the scenarios; it is now read from links only. |
| P11-T38 | New Document and templates (product owner, 2026-12-12) | in CI | The background menu's New Document makes an empty "untitled document", or a copy of a file from the Templates folder (XDG; only files from that folder are accepted), and starts renaming it, as New Folder does. Undo trashes it. Core tests; scenario E11-31. |
| P11-T39 | Delete Permanently (product owner, 2026-12-12) | in CI | Shift+Delete and the menus (also in the Trash) always ask first; Delete removes the items without the Trash (in the Trash, their info files go too). Not undoable, said in the dialog; the confirm action does nothing unless the dialog is open. Core tests; scenario E11-32. |
| P11-T40 | Recent and Starred (product owner, 2026-12-12) | in CI | Two buttons on the Favourites heading (as rows they pushed the tools out of view at start-up; the smoke test caught it on every .deb). Recent lists the desktop's recently used files (recently-used.xbel, so files opened in any app; gone and non-local ones left out); Starred lists items starred with Ctrl+D or the item menu (app.db, migration 7). Rows open on double-click, show their folder, and unstar. Scenario E11-33. The translation extractor now also finds shortcut descriptions rustfmt splits over lines (four older ones were untranslated). The first CI run of E11-28b, E11-31 and E11-33 failed on the scenarios, not the app: E11-28b passed the fixture object where a path was wanted; E11-31 read the template copy before it was filled (copies are made, then written); E11-33 looked for the row by name in the whole window, where the folder under the page has the same name. Fixed in the scenarios; the state now lists the page's rows (tools.files). |
| P11-T41 | Tips (product owner, 2026-12-13) | in CI | Asked for a Tips item in the main menu, in the manner of Apple's Tips app: the advanced and popular features, each with a short looping picture ("kind of a GIF"), how to use it, and a way to try it. Main menu › Tips (win.tips, with a tip's id) opens a dialog: the eight tips on the left (Tabs, Dual Pane, Find Anything, Tidy, Peek, Undo, Starred and Recent, Free Up Space), and for the one chosen a scene, its name, a title, a line or two, three steps, its keys, and Try It, which closes Tips and runs the feature (Peek and Undo have none: they need a file or a change first). Left/Right and Previous/Next move along. The scenes are drawn in QML (TipScene: a small Steward window acting the feature out on one clock), not recorded GIFs or videos, so they stay sharp at any scale, take the app's colours in light and dark, and need no media files or codecs. With the desktop's reduced motion they stop on the frame that shows the result; while moving they can be paused (WCAG 2.2.2). Lightbulb and play icons are our own. The state says which tip is on screen (dialog_data.current). New strings translated (de, es, fr, ja, zh_CN, pseudo). Scenarios E11-34 (menu, moving, words on screen, Try It, unknown id, Escape), E11-34b (pause, with motion on); the sweep (E10-02) and the main-menu test (E10-03) cover the dialog. |
| P11-T42 | Tips at start-up and in the welcome (product owner, 2026-12-13) | in CI | The welcome's "Four keys worth knowing" step ends with "More tips any time: Main menu › Tips." and Show Tips, which finishes the welcome and opens Tips. From the third time the window is opened (window-opens; the hidden start at login does not count) Tips opens by itself at start-up, a different tip each time, unless the welcome or What's New shows instead, until "Don't show Tips at start-up" is ticked (tips-at-start). That box shows only when Tips opened by itself, not from the menu. Test builds skip it unless a test asks (STEWARD_NO_WELCOME empty, as for the welcome). Scenarios E11-35 (no Tips on the first two opens, Tips on the third, the box, not again once ticked, the menu still opens it without the box), E11-35b (the welcome's link). |
| P11-T43 | Tabs that move (product owner, 2026-12-13) | in CI | Ctrl+T felt like a rebuild: the bar popped in and every tab was drawn again on each change (the JSON array is a new model each time). Each tab now has an id for its life (the controller's Tab.id; tabs_json gives it), and the bar keeps a ListModel in step by id: the bar slides open and shut, a new tab grows into its place, a closed one shrinks and fades while the others close the gap, the + follows the last tab, and the highlight glides to the chosen tab. The folder slides in from the side of the tab chosen (a new tab: from the right) and fades up. With reduced motion all of it is instant. Scenario E11-28c (motion on: ids stay with their tabs through new, switch and close; the bar opens and shuts). |
| P11-T44 | Select Matching and Invert Selection (product owner, 2026-12-13) | in CI | From a comparison with the leading file managers (Files, Finder, Dolphin, Directory Opus): Select Matching… (Ctrl+Shift+S; Files uses Ctrl+S, which Steward gives to saving Markdown) takes a name pattern, `*` and `?`, several separated by commas, case ignored; a word alone matches names containing it (steward-core::pattern, unit tests). The last pattern is offered again; when nothing matches the dialog stays and says so. Invert Selection (Ctrl+Shift+I). Both in the main menu; Select Matching also in the background menu. Scenario E11-36; the sweep covers the dialog. |
| P11-T45 | List columns that fit and resize (product owner, 2026-12-13) | in CI | As Finder added in macOS 26: View › Size Columns to Fit (list-fit) gives Name the width of the longest name shown, Kind and Size the width of theirs and Modified the rest (the first 3000 rows are measured). The heading's dividers can be dragged; the starts are kept as fractions (list-columns) and dragging turns fitting off; a double click on a divider turns it on. Column headings and dividers have accessible names. Scenario E11-37 (fit moves Kind past a long name and back; a drag moves it and is kept). |
| P11-T46 | Command palette (product owner, 2026-12-13) | in CI | Ctrl+P (Ctrl+Shift+P is the preview pane) or main menu › Find a Command…: every shortcut entry with its keys in effect (custom ones too), then the commands without a shortcut (COMMANDS in actions.rs, the same shape as ACCELS so the extractor finds them), each once, with whether it can run now. Typing narrows the list (every word must appear; titles starting with the first word come first); Up/Down move, Enter or a click runs it; commands that cannot run are faded and do nothing. Scenario E11-38; the sweep covers it. Fix after CI: E11-38 was wrong: it expected Paste to be greyed out with nothing copied, but Paste is never disabled (it says so in a toast). It now checks Forward, which cannot run in a fresh window. The key table gains `*` (Shift+8) for E11-36. Second fix: closing the palette queued a step that gave the keyboard back to the folder; with Ctrl+P straight after, that step could run after the palette opened and take its search field’s focus, so typed text was lost. The step now does nothing while a dialog is open. |
| P11-T47 | Pinned tabs and Move Tab to New Window (product owner, 2026-12-13) | in CI | As Dolphin 26.12 has them. A right click on a tab: Pin/Unpin Tab, Move Tab to New Window, Close Tab. Pinned tabs go first as folder chips (name on hover), have no close button, and Ctrl+W, a middle click or Close Tab leave them, with a toast saying why; their folders are kept (pinned-tabs) and come back at start-up before the folder Steward opens on. A lone pinned tab stays pinned. A second window is a second Steward (launch::secondary, `--separate-window URI`): Steward is one process per window by design (one controller), so the second leaves the bus name, OneDrive sync, the tray, the Shelf's key, the login entry, answering other apps, pinned tabs and the welcome to the first, and quits when closed. The desktop file's New Window action, which only sent the window home, now opens a real second window when Steward runs. Undo in either window undoes the last change made in either (one journal). Scenarios E11-39 (pin, cannot close, back after a restart, unpin) and E11-39b (the tab leaves, a second Steward opens on its folder). |
| P11-T48 | Look Inside: browse an archive like a folder (product owner, 2026-12-13) | in CI | This machine has no GVFS archive backend (gvfsd-archive), so archives are listed with bsdtar (`ops::archive::list`, `children`): one listing, then folders are walked from it, with folders that ZIPs only imply. Right-click an archive › Look Inside opens a page with the archive's name, a path inside it, and its folders and files (size, date). Double-click or Return goes into a folder (Backspace goes up); a file is unpacked alone into Steward's cache (~/.cache/steward/archives/<hash>/, `ops::archive::unpack_entries`) and opened with its usual app, so the person's folder is never touched. Extract All is Extract Here for the whole archive. Back returns to the folder. Scenario E11-40 (real right-click menu, an implied folder, a file opened from the cache, Extract All). |
| P11-T49 | Colour tags (product owner, 2026-12-13) | in CI | As in Finder: seven colours (red, orange, yellow, green, blue, purple, grey), any number on an item, kept in app.db (migration 8, table `tag`, with the parent folder so a folder's tags are one query); nothing is written to the files, so they are not file operations. The item menu has a row of colour dots (a tick on a colour every selected item has; clicking it takes it off) and Remove Tags. Tagged items show overlapping dots after the name in the list and at the top left of cards. The sidebar has a Tags row with a dot per colour (filled when in use, with the count on hover) that opens a page of everything tagged with it. A rename keeps the tags (and those of everything in a renamed folder): the controller remembers each rename job's old path and moves the tags when it finishes. Moves to another folder do not carry tags yet. Scenario E11-41 (real menu, colour order, untag, sidebar page, rename keeps the tag, the file untouched, Remove Tags). Fix after CI: the Tags row pushed Cloud and Tools under the Computer row at the foot of the sidebar, so E12-05 and E10-03 clicked Computer. The scenarios now scroll the row clear first with the harness helper `reveal_in_sidebar`, as a person would (E10-03 used a fixed ten wheel steps). |
| P11-T50 | Column view (product owner, 2026-12-13) | in CI | As in Finder: a third view (View › Columns, Ctrl+3, the header's middle button, a default-view choice). The folders above this one are columns on the left (from Home when inside it, else from /, at most six), each listed read-only with the way down marked; this folder is the working column (the real model: selection, item menu, renaming, tags, keys); when one folder is selected its contents follow as a last column. A click in another column selects that item in its folder (win.column-pick), a double click opens it (win.column-open). Left goes up a column with the folder selected, Right goes into the selected folder; Up and Down move in the column. The view stays on while moving through folders, whatever view a folder had on its own. Side columns read at most 2000 items, folders first. Scenario E11-42 (columns above, the way down, the peek, Right and Left, a pick to the left, the real pointer, the view kept) and the sweep's new "column view" screen. |
| P11-T51 | Open as Administrator (product owner, 2026-12-13) | in CI | As Nautilus does it, through GVFS's admin backend (gvfsd-admin, polkit). Item menu (one item), background menu (this folder) and the command palette: a folder is mounted at admin:// (polkit asks for the password; a cancelled prompt says nothing) and browsed there under an amber Administrator mode bar with Leave (the same folder as yourself); a file goes to the default app for its type that takes addresses, as admin:///path, so it reads and saves with administrator rights. Not offered in a Snap or Flatpak (their sandbox cannot reach the backend; a toast says why). Steward's own file operations stay on local paths, so they do nothing at admin://. Scenario E11-43 (real menu: the app gets the admin:// file; the folder at admin:// with the bar; Leave). HUMAN: on a real desktop, check the polkit prompt and that a system folder lists after it (the test image has no gvfsd-admin, so the scenario opens the address without mounting, STEWARD_ADMIN_NO_MOUNT in test builds only). |
| P11-T52 | Tips for the power features and the Shelf (product owner, 2026-12-13) | in CI | A Shelf tip, fourth (after Find Anything): drop on a pinned folder, Holding, 1 to 9, Try It opens the Shelf. Five more tips after Free Up Space, each with its own looping scene: Command Palette (Try It: Ctrl+P), Column View (Try It: the column view), Select Matching (Try It: the dialog), Look Inside and Colour Tags (no Try It: they need an item chosen first). The Tabs tip gains a step for pinning a tab and moving it to its own window. List rows are 34 px so fourteen tips and the start-up box fit. E11-34 now expects the fourteen ids (the list changed, not the check) and also opens the last tip and runs Try It on Column View. Fix after CI: every scene was built up front and only hidden, so with motion on all fourteen re-ran their bindings each frame and the accessibility dump timed out (E11-34b); each scene is now a Loader, active only for the tip on screen. E11-34 was wrong: it clicked the tip list after Try It had closed Tips; it now opens Tips again first. |
| P11-T53 | Turn off features you don’t use (product owner, 2026-12-13) | in CI | Preferences › General › Features: a switch each for Workspaces, Bookmarks, Recent, Starred, Colour tags, Cloud, Free Up Space, Installed and AI Agents. Off, a feature leaves the sidebar; colour tags also leave the files and the item menu. Nothing is deleted: tags, bookmarks and the rest are kept for when it comes back on. The choice is kept with the sidebar’s hidden entries as `feature:<id>`, so Restore Sidebar turns everything back on. Scenario E11-44. E11-44 scrolls the General page down to the switches, as a person would. A switch flipped rebuilds the rows and took the keyboard with it, so Escape no longer closed Preferences (caught by E11-44); the card takes the keyboard back. |
| P11-T54 | Release 1.5.0 (product owner, 2026-12-13) | in CI | Raises the version to 1.5.0 for tabs (P11-T35, T43, T47), Compress, Properties, New Document, Delete Permanently, Recent and Starred (P11-T36 to T40), Tips (P11-T41, T42, T52), and the power features (P11-T44 to T51, T53); metainfo and site changelog entries. Released when #41 and #42 merge into main. |
| P11-T55 | Ubuntu 24.04 fixes (product owner, 2026-12-14) | in progress | A local run of every scenario on 24.04 (Qt 6.4.2, GNOME 46) gave 226 passed, 6 failed, and a tester's 24.04 laptop opened the Favorites menu on a left click. Nothing is taken away on 24.04; each fix works on every release. (1) Menu rows: Qt 6.4 runs a removed row's bindings with `item` null; the row reads the entry through a null-safe `row`, and the tick beside a row's own icon sits beside the key row, not in it (Qt 6.4 could not make it there). (2) Shortcuts: Qt 6.4 does not delete an Instantiator's old objects (6.8 does), so after a rebind the old Ctrl+L kept its key and swallowed it (E7-11); each shortcut is turned off as it is removed. (3) Sidebar places and cloud rows: one MouseArea tells left from right, as the workspace rows do; two TapHandlers let a tap open the menu on Qt 6.4. New scenario E11-03b. (4) Icons on Qt 6.4: a colour change (theme, Aqua Splash) recoloured every SVG on the main thread at once and the app stopped answering (E11-13); the new picture is now drawn off the main thread and shown when ready; the first is still drawn at once. Qt 6.5+ is unchanged. (5) The Aqua Splash card had a property named `palette`, every Item's own (Qt 6.4 warned); renamed `paletteId`. (6) A turned-off IconButton, PillButton or TickBox ignored the pointer but still ran for a screen reader's press; now it does nothing (every release). Scenarios fixed, not weakened: Qt 6.4 cannot tell AT-SPI a control is off (QAccessibleQuickItem::state reports `disabled` only from 6.5), so E11-34 checks Previous and Next on the first and last tip by pressing them, with the pointer and as a screen reader, and seeing nothing move; it still checks the state where Qt reports it (harness/qt.py). The accent scenario set `accent-color`, which GNOME 46 lacks; on 24.04 it sets the Yaru theme the app reads there. Second pass, after a 24.04 rerun (45 passed, 3 failed): (7) the first pass's icon swap changed an image's source inside the other image's status signal, which crashes Qt 6.4 (gdb: QQmlBinding::slowWrite under QQuickImageBase::statusChanged); it found the accent scenario's Orange click. The swap now runs after the signal, with no binding between the two images. (8) Menu rows are taken out and destroyed from QML, which marks them and their icons gone at once; removeItem destroyed them later, and until then Qt 6.4 ran their icons' bindings on every theme change ("Cannot find member data", E10-02). The quick-button bar goes the same way. (9) Harness: the accessibility dump is shared out among eight helper processes, since a busy app (E11-34b, Tips with motion: 65 s for one dump on 24.04, 39 s on 26.10) answers every waiting call between two frames; the tree and the checks are the same. The first pass's subtree-only lookup is gone. Third pass (44 passed, 2 failed on the second rerun, plus CI run 49272738498): (10) menu rows, the quick bar, submenus and tag rows are created with a parent, not null (rows inside the menu's own list, which is an Item, so Qt 6.8 has a scene for them; submenus under the menu); Qt 6.4 could collect a parentless object's member data while it was still shown ("Cannot find member data", E10-02). (11) A sheet focuses its field as it opens (`initialFocus`: the command palette, Select Matching, Tips), not a frame later; CI typed "ti" into the palette before the field had the keys (test_shots[dark]). test_shots now also waits for the field to report focus before typing, which the harness reads from AT-SPI. (12) The parallel dump (9) is no longer the default: every helper is a new Python process, and on the CI runner the full suite with eight a dump slowed the tests around it (E2-08 timed out waiting for the clipboard, test_shots for the window at rest, both first times); one walk is the default again and ATSPI_WORKERS turns helpers on. test_shots reads the tab bar with one dump a look, not two. E11-34b (the Tips dump timeout on 24.04) is still open. 22.04 is not a target (Qt 6.2 there); 22.04 users take the snap (core24, its own Qt). |
| P11-T56 | A shorter main menu that shows where it came from (product owner, 2026-12-14) | in progress | The main menu had grown to 21 rows. Undo, Redo, New Folder, Paste and Select All are now a row of icons on top (each still a menu item, named as before; Undo and Redo keep the full "Undo …" name and tooltip). Follow System Style, Light and Dark are one Style row: three icons in a pill, the chosen one raised (each still a menu item with its full name, checkable). The menu opens below the ⋯ button, right edges lined up, with a small point aimed at the button, and grows out of it (scale and fade, 200 ms; it closes at once: a closing animation let the menu finish after the Tips dialog it opened had taken the keys, and Qt gave them back to the window, E11-34); the button stays filled while the menu is open, and a second click on it closes the menu. New icons: sun, moon, auto-style. MenuPopup gains `choices` entries and `pointAt`; other menus are unchanged. Scenarios: the existing main-menu ones (E10-02 sweep, E10-03 style and dialogs, E10-03 Undo) cover the moved entries. |

## Phase 12: OneDrive (product owner's request, 2026-12-02)

A native OneDrive client: the `steward-cloud` crate and daemon, Microsoft
Graph, and Windows-style integration in Steward's window (ADR 0017).
Sub-phases: 12.1 foundations, 12.2 full sync, 12.3 Steward integration,
12.4 selective sync and folder backup, 12.5 sharing and versions,
12.6 on demand (FUSE), 12.7 SharePoint and several accounts, 12.8 hardening.

| ID | Task | Status | Notes |
|---|---|---|---|
| P12-T01 | The pure core of `steward-cloud` | done (CI) | `crates/cloud`, no network yet: OneDrive's name and path rules with suggestions and case clashes (`names`); the sync decision table (`reconcile`, every combination of cloud and disk change; conflict copies named like Windows); OAuth 2.0 with PKCE (`auth`: the RFC 7636 example as a test, the sign-in address, redirect checks, token requests and responses); Graph item and change-list types and upload pieces in 320 KiB multiples (`graph`); retry timing honouring `Retry-After` (`backoff`); quickXorHash (`quickxor`). Unit tests for each. Uses only libraries already in the build (ring, base64, percent-encoding, serde) |
| P12-T02 | Sign-in end to end and the keyring | waiting (HUMAN) | Registered in xFlow Research's directory (single tenant) on 2026-12-03; ids in the local `.env`. Needs a real sign-in by the product owner on the desktop |
| P12-T03 | `ops::sync` | done (local build) | The engine's only way to change files: whole downloads, no replace unless as last seen, Trash for deletions, paths kept inside the folder; also folder backup moves and the on-demand view's operations |
| P12-T04 | Accounts, settings, state database | done (local build) | `cloud.json` (0600), one SQLite file per account, ISO 8601 times |
| P12-T05 | Keyring, Graph client, loopback sign-in | done (local build) | Security rules in ADR 0017 "Implementation notes" |
| P12-T06 | The sync engine | done (local build) | Planning (pure, unit-tested), transfers with hash checks, conflicts (keep both / newer / OneDrive's), large-deletion guard with restore, name and case checks, selective sync, exclusions, size limit |
| P12-T07 | The `steward-cloud` daemon | done (local build) | Cloud1 on D-Bus, a worker per account, file monitors, pause (timed, metered, battery), bandwidth limits, notifications, SharePoint libraries, Shared with me, browse, sharing, versions, previews, search |
| P12-T08 | Files on demand (FUSE) | done (local build) | `fuser` without libfuse; pin, free, free after N days |
| P12-T09 | Packaging | done (local build) | systemd user unit (hardened), D-Bus activation, .deb (recommends gnome-keyring, fuse3), Flatpak; the Entra id comes from the repository variable STEWARD_ONEDRIVE_CLIENT_ID |
| P12-T10 | The window's side | done (local build) | `controller/cloud.rs`, actions `win.cloud-*`; no Tidy in OneDrive folders (Kind instead); thumbnails, Peek and content search leave online-only files alone |
| P12-T11 | The OneDrive UI | done (local build) | Sidebar Cloud section, state badges, context menu, header flyout, account / folders / share / access / versions / deletions / sign-out / libraries dialogs, Preferences › Cloud, OneDrive pages, Free Up Space card, "In OneDrive" search |
| P12-T12 | First compile, clippy, lockfile | done (local Docker) | The compile found that a saved upload-session address skipped the HTTPS check; fixed. `fuser` 0.15.1 added to Cargo.lock |
| P12-T13 | Sign-in to one organisation | done (local Docker) | Built with `STEWARD_ONEDRIVE_TENANT` (a tenant id) sign-in uses that directory, otherwise `common`; client and tenant ids come from `.env` locally and repository variables in CI, never from the code. Sign-in also asks for `Sites.Read.All` (SharePoint libraries) |
| P12-T14 | Fake Graph server and scenarios E12-01…E12-10 | done (local Docker, 10/10) | `tests/e2e/harness/fake_graph.py`. E12-10 found that the window sent sign-in before a client it started itself owned its bus name; calls now wait (up to 10 s). Two scenario mistakes fixed (E12-01 read a file before it arrived; E12-04 read an empty Tidy state wrongly). Unit tests: cloud 46/46, core 77/77; `paths::completes_only_when_it_adds_something`, the packages golden file and a `cli` doc-test fail under plain `cargo test` in the shell container, untouched by this phase: to be checked under `make test` on GitHub |
| P12-T15 | Translations | done | 163 new messages in de, es, fr, ja, zh_CN |
| P12-T19 | Your own app registration; privacy statement (product owner, 2026-12-04) | done (local) | Each account remembers which Microsoft Entra registration it signed in with (`clientId`, `tenant` in cloud.json; not secrets). The build's registration stays the default whenever the build has one; a build without one (nothing in `.env` or the repository variables) asks for the user's own in Add Account, and Preferences › Cloud offers "Use My Own App Registration…" in any build. The client id must be a GUID and the directory a GUID, a domain or common/organizations/consumers, checked in the window and again in the daemon (`signin::Registration::own`); sign-in and every refresh use that registration's directory (`client::login_base_for`); libraries inherit their account's. PRIVACY.md (also the registration's privacy URL) and docs/onedrive-app-registration.md (how to register your own; the maintainers' registration, build settings and publisher-verification checklist). E12-11 |

## Phase 13: Opt-in assistants, search and versions (product owner, 2026-12-14)

Three features for the years ahead, each **off by default and turned on in
Preferences › Optional Features** (ADR 0019): previous versions from the
system's snapshots, plain-language search on the computer, and a safe gate
for AI assistants. Built in that order.

| ID | Task | Status | Notes |
|---|---|---|---|
| P13-T01 | Settings `versions-enabled`, `smart-search`, `agents-enabled` (all false); Preferences › Optional Features with the three switches; a switch shows only once its feature is built | in review (CI) | E13-01. The tab is labelled "Optional" (accessible name "Optional Features") so eight tabs fit one row at 720 px; tab padding 18 → 14. Only the Previous versions switch exists so far; E13-01 checks the other two settings are off and gains the model and `steward mcp` checks with T05 and T06 |
| P13-T02 | `core::versions`: find snapshots (ZFS, Snapper, Timeshift) from the mount table; list a path's versions, newest first, only where the content differs | in review (CI) | `crates/core/src/versions.rs`, 9 unit tests. Distinct copies by (modified time, size); the current item's own copy left out. `STEWARD_SNAPSHOTS=zfs:<mount>;snapper:<mount>;timeshift:<root>` replaces the system's list for tests. [verify] checked on a real btrfs disk with Snapper 0.10.6 and Timeshift 25.12.4 (ADR 0021): Snapper's stock config is root-only, so the Versions tab now shows the one command that allows the user (`Found::locked`) instead of "no snapshots"; Timeshift is looked for on every mounted local disk, not two fixed paths. 3 more unit tests |
| P13-T03 | Properties › Versions: list, open read-only, Restore as an `ops` batch (current to Trash, version copied back), Undo; "no snapshots here" explains how to get them | in review (CI) | `Request::RestoreVersion` (kind `restore-version`): a Trash step then a Copy step in one batch, so Undo and Redo use the existing steps. Snapshots are read on a thread (ZFS mounts each on first access). Actions `win.version-open`, `win.version-restore`. 22 new messages. Two integration tests in `crates/core/tests/ops.rs`; E13-01 to E13-05 in `tests/e2e/test_p13_versions.py`. First CI run: every scenario failed at its first `gsettings` call ("No such schema"), because test builds compile Steward's schema into the build folder, where the system's `gsettings` does not look. That was a scenario mistake, not an app bug: `tests/e2e/harness/settings.py` now compiles data/'s schema into a temporary folder for the tests' `gsettings` processes only. Second run, three scenario mistakes: E13-03 expected the Trash to be as before after Undo, but undoing a copy moves the copy to the Trash (Undo never deletes), so the restored copy is there now and the expectation says so; E13-01 waited for a plain text line that is not in the accessibility tree, and now waits for the switch; E13-06 took the earlier "off" result for the same words as the new one, and now also waits for the reading |
| P13-S1 | **Spike:** a small embedding model on the CPU: licence, size, speed on a 2020 laptop, runtime crate | done | ADR 0020: multilingual-e5-small (MIT, six languages). Measured on a 4-core Intel N150 (ADR 0022): candle f32 took 182 s for 10,000 names (fails the 2-minute line); ort with the upstream int8 export took 70 s (4 threads) / 77 s (2 threads), 6.5 ms a query. P13-T05 uses ort and the upstream int8 file |
| P13-T04 | Query reader: kinds, dates ("last week", "in March"), sizes, places, in every language Steward ships | in review (CI) | `crates/core/src/plain.rs`: one phrase table for all six languages, read together (no locale guess); a query with nothing understood is searched as typed; a year or month is a date only after "in/since/im/seit/en/desde/depuis…" or with 年/月, so "report 2024" stays a name; "last week" is the last seven days, "last month" the calendar month before. `Index::search_plain` (SQL filters, newest first, or name hits filtered). The search overlay shows "Understood as: …". Preferences › Optional gains its switch. 7 unit tests, 1 index test, E13-06 |
| P13-T05 | Optional model: download after consent (size, source, checksum), vectors in the index, ranked results mixing words and meaning; removed when turned off | to do | E13-07, E13-08 |
| P13-T06 | `steward mcp`: stdio server; the gate's folder list (read-only or may change); read tools over the index | in review (CI) | `crates/core/src/gate.rs`: JSON-RPC over stdio (protocol 2024-11-05 to 2025-06-18), tools `list_folders`, `list`, `info`, `read_text` (256 KB, text only), `search` (the index, read with the plain-language reader, limited to the shared folders). A path is checked as written (no `..` out) and after links are followed (no link out); secret names and folders are never listed or read. Every call goes to `~/.local/share/steward/assistant-activity.jsonl`. `steward mcp` runs before Qt starts and exits 3 while the gate is off. Setting `agent-folders` ("ro:PATH"/"rw:PATH"), edited in Preferences › Optional with actions `win.agent-folder-add/-remove/-access`; the honest-limit text is there too. 4 unit tests, E13-09, E13-10 |
| P13-T07 | Changes from an assistant as plans in the window; approve or refuse; each session one Undo; secrets and outside paths refused | in review (CI) | Tool `propose_changes` (move, rename, trash, new_folder; "delete" is refused outright). The gate checks every path, then calls the window over D-Bus (`Assistants1.Propose`, always exported) and waits; the window checks the plan again against the current settings, shows it (AssistantPlanDialog) and answers after Approve and the operation, or at once on Decline, Escape or closing. One plan at a time. `Request::Assist` with kind `assistant:<session>`: a plan joins the newest batch if that batch is the same session's, so one Undo reverses the session; if the user did anything else in between, the next plan starts a new batch (that action's Undo must not be buried). Plans, approvals and declines go to the activity log. Unit test for plan checks, 2 ops tests, E13-11 to E13-13 |
| P13-T08 | Assistant activity page; Preferences shows how to connect an assistant and what the gate cannot stop | in review (CI) | Preferences › Optional › Activity opens AssistantActivityDialog: the log newest first (500 lines), each with time, tool, path, outcome and reason in words. Preferences already shows the `steward mcp` command and the honest limit (P13-T06). E13-14 |
| P13-T11 | Memory and performance check (product owner, 2026-12-15) | in review (CI) | Found on the owner's machine: `steward-cloud.service` failed at start every 30 s (1,300+ restarts) because `ProtectKernelModules=yes` drops a capability, which a user manager cannot do on systemd 261 (218/CAPABILITIES); removed, with a unit test that keeps capability-dropping settings out. Found in the code: the folder view's thumbnail map, its watch list and folder counts grew with every folder of a session and were never emptied, and the whole thumbnail map was sent to the view each time one thumbnail arrived; they are now emptied when another folder opens, and late results for a folder already left are dropped. `tests/e2e/test_soak_memory.py` repeats everyday actions and samples the app's memory (only with STEWARD_SOAK=<cycles>; not part of the gate). Result on 26.10, debug build: resident memory 427 MB after 10 cycles and 433 MB after 140 (about 50 KB a cycle), threads (33) and open files (40) unchanged: no leak to chase. Idle CPU after start-up 1–13 % of one core under software rendering (`test_soak_idle_cpu`). Open: once, at cycle ~145, the main loop stayed busy for over 12 s after dual pane off and the Starred page; not seen again in a targeted run |
| P6-T15 | A click-through demo of the real window on the site (product owner, 2026-12-15) | in review (CI) | Looked at the options first: tools that record a web app's HTML (Supademo, Reprise, Layerpath) cannot record a desktop app, and Qt for WebAssembly cannot carry GIO, D-Bus, SQLite or the file operations, so the demo is the app's own screens. `make demo` (tests/tools/capture_demo.py) drives the real app through 16 screens in the e2e session, saves a light and a dark capture of each as WebP, and reads every showing, named control and its place from the accessibility tree; with a dialog open only its own controls count (a closed popup menu can still report itself showing, so a dialog wins over a menu). `site/src/pages/try.astro` shows the capture with a button over each control, named as the app names it: links go to the next screen, the others say they work in Steward itself; Esc and Back go back, and the pictures follow the site's theme. The home is /home/alex so the path bar reads like a real one, and the sample photos get drawn skies so their thumbnails show something. Site test: the click-through demo is the real window. The captures are about 1.8 MB in all |
| P6-T16 | The website opens once on the first run (product owner, 2026-12-15) | in review (CI) | The first time the window opens, Steward opens https://m-umair-khan-dev.github.io/steward/ in the browser, 1.2 s after start so the window is up first. A new setting, `site-opened`, records it, so it never happens again, even when the welcome is skipped or not finished; it does not happen when Steward starts hidden at login, and people who update from an earlier version never see it (their welcome was already shown). Test builds count the opening instead of starting a browser. E6-11. The privacy page says so |
| P6-T17 | Reviews, stars and Buy Me a Coffee, on the site and on GitHub (product owner, 2026-12-15) | in review (CI) | Reviews are GitHub Discussions in a "Reviews" category, written with a form (`.github/DISCUSSION_TEMPLATE/reviews.yml`: a 1–5 star rating, the review, the Ubuntu version). The site reads them and the star count when it is built (`site/src/lib/reviews.ts`, GraphQL with the workflow's token), so visitors' browsers never contact GitHub; it shows the average, the best-voted reviews with initials (no avatar images) and "Write a review"; the Pages workflow rebuilds when a review is posted, edited or deleted, and daily. `/badge/rating.json` is a shields.io endpoint, so the README shows the rating; the README also shows the stars and a Buy Me a Coffee badge and has a support section. `.github/FUNDING.yml` adds the repository's Sponsor button. On the site the coffee card follows the reviews (and sits, shorter, on the download page; a link in every footer): it says what Steward never does (ads, account, tracking, paid tier), who builds it and what a coffee pays for, and offers a free alternative (a star or a review); star counts show only from 25. A plain link: no Buy Me a Coffee widget or script. Without a token, or before the category exists, the site invites the first review. Site test added |
| P6-T18 | Downloads that always exist, a Flatpak for other Linux, and links that open in a new tab (product owner, 2026-12-15) | in review (CI) | Found: the live site linked to v1.6.0 files before v1.6.0 was released (the page read the version from the metainfo on `website`), so every download was a 404; and the review link was a 404 because Discussions were off (now on; the Reviews category is HUMAN). The Pages build now reads the newest published release and its files from the GitHub API (`site/src/lib/release.ts`) and shows a button only for a file that release has; builds without a token (local, CI) use the metainfo as before. The release workflow starts the Pages build once a release is out (a release made with the workflow token starts no workflow by itself). A Flatpak card and install steps for Fedora, openSUSE, Arch and other Linux (shown once a release carries `steward_<version>_x86_64.flatpak`). Downloads, reviews, stars and the coffee open in a new tab. Site tests extended |
| P6-T19 | Shorter home and download pages (product owner, 2026-12-15) | done | Nothing removed; the hero is unchanged. Home 13.3 → 7.9 laptop screens: the 12 feature cards became a tour (list beside the feature at work, moving on by itself while on screen until someone picks), Tidy, Free Up Space, colours and the screenshots share one set of pills, the promises are one slim band, Previous versions joined the AI band as the third extra, and the shortcuts sit beside the questions. Download 8 → 3.8: three .deb cards a row, the install steps as tabs (.deb, snap file, Flatpak; each card's "how to install" opens its tab), a distro picker for the Flatpak, and the reference sections as four cards. `site/public/tabs.js` does the tabs (arrows, Home, End; links into a panel open it); without JavaScript every panel shows, as before. The site tests were changed with the layout: the feature test now picks tabs (the last card is no longer on the page until chosen), the layout test checks the tour's list sits beside the feature (above it on a phone) in place of counting bento columns, the download test opens each tab through its "how to install" link, and a new test checks that with JavaScript off every section is still there. |
| P6-T20 | A smoother site (product owner, 2026-12-15) | done | Measured first (`site/scripts/perf.mjs`, `npm run perf`: wheel-scrolls each page and reports frame times, idle work and where time went). Causes and fixes, nothing removed and no visible change (pixel diff: download page identical, home page differs only in image-load timing and text smoothing): (1) the parallax wrote the scroll position to a variable on the root, so every scroll frame restyled the whole page; each background layer now gets its own transform. (2) Cards, the tour list and the AI panels blurred what was behind them while the background drifted, so each was re-blurred every frame; they keep the same see-through colour, a touch more opaque, without live blur (the header keeps its blur). (3) The far background layer was blurred as a whole while its shapes moved; each shape is blurred on its own layer now. (4) The turning edges (App Center, closing panel, AI panels) are drawn on a layer of their own, and the keys' press is a transform plus a faded overlay rather than colour and shadow changes. (5) Each animated scene has `contain: layout paint style`. In the no-GPU container: home scroll main-thread work 1350 → 711 ms, style 778 → 189 ms; idle work at the top 280 → 81 ms per 3 s. A site test guards (1), (2) and (5). Left as is: the hero's shimmering title (the hero stays unchanged) and the AI scenes' clocks, which cost about 2 ms a frame only while on screen. |
| P6-T21 | The feature tour plays each demo once, then moves on (product owner, 2026-12-15) | done | It moved every 7 s and cut demos off mid-way. Now each feature's demo starts from the beginning, the tour reads that demo's own loop (8–14 s) and moves on when it ends: a highlight glides to the next name and the next demo slides in. A bar on the chosen name fills over the loop and stops whenever the demo stops (off screen, motion off). Picking a feature ends the tour. Site test added. |
| P6-T22 | A modern guide (product owner, 2026-12-15) | done | The guide was plain text. Front page: a search box (to the search page), three "Start here" cards with screenshots, and each section as a grid of cards with an icon, title and summary. Each page: the side list with icons (the current page marked, scrolled into view), a breadcrumb, an icon and reading time, the subject's screenshot where one exists (`site/src/lib/guide.ts`), headings that link to themselves, app names in bold styled as labels, styled lists, keys, tables and quotes, a sticky "On this page" that follows the reading on pages with sub-headings, Previous and Next cards in the side list's order, and "Edit this page on GitHub". No page text changed. Icons are the site's own line drawings. Site test added. Fix after CI: the last sections of a page could not reach the top third of the window, so "On this page" stayed on the one before (it depended on font heights, so it passed locally and failed on CI); a jump now marks where it went while that heading is on screen, until the reader scrolls. |
| P6-T23 | What's new as a timeline (product owner, 2026-12-15) | done | The changelog page is a timeline, newest first (same-day releases by version). Each change is a card with an icon, its name, its keys and its text, parsed from the release notes, which stay unchanged (they are also the in-app What's New and the Debian changelog); a note that doesn't parse renders as before. The newest three releases are open; older ones show their summary and open on request. A sticky Versions list follows the scroll, a link to a release opens it, and the top shows the latest version, a download button and how to be told of new releases on GitHub. Site test added. |
| P6-T24 | A welcome before the home page (product owner, 2026-12-15) | done | On the first home-page visit of a session, "Steward" arrives as scattered letters that try on typefaces (serif italic, mono, light serif, sans) and the icon's colours (amber, orange, aubergine) while they sort themselves into the name, which ends in the site's aubergine-to-amber gradient; the icon's three layers settle underneath, and after about 3 s the welcome lifts away. Any key, a click or Skip intro ends it; it never plays with motion off or reduced motion, never without JavaScript, and (changed at the owner's request, 2026-12-15) it plays on every load of the home page, a refresh included, rather than once per visit; the test now checks it plays again after a reload. Test robots skip it unless the address has ?intro, so other tests start on the page. Only the overlay is new; the hero is unchanged. Site test added. The way out (owner, 2026-12-15): the icon and the name fly up and land on the header's logo, which gives a small pop, while the welcome lifts away followed by three bands in the icon's colours (aubergine, orange, amber); about 3.5 s in all. |
| P6-T25 | The website's checks apart from the app's (product owner, 2026-12-15) | done | New workflow `site.yml` ("Website"): build, search index, link check and E6-08, on pushes and pull requests that touch `site/`. `ci.yml` lost its site job and gained a "what changed" job: when every changed file belongs to the website alone (`site/` except the release notes in `site/src/content/changelog`, which the app build, the .deb and E6-related app tests read; `docs/PROGRESS.md`; the website's workflows), lint, test, e2e and deb are skipped and the gate passes without them. When in doubt (new branch, base not found) everything runs. Checked against past commits: website-only changes skip, app changes, release notes and new branches run. The Website workflow starts for every push and pull request but runs its tests only when `site/` changed; its "website gate" check always reports and `main` requires it (with `gate`), so a red website blocks a merge to main (owner, 2026-12-15). Found the same day: the intro had vanished from the live site because a new review (a discussion event) rebuilt Pages from main, which is behind `website`; reviews, the daily refresh, releases and runs by hand always run from main. `pages.yml` now publishes the `website` branch for every event except a push while that branch exists. This takes effect once `pages.yml` reaches main; until then the site was republished from `website` by hand. The checks workflow is named "Website checks" so it isn't confused with "Website" (Pages). Then (owner, 2026-12-15) fully separate: `ci.yml` starts only for the app's files and `site.yml` ("Website checks") only for the website's (a `paths` filter on each, so neither shows up for the other's changes); the "what changed" jobs and both gate requirements are gone, and `main` no longer requires `gate` or `website gate` (a workflow that never starts would leave a required check waiting forever). Deploys: the 10:02 rollback was a reviewer's new review (#57), which started a Pages build in their name; reviewers have no access to the repo. `pages.yml` no longer rebuilds on discussion events, picks up reviews every three hours instead, and its publish job runs only for the owner, the schedule and the release workflow. |
| P6-T26 | Collaboration rules (product owner, 2026-12-15) | done | A second person is joining. CONTRIBUTING.md has "Branches and pull requests": nobody pushes to `main`; branch from the latest `main` (`name/topic`), open a pull request into `main` with the template, green checks, one approval from the maintainer (CODEOWNERS), all conversations resolved, then merge with a merge commit and delete the branch. Releases, versions, workflows and the website's publishing stay with the maintainer. GitHub enforces it: the `main` ruleset requires a pull request with one approval from a code owner, cancels approvals when new commits arrive and requires conversations resolved; a new ruleset gives `website` (which publishes the site) the same protection. The maintainer (admin) can merge their own pull requests without an approval (bypass for pull requests only), but cannot push to `main` or `website` directly either. |
| P6-T27 | A clearer README (product owner, 2026-12-15) | done | Same content, easier to take in: Download, Try it and Website buttons and a release badge under the title; a one-line promise (tidy, plan first, Undo, no account or tracking); install per system in fold-outs (.deb for 24.04/26.04/26.10, the snap file for 22.04 with its permission line, the Flatpak for other Linux, as on the download page) with the channel table brought up to date (snap and Flatpak files are on the release, Snap Store in review); the features as a two-column grid with icons; a new section for the three optional 1.6 features; the long screenshot gallery folded away; reviews and the coffee QR side by side; a small footer with the website, guide and What's new. Checked with GitHub's own Markdown renderer. |
| P6-T28 | Where people post (product owner, 2026-12-15) | in progress (HUMAN) | Discussions categories: keep Announcements, General, Q&A and Reviews; add Feature requests (slug `feature-requests`); delete Ideas, Polls and Show and tell (none had a discussion). GitHub has no API for categories, so the owner does that in Settings. Bugs go to Issues, not a category: `.github/ISSUE_TEMPLATE/bug_report.yml` (what happened, steps, version, system, install method, screenshots and log) and `config.yml`, whose links send feature requests, questions, reviews and security reports to the right place. Blank issues stay allowed, because the app's Report a Bug opens one with the version and system filled in. Forms for Feature requests and Q&A in `.github/DISCUSSION_TEMPLATE/`. CI's path filter also skips documentation and GitHub's forms now (root `*.md`, `docs/`, the issue and discussion forms, CODEOWNERS, FUNDING, the pull request template): this pull request had started the app's nine jobs for forms and notes only. |
| P6-T29 | An animated Tidy demo in the README (product owner, 2026-12-15) | done | After reading the READMEs of the most-starred repositories and desktop apps (ollama, PowerToys, excalidraw, LocalSend, Zed, Files…) and studies of READMEs and stars, an animated Tidy demo captured from the real app (`make readme-gif`, `tests/tools/capture_readme_gif.py`: messy Downloads, the plan, sorted, Ctrl+Z), light or dark with the reader's GitHub theme, about 350 KB each. A shorter README with folded features and a community section was tried and dropped: the owner preferred the calm layout, so the README is as before with the demo at the top of Highlights. |
| P6-T30 | A modern Contribute page (product owner, 2026-12-15) | done | Banner with Find a first issue (GitHub's /contribute) and Read the rules; eight ways to help as cards, the ones without code first (report a bug, suggest a feature, translate, review, answer questions, write code, spread the word, a coffee); issues labelled good first issue or help wanted, read from GitHub when the site is built (`src/lib/issues.ts`; without a token the page links to GitHub's list); a first pull request in five numbered steps matching CONTRIBUTING.md, with terminal blocks and copy buttons (hidden without JavaScript); the house rules from AGENTS.md as a checklist; code of conduct, security, Discussions and the guide. No third-party requests in the browser. Site test added. |
| P13-T12 | The AI page in Steward's own look, modern rather than sci-fi (product owner, 2026-12-15) | in review (CI) | Read current guidance first: design systems mark AI with one restrained cue (a gradient edge or glow, a spark always with words), and dark neon pages now read as generic. The AI band and page drop the deep-space background, grid floor, scanlines, glitch and monospace labels; they use the site's light and dark themes, Steward's aubergine and Ubuntu orange, glass cards, and one cue: a thin aubergine-to-orange edge that turns slowly round the live scenes (motion on only). The gate scene's colours are theme tokens; its log is titled Activity like the app's page; labels are in sentence case. Scenes, timings, text the tests read and accessibility unchanged |
| P13-T10 | Tips and What's New for the optional features; version 1.6.0 (product owner, 2026-12-15) | in review (CI) | Three tips (`versions`, `plain-search`, `assistants`) with their own scenes; Try It opens Preferences on the Optional page (`win.optional-preferences`). Release notes 1.6.0 (What's New, site changelog, metainfo); Cargo version 1.6.0, so merging releases it. E11-34 lists the three new tips (the tip list grew; the scenario's list is updated, not loosened). E13-15, E13-16. First CI run: E11-34 and E13-15 could not click the last tips, because 17 rows of 34 px no longer fit the dialog and the last ones were cut off (an app bug, not a scenario one): the list now scrolls, keeps the current tip in view, and its rows are 30 px, so all 17 fit at the usual size Later (2026-12-15): E11-34b timed out on three of four CI runs, always on a whole-window accessibility read (60 s) while the tip animation played; the harness now has `App.locate`, which finds one control inside a named dialog and stops at the first match (same rules as `find_node`), and `mouse_click` uses it. The scenario still clicks Pause and Play with the real pointer and checks both states The first `locate` searched depth-first and still timed out on CI (PR #53, 15 s): it walked the whole main window before the dialog. It now searches breadth-first, so it reaches the dialog's buttons after a few levels. |
| P13-T09 | Translations, guide pages, website | in review (CI) | E6-03. Strings were translated with each task; guide pages `versions` and `assistants`, a plain-language part in `search`, an Optional line in `preferences`, and an "Off until you turn them on" section on the landing page |

| ID | Scenario | Expected |
|---|---|---|
| E13-01 | A fresh profile; open Preferences › Optional Features | Every switch is off; no Versions tab, no assistant entries, no model on disk, no `steward mcp` listener |
| E13-02 | Versions on, a fixture with fake ZFS snapshots; Properties of a changed file | The Versions tab lists the earlier copies, newest first, with dates; identical copies appear once |
| E13-03 | Restore an earlier version; then Undo | The file has the old content and the newer one is in the Trash; Undo brings the newer one back, and the restored copy goes to the Trash (Undo never deletes) |
| E13-04 | Versions on, no snapshots on the fixture | The tab says there are none and how to turn snapshots on; nothing else changes |
| E13-05 | Versions off | No Versions tab anywhere |
| E13-06 | Smart search on (no model); search "pdf from last week bigger than 1 MB" | Only PDFs changed in the last seven days above 1 MB are listed |
| E13-07 | Turn on the model; refuse the download | Nothing is downloaded; search keeps working with the query reader |
| E13-08 | Model present (fixture copy); search words that are not in a file's name but match its meaning | The file is listed; with the model turned off it is removed from disk |
| E13-09 | Agents off; start `steward mcp` | It exits at once with a message to turn the gate on in Preferences |
| E13-10 | Agents on, one read-only folder; an assistant lists, searches and reads | Only that folder is visible; paths outside it, links out of it and secret files are refused and logged |
| E13-11 | The assistant asks to move three files in a "may change" folder | Steward shows the plan; nothing moves until Approve; after Approve the files move |
| E13-12 | Refuse a plan; ask to delete | Nothing changes; a deletion is only ever a move to the Trash, after approval |
| E13-13 | Two approved plans in one session; Undo | Both are reversed in one step |
| E13-14 | Activity page | Every request from E13-10 to E13-13, allowed or refused, with time and outcome |
| E13-15 | Tips: the three optional features' tips; Try It | Each shows its title; Try It opens Preferences on the Optional page |
| E13-16 | What's New | The newest notes name Previous versions, Plain-language search and the AI assistant gate |

## Phase 14: Ubuntu 24.04 in full, state models and Check for Updates (product owner, 2026-12-16)

On the new VM (15 cores, 16 GB; Kubernetes stopped while testing, `sudo
systemctl start kubelet` brings it back). The owner asked for the whole
suite on 24.04, more scenarios so every feature is covered, the app's state
tested against a model, and a check for updates per edition. All of it runs
locally (owner: "only locally").

| ID | Task | Status | Notes |
|---|---|---|---|
| P14-T01 | 24.04 as a full lane: every scenario on 24.04's libraries; `make deb-test deb=FILE` installs a .deb you already have | in progress | Before this, only the 6 smoke scenarios (E0-*, `install` mark) ever ran against 24.04. `make e2e UBUNTU_VERSION=24.04` builds with Qt 6.4 and runs everything; parts write their own summary (`junit-<n>.xml`) so `shard=1/3`, `2/3`, `3/3` can run side by side. `deb=FILE` copies the file into a build context (`DEB_SOURCE=given`), so a release's .deb is tested as published. The v1.6.0 .deb for 24.04 passed its 6 smoke scenarios on a clean 24.04 (74 s). First full run on 24.04 (three parts side by side, about 39 min): 253 passed, 12 failed, 1 skipped. Every original scenario passed except E6-03 (the new update strings were not translated yet; they are now) and E2-07, whose Cancel click timed out reading the accessibility tree while five runs and a compile shared the machine; it passed on its own. The other ten were mistakes in the new scenarios, fixed (see T02 to T05) |
| P14-T02 | State model for tabs and navigation (E14-02) | in progress | `tests/e2e/test_p14_model.py`, Hypothesis `RuleBasedStateMachine`. The model holds the tabs, the shown one, each tab's folder, Back/Forward, the selection and pinned tabs; random steps (open, Back, Forward, Up, new tab, close, switch, pin, select, restart), each sent half the time as keys and half as the action; after every step the app must match. A failing run is shrunk and kept in `artifacts/e2e/model/db`, so the next run tries it first. `make e2e k=E14_02 examples=40 random=1` for a longer, fresh run. First run on 24.04: the scenario read Back and Forward under the wrong key (`nav`; the test state calls it `navigation`, which now also reports `can_go_up`), and Hypothesis 6.98 (24.04) refuses a database with `derandomize`, so fixed runs go without one. Then it passed, fixed and with 20 random sequences |
| P14-T03 | State model for file operations, Undo and Redo against the disk (E14-03) | in progress | Two folders; new folder, rename, copy or cut and paste across, Trash, Undo, Redo. After every step the disk, the listing and Undo/Redo availability must match the model. Passes on 24.04 |
| P14-T04 | Scenarios for what no scenario checked (E14-04 to E14-12) | in progress | Found by listing every action against the scenarios: filter as you type, Swap Panes, Markdown save and revert, zoom keys and their limits, Delete Permanently, Open With, Alt+Home and Reload, settings that must survive a restart, and the main window in each of the five languages (no English left where a translation exists). 206 → 221 scenarios. Scenario mistakes found on 24.04 and fixed: the language check counted real folder names (Documents, Projects) as untranslated labels; Swap Panes checked the pane before it had listed the folder; the settings and Home/Reload checks read keys the test state does not have. **App bug found by E14-04:** Ctrl+F asked the controller to focus the filter and waited for the answer, so a letter typed straight after it went to the folder view and was lost ("NOT" became "ot"); the shortcut now focuses the field in the same key press |
| P14-T05 | Check for Updates per edition (ADR 0023) | in progress | `core::update` and `controller/update.rs`. The edition is fixed at build time (`STEWARD_EDITION`: ubuntu-24.04, ubuntu-26.04, ubuntu-26.10, flatpak, snap); each .deb edition is offered only its own release's file, the Flatpak its .flatpak, the snap is told the Snap Store brings it, a build from source doesn't check. Daily by default (weekly, monthly, never). A found update shows only a quiet Update button beside the main menu; the menu item reads "Check for Updates…" or "Update to Steward X…"; Preferences › General › Updates has the setting and Check Now. Download to `~/.cache/steward/updates` under a temporary name, checked against SHA256SUMS or the .sha256, then `pkexec apt-get install -y` for a .deb or the system's software installer for the Flatpak. Skip This Version. PRIVACY.md and the site's privacy page list the request. E14-13 to E14-16 with a local stand-in for GitHub's releases. Found on 24.04 and fixed: Release Notes' visibility was `undefined` before the first check (a QML warning in every language); a download that failed its checksum stayed in the cache under its final name (now `.part` until it matches, and names that look like paths are refused). All 9 update cases pass |
| P14-T06 | E2-07 on a busy machine | done (local) | On the 24.04 full run the 2 GB copy finished in about 4 s, before the scenario found the Operations popover's Cancel (screenshot: "Copied 1 item"). The step delay goes from 2 to 10 ms, so the copy runs at least 20 s; what the scenario checks is unchanged (Cancel stops it midway, no partial file, nothing journalled). The scenario was wrong, not the app. |
| P14-T07 | Update check: the release page when the API fails, the reason kept, GNOME's proxy (owner, 2026-12-16: backend only, the dialog unchanged) | in progress | A tester's 24.04 laptop said "could not reach GitHub" while Steward's client reached the API from here. Now: (1) if GitHub's API fails for any reason but a wrong clock, Steward reads the release's page (`/releases/latest` redirects to the tag) and its `SHA256SUMS`, which are not under the API's 60-an-hour limit; an update still installs only after its checksum matches. (2) A failure is told apart (`update::Problem`): rate-limited (with the minutes until GitHub allows requests again, from `Retry-After` or `x-ratelimit-reset`), clock (certificate expired or not yet valid), offline (no DNS, refused, timed out, proxy failed), other. It is logged and in the state (`problem`, `retryMinutes`) for a later dialog; the message on screen is the same. (3) The check and the download go through the proxy in GNOME's settings (GIO's resolver), not only `http_proxy`. Unit tests pass (3 new); E14-17 and E14-18 (fallback install, both routes failing, no connection, a stand-in proxy) are written and not run yet. `rustls` becomes a direct dependency of steward-core, only to read certificate errors. |
| P14-T08 | Rule 13: an older release or another edition never costs the others a feature (owner, 2026-12-16) | done (local) | AGENTS.md rule 13 and DESIGN.md §10.1: where 24.04, 26.04, the snap or the Flatpak lacks something, the code checks at run time and uses it where it exists, with a fallback elsewhere, in both directions; each fallback has a switch that forces it on the newest release (like `STEWARD_LEGACY_FX=1`) and a scenario that runs it. Rule 6's out-of-date "GTK 4.14, libadwaita 1.5" becomes "build and run on the oldest supported release (24.04, Qt 6.4)". CONTRIBUTING.md points to the rule, and its 7 links broken by the move to `.github/` are fixed. |
| P14-T09 | Flatpak test lanes: the released bundle, and the whole suite inside a test Flatpak | in progress | `make flatpak-test flatpak=FILE` installs a .flatpak on a plain Ubuntu with only Flatpak and the KDE 6.11 runtime, and runs the smoke scenarios against `flatpak run` (installed-app mode). The released 1.7.0 bundle passes 7 of 7. `make flatpak-e2e-build` builds the same manifest with the test hooks (`--features e2e`, `dist/flatpak-e2e/steward-e2e.flatpak`); `make flatpak-e2e` installs it once (under a lock, so parts can run side by side) and runs the suite through `flatpak run --filesystem=/tmp`. Found on the way: `flatpak run` needs a system D-Bus, which a container lacks (the runners start one), and `appstreamcli compose` needs the SVG loader to read the icon (`librsvg2-common` in the build image). First run of the full suite inside the Flatpak is under way. |
| P14-T10 | UI audit: screenshots of every screen and its states, checked by eye and from the accessibility tree; five fixes (owner, 2026-12-16) | in progress | `tests/spikes/ui_audit.py` captures, in light and dark, the screens `make shots` leaves out (menus, dialogs, list view, empty folder, rename, search, every Preferences page top and scrolled, and the tab strip: hovered, pinned with its name, both tab menus, a long name, 20 tabs) and checks each for controls off the window, overlapping buttons and unnamed controls. Found and fixed: (1) an "on" switch was graphite and (2) selected text system blue, because Qt's Basic controls draw them with the palette's `dark` and `highlight`, which Steward never set; the window's palette now takes `Theme.accent`, so they follow the chosen colour, Ubuntu's accent under System, and Aqua Splash (selected text 8.6 to 11.5:1, the switch 3.5:1 or more in every palette). (3) An open workspace kept the folder's title, path bar, status bar, folder buttons and sidebar highlight; it now covers the folder as a tool page does. (4) A sidebar taller than the window hid the current entry behind the Computer row; the current entry scrolls into view and a fade shows that the list goes on. (5) The kind chips were cut mid-chip with no sign of more; the cut edges fade and the wheel scrolls the row. Free Up Space adds up file sizes while the disk counts blocks, so sparse files make its numbers disagree; left for later. |

## Blocked / waiting for a human

- **HUMAN (P6-T17): reviews and the Sponsor button on GitHub.** Discussions are on (2026-12-15). Still to do in the web UI, which the API cannot: (1) Discussions › Categories (pencil) › New category: name **Reviews**, format **Open-ended discussion**, so its address ends in `/categories/reviews`. (2) Settings › General › Features: tick **Sponsorships**; the Sponsor button then shows once `.github/FUNDING.yml` is on `main`.

- Optional (ADR 0022's caveat): time the int8 model on a 2020 laptop
  without AVX-VNNI. No longer a gate for P13-T05.
- Optional (ADR 0021): on a real desktop with Snapper, run the command the
  Versions tab shows and check that the copies appear (the container check
  had no Snapper service, so the command was run with `--no-dbus`).

- Save the snap store login as the GitHub secret SNAPCRAFT_STORE_CREDENTIALS
  (docs/snap.md, "From CI") so releases reach the edge channel.
- Now that this machine uses Docker Engine, run `make app` once and confirm
  the window opens on the desktop (ADR 0004).
- P1-T16: sign off the look against the reference captures.
- E1-17: check that pointing at the rail slides the sidebar out (pointer input
  is not automated).
- Decide whether to add tabs (the reference shows a second header row of tabs).
- P2-T05: drag files between Steward and Files (Nautilus) both ways; Ctrl-drag
  copies; copy in one and paste in the other.
- Phase 3: index a real, large home; watch CPU, disk activity and battery
  behaviour (the indexer runs at nice 19; the systemd unit adds idle I/O).
- Phase 4: Tidy a copy of a real, messy Downloads folder and judge the
  result. Check a workspace item on a real external drive after unplugging
  and replugging (shown greyed with the drive's name while unplugged).
- Phase 5: on a real Ubuntu install, compare Smart Clean's sizes with `du`,
  compare About with Settings › System › About, and read every suggestion's
  reason for clarity. Check the sidebar's Installed count against
  `apt list --installed`, `snap list` and `flatpak list`.
- Phase 8, on real 24.04 and 26.04 desktops (P8-S1 was built on the
  fallbacks, ADR 0014):
  - turn on "Open the Shelf with a key" and press Ctrl+Alt+Space from
    another app; check it appears in Settings › Keyboard › Custom Shortcuts
    and goes away when turned off;
  - drag files from Files and from Steward into Holding and onto a pinned
    folder (Ctrl copies); drag a held file out into another app;
  - where GNOME places the Shelf window, and whether it should stay on top;
  - the tray icon in the top bar (needs the Ubuntu AppIndicator extension):
    click opens and closes the Shelf, middle click shows the window;
  - "Open at login": log out and in; Steward should start with no window;
  - Activities search: type a workspace's name; a link; a collection;
  - decide whether the portal route for the key is worth adding on 26.04,
    and decision O4 (is the Shell extension, P8-T05, in scope).
- Phase 9: load `browser-extension/extension` in Firefox (about:debugging)
  with the packaged Steward and save a page; sign it on addons.mozilla.org;
  publish in the Chrome Web Store and fill in its ID; decide whether to
  submit the Flatpak to Flathub (needs the public repository and app ID).
- Phase 7: try Open In with the terminals and editors actually installed;
  check the AI Agents numbers against a real machine's usage.
- Phase 6 (from DESIGN.md's HUMAN list):
  - trademark search for the name Steward (ADR 0016);
  - review the five translations, or mark them beta;
  - create the project signing key and store it as APT_SIGNING_KEY in CI;
  - choose hosting and DNS; set the repository URL in Cargo.toml and the
    placeholder addresses (maintainer, security, conduct, metainfo, the
    download page);
  - install from staging on real 24.04 and 26.04 machines and use it for a
    day;
  - one pass with the Orca screen reader;
  - measure launch and memory on real hardware (docs/perf.md);
  - file the performance issues listed in docs/perf.md;
  - tag the release.
- P9-T03 (more languages, hosted translation service) is on hold by the
  product owner's decision (2026-11-23).
- Website (P6-T10) resumed 2026-12-13 and is on GitHub Pages (ADR 0018).
  The apt repository it once described is still planned; the download page
  points at the .debs on GitHub Releases.
- 2026-11-23: this machine moved from Docker Desktop to Docker Engine
  (Ubuntu's docker.io) at the product owner's request: Docker Desktop's
  virtual disk had grown to 85 GB and never gave space back, and its 3.8 GB
  VM crashed under load. The Engine keeps data in /var/lib/docker; the user
  is in the `docker` group (effective after logging in again).

## Next

- Phase 8 waits for the product owner's go-ahead.
- HUMAN: Settings › Pages must use "GitHub Actions" as the source for
  `.github/workflows/pages.yml` to publish (turned on 2026-12-13).
- After #43 merges: take `website` out of pages.yml's push branches and out
  of the github-pages environment's branch rules (added 2026-12-13 so the
  site could be shared before the 1.5.0 release merged).
- The .deb files in dist/ are from before Phase 7; rebuild with `make deb`
  (and UBUNTU_VERSION=24.04) when a new test build is wanted.
- Small follow-ups seen in Phase 7: Preferences has no control yet for the
  `content-folders` setting (folders outside Home to read for search); the
  bookmark-fetch setting is the only one with a privacy note.
- Known gaps to look at in Phase 6:
  - The collapsed sidebar rail does not list the tool pages yet.
  - Smart Clean walks the home folder instead of using the index (fine on
    the fixture; to measure in the performance pass, P6-T14).
  - Page strings in QML are not yet translatable (P6-T04).
