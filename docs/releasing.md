# Releasing

Only the owner merges into `main`. A ruleset on `main` requires a pull
request and a green `gate` check (`.github/workflows/ci.yml`), with the
branch up to date before merging. The owner can bypass it.

## What runs where

| When | Workflow | What it does |
|---|---|---|
| Every pull request, every push to `main` | CI | Lint, unit and integration tests, every end-to-end scenario (26.10); the .deb for 24.04, 26.04 and 26.10, installed in a clean Ubuntu. `gate` is green only if all of it passed |
| Every push to `main` | Release | Nothing, unless `Cargo.toml` holds a version that has no tag yet |

## Making a release

1. In a pull request, raise `version` in `Cargo.toml` (for example
   1.0.0 → 1.0.1), refresh `Cargo.lock` (`make lockfile`), write the
   release notes in `site/src/content/changelog/1.0.1.md` (see
   [What's New](#whats-new-what-the-release-notes-say) below; a release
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

## What's New: what the release notes say

`site/src/content/changelog/<version>.md` is the one text every person
using Steward reads about a release. It is shown in five places:

| Where | When |
|---|---|
| **Software Update** dialog | Before updating: the "What's new" section at the top of the GitHub Release, copied from this file. The dialog shows that section and nothing else |
| **What's New** dialog | The first time Steward opens after an update |
| **Preferences › What's New** | Every version, newest first |
| The website's What's New page | Always |
| Software stores (metainfo) and the .deb's changelog | Shorter: see below |

So it is written for the person using Steward, in the words they see on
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
  packaging scripts. They are in the "For contributors" list already.
- Anything a person would not notice. A release with nothing a person
  would notice gets no new version.

**Instead of this, write that:**

| Not this | But this |
|---|---|
| P14-T44: The Shelf's key opens only the Shelf | **Fixed**: pressing Ctrl+Alt+Space opened the main window along with the Shelf. Now only the Shelf opens. |
| Every review on the home page, drifting | *(leave out: website only)* |
| E8-01 waits for focus in any of Steward's windows | *(leave out: a test)* |
| Refactor `pane.rs`; add `closable` to `PaneHeader` | **Two panes**: the second pane has a close button, and the main menu has Two Panes (F3). |
| Tested in full on Ubuntu 24.04 | *(leave out, or say what the person gets: "**Fixed**: … on Ubuntu 24.04")* |

**The form:**

- A front-matter block with `version`, `date`, `title` (`Steward
  <version>`) and `summary` (one sentence: the release in a line, in the
  same plain words; it is shown under "What's new" in the Software Update
  dialog too).
- One line per change, starting with `- ` and a short label in bold:
  `- **Tips in groups**: …` or `- **Fixed**: …`. New things first, fixes
  last; at most six lines.
- Plain sentences, the project's style (short words, active voice, no
  marketing).
- **Bold is the only formatting.** The app's dialogs understand `**bold**`
  and nothing else: `*italics*`, `` `code` ``, links, headings and tags
  such as `<kbd>` appear as raw characters there. Write keys as plain text
  (Ctrl+Alt+Space) and names on screen as plain text (Preferences ›
  Optional Features).

**Checked on every pull request** (`tests/release/test_release_notes.py`,
part of `make test`): the front matter, bold as the only formatting, words
that are for contributors (task IDs, pull request, CI, commit, refactor,
website, file names and the like), and, from 1.14.0 on, at most six lines
in the `- **Label**: …` form with fixes last. Whether a line says
something a person would notice is for the reviewer.

The metainfo `<release>` entry says the same in fewer words: a one-line
`<p>`, then one `<li>` per line of the notes, without the bold labels.

