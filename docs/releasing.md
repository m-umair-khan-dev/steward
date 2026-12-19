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
     `SHA256SUMS` and notes (install steps, then the merged pull requests),
   - builds the snap and uploads it to the edge channel (see
     [snap.md](snap.md#from-ci)).
4. By hand: move the snap to stable (`snapcraft release steward <rev> stable`).

If the release workflow stops because the metainfo has no entry for the
new version, add it in a new pull request; the release runs on that merge.

## What's New: what the release notes say

`site/src/content/changelog/<version>.md` is shown in three places: the
**What's New** dialog the first time Steward opens after an update, the
website's What's New page, and (shorter) the metainfo entry that software
stores show. Write it for the person using Steward, not for the people
building it. It is not the pull request descriptions.

**Put in:**

- What the person can now do, or what works better, in their words: what
  they see and click, not how it was built.
- Fixes they could have noticed, starting with **Fixed**: and saying what
  went wrong before and what happens now.
- Where to find something new, with the names on screen
  (Preferences › Optional Features).

**Leave out:**

- Task IDs, pull request numbers, commit names and file or function names.
- Tests, CI, refactoring, documentation, and website-only changes.
- Changes for contributors (build setup, porting rules). These go in the
  GitHub Release, which lists the merged pull requests by itself.
- Anything a person would not notice.

**The form:**

- A front-matter block with `version`, `date`, `title` (`Steward
  <version>`) and `summary` (one sentence: the release in a line).
- One line per change, starting with `- ` and a short label in bold:
  `- **Tips in groups**: …` or `- **Fixed**: …`. New things first, fixes
  last; at most about six lines.
- Plain sentences, the project's style (short words, active voice, no
  marketing).
- **Bold is the only formatting.** The app's dialog understands `**bold**`
  and nothing else: `*italics*`, `` `code` ``, links and tags such as
  `<kbd>` appear as raw characters there. Write keys as plain text
  (Ctrl+Alt+Space).

The metainfo `<release>` entry says the same in fewer words: a one-line
`<p>`, then one `<li>` per line of the notes, without the bold labels.

