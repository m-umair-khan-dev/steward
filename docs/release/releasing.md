# Releasing

Only the owner merges into `main`. A ruleset on `main` requires a pull
request and a green `gate` check (`.github/workflows/ci.yml`), with the
branch up to date before merging. The owner can bypass it.

## What runs where

| When | Workflow | What it does |
|---|---|---|
| Every pull request, every push to `main` | CI | Lint, unit and integration tests, every end-to-end scenario (26.10); the .deb for 24.04, 26.04 and 26.10, installed in a clean Ubuntu. `gate` is green only if all of it passed |
| Every push to `main` | Release | Nothing, unless `Cargo.toml` holds a version that has no tag yet |

The files search by meaning downloads (the models, split into graph and
weights, and their vocabulary) are not part of an app release. They live on
pre-releases of their own, `models-1` and later, made by hand with
`packaging/models/convert`; see [packaging/models/README.md](../../packaging/models/README.md).
The update check and the website ignore pre-releases.

## Making a release

1. In a pull request, raise `version` in `Cargo.toml` (for example
   1.0.0 → 1.0.1), refresh `Cargo.lock` (`make lockfile`), write the
   release notes in `site/src/content/changelog/1.0.1.md` (see
   [Release messages](#release-messages) below; a release
   without them does not build), and add a
   `<release version="1.0.1" date="…">` entry to
   `data/io.github.m_umair_khan_dev.steward.metainfo.xml`.
2. Merge it once `gate` is green.
3. The Release workflow then:
   - builds and install-tests the .deb for each Ubuntu release,
   - tags `v1.0.1` and publishes the GitHub Release with the .debs,
     `SHA256SUMS` and its text (`packaging/release-body`): What's new,
     then how to install, then the merged pull requests for contributors,
   - builds the snap and uploads it to the edge channel (see
     [snap.md](snap.md#from-ci)).
4. By hand: move the snap to stable (`snapcraft release steward <rev> stable`).

If the release workflow stops because the metainfo has no entry for the
new version, add it in a new pull request; the release runs on that merge.

If the Arch package or the Flatpak fails after the release is made, fix it
in a pull request, merge it, then run Actions › Release › Run workflow with
`arch_for` or `flatpak_for` set to the release's version (for example
1.18.1). It builds from that release's tag with main's packaging and
attaches the file to the release.

## Release messages

A release speaks to people in four places. Each has its own reader and
its own job, so each is written for that job, but all four come from the
same reviewed list of changes and never disagree with it.

| Message | Reader | When | Job | Source |
|---|---|---|---|---|
| Release pull request description | The owner and contributors | Before merging | Say what the release holds, how it was checked and what to watch | Written in the pull request |
| Software Update dialog | Someone deciding whether to update | Before updating | What they get, in a few short lines | Made from the release notes: the summary and each line's first sentence |
| What's New dialog, Preferences › What's New | Someone who has just updated | After updating | What changed and where to find it | The release notes, in full |
| The website's What's New page | Anyone | Always | The same | The release notes, in full: the same file |

The metainfo entry (software stores) and the .deb's changelog say the
same as the release notes in fewer words: see [the form](#the-form).

### Step 1: list what really changed

Before writing anything, list every change since the last tag from what
was merged, not from memory:

```
git log v<last>..origin/main --no-merges --format=%s
```

and read each task's row in `docs/progress/`. For every line you write
later, you must be able to point to the task that did it. Check names on
screen in the code (the `p.t("…")` strings): write "Customise Toolbar",
not what you think the menu says. Check numbers against what was measured
(the task row, `make perf`), and say "up to" when the gain varies.

Then sort the list:

- **For the person using Steward:** anything they could see, use or
  notice, including fixes and speed they would feel.
- **For contributors only:** tests, CI, refactoring, documentation,
  packaging scripts, development tools (tracing, profilers, the metrics
  stack), website-only changes.

If nothing is in the first group, there is no new version.

### Step 2: the release notes (`site/src/content/changelog/<version>.md`)

This one file is the What's New dialog, Preferences › What's New and the
website's What's New page. The app builds it in and the website renders
it, so **the app and the website always say exactly the same thing:
never write the website's What's New anywhere else**, and never edit one
without the other.

It is written for the person using Steward, in the words they see on
screen. It is **not** the pull request descriptions, and not GitHub's
list of merged pull requests. That list goes at the bottom of the GitHub
Release, under "For contributors", and never reaches the app.

**The test for every line:** would someone who has never seen the code
notice this while using Steward? If not, leave it out.

**Put in:**

- What the person can now do, or what works better, in their words: what
  they see and click, not how it was built.
- Fixes they could have noticed, starting with **Fixed**: and saying what
  went wrong before and what happens now.
- Where to find something new, with the names on screen
  (Preferences › Optional Features).

**Leave out:**

- Task IDs, pull request numbers, commit names and file or function names.
- Tests, CI, refactoring and documentation.
- Website-only changes: anything under `site/` other than these notes (the
  home page, reviews, screenshots, the docs pages). The website is not
  Steward.
- Changes for contributors: build setup, folder layout, porting rules,
  packaging scripts, development-only builds. They are in the "For
  contributors" list already.
- Anything a person would not notice.

**Instead of this, write that:**

| Not this | But this |
|---|---|
| P14-T44: The Shelf's key opens only the Shelf | **Fixed**: pressing Ctrl+Alt+Space opened the main window along with the Shelf. Now only the Shelf opens. |
| Every review on the home page, drifting | *(leave out: website only)* |
| E8-01 waits for focus in any of Steward's windows | *(leave out: a test)* |
| Refactor `pane.rs`; add `closable` to `PaneHeader` | **Two panes**: the second pane has a close button, and the main menu has Two Panes (F3). |
| Dialogs are made the first time they open | **Faster**: Steward opens up to twice as fast. |
| Tested in full on Ubuntu 24.04 | *(leave out, or say what the person gets: "**Fixed**: … on Ubuntu 24.04")* |
| Blazing-fast, all-new, reimagined experience | *(no marketing: say what is faster and by how much)* |

#### The form

- A front-matter block with `version`, `date`, `title` (`Steward
  <version>`) and `summary`: one sentence, at most 140 characters, the
  release in a line, in the same plain words. It heads the Software
  Update dialog's section on GitHub and the metainfo entry.
- One line per change, starting with `- ` and a short label in bold:
  `- **Tips in groups**: …` or `- **Fixed**: …`. New things first, fixes
  last; at most six lines. Group small changes under one label rather
  than listing each.
- **The first sentence of each line stands alone.** It says what the
  person gets; the sentences after it say where to find it and the
  detail. The Software Update dialog shows the label and the first
  sentence only, so it must make sense without the rest. Keep it under
  200 characters, and do not end it early with an abbreviation ("e.g.").
- Plain sentences, the project's style: short words, active voice, the
  names on screen, no marketing, no exclamation marks, no "we". The same
  terms as the app (Preferences, not Settings, for Steward's own window;
  Settings for GNOME's).
- **Bold is the only formatting.** The app's dialogs understand `**bold**`
  and nothing else: `*italics*`, `` `code` ``, links, headings and tags
  such as `<kbd>` appear as raw characters there. Write keys as plain text
  (Ctrl+Alt+Space) and names on screen as plain text (Preferences ›
  Optional Features).

The metainfo `<release>` entry says the same in fewer words: the summary
as a one-line `<p>`, then one `<li>` per line of the notes, without the
bold labels.

### Step 3: the Software Update dialog (before updating)

People on the previous version read this to decide whether to update. It
is the "What's new in Steward <version>" section at the top of the GitHub
Release, which `packaging/release-body` writes from the release notes:
the summary, each line's label and first sentence, then a pointer to the
full notes. The dialog shows that section's bulleted lines and nothing
else, so there is nothing to write by hand: get the notes' first
sentences right (Step 2) and this follows. Do not add bulleted lines
anywhere else in the release text: older versions show every one of them.

Before updating, say what the person gets. After updating, say what
changed and where to find it. That is why the dialog has the short form
and What's New has the full one.

### Step 4: the release pull request description

For the owner, who merges it, and contributors. Technical, and checkable:

1. **Summary:** the version and the release in one or two sentences.
2. **For people using Steward:** the release notes' lines, or a link to
   the notes file, so the reviewer reads what users will read.
3. **What is in it:** the tasks since the last tag, grouped (features,
   accessibility, speed, fixes, development only), each with its task ID
   and pull request, and measured numbers where there are any.
4. **Checks:** what ran (`gate`, scenarios, `make perf` numbers), and
   anything not run.
5. **Release files:** `Cargo.toml` and `Cargo.lock` versions, the notes
   file, the metainfo entry.
6. **Watch after release:** anything risky, and the hand step for the
   snap.

### Step 5: check before merging

- `make test` runs `tests/release/test_release_notes.py`: the front
  matter, bold as the only formatting, words that are for contributors
  (task IDs, pull request, CI, commit, refactor, website, file names and
  the like), at most six lines in the `- **Label**: …` form with fixes
  last, a short summary and first sentences that stand alone, and that
  the GitHub Release's What's New section is the short form.
- By eye, the reviewer checks what a machine cannot: every line is true
  for this release, a person would notice it, the names match the screen,
  and nothing a person would notice is missing.
- `python3 -I packaging/release-body <version> /dev/null` prints what the
  Software Update dialog will show.
