# Contributing

Thanks for helping. This project is built in the open, by people and by AI
coding agents working under the same rules.

## Before you start

1. Read [DESIGN.md](../DESIGN.md), at least §1 (decisions) and §10 (the plan).
2. Read [AGENTS.md](../AGENTS.md). Its rules apply to everyone, not only agents.
3. Check [docs/PROGRESS.md](../docs/PROGRESS.md) for what is in progress.

## Setting up

All development happens in Docker. You need Docker with Compose and `make`.

```sh
make init
make app
```

## Workflow

- Work on one task from the current phase in [DESIGN.md §10](../DESIGN.md#10-implementation-plan-phases-and-end-to-end-tests).
- One task per commit; put the task ID first in the message, e.g. `P1-T03: grid and list views`.
  No `feat:`/`chore:`-style prefixes.
- Write or update the end-to-end scenario for the task in the same change.
- Run `make check` before opening a pull request if you can. CI runs the
  full gate on GitHub either way.

## Branches and pull requests

Nobody pushes to `main`. Every change, however small, goes through a branch
and a pull request, and is merged only after it is approved. GitHub enforces
this: a direct push to `main` is refused.

1. **Start from the latest `main`.**

   ```sh
   git switch main
   git pull
   git switch -c yourname/short-topic     # e.g. sanan/fix-tab-crash
   ```

   One branch per task or fix. Keep it small: a pull request that does one
   thing is reviewed faster.

2. **Commit and push your branch.** Commit messages follow the rule above
   (`P11-T07: …`). Push only your own branch:

   ```sh
   git push -u origin yourname/short-topic
   ```

3. **Open a pull request into `main`.** Fill in the template: what changed,
   why, how you tested it, and screenshots for anything you can see. Open it
   as a draft while you are still working on it.

4. **Wait for the checks.** CI runs the app's lint, tests, end-to-end
   scenarios and .deb builds when app files change; "Website checks" runs
   when `site/` changes. Fix anything red before asking for a review. When an
   end-to-end test fails, read its artifacts (screenshot, accessibility tree,
   app log) first.

5. **Review.** The maintainer (@m-umair-khan-dev) reviews every pull request
   (see [CODEOWNERS](CODEOWNERS)). One approval is required. Answer
   every comment and resolve the conversation; all conversations must be
   resolved before merging. Pushing new commits after an approval cancels it,
   and the pull request needs approving again.

6. **Keep it up to date.** If `main` moves on, update your branch
   (`git pull origin main`, or GitHub's "Update branch") and fix any conflicts
   on your branch, never on `main`.

7. **Merge.** Once it is approved and the checks are green, merge it with
   **Create a merge commit** (it keeps one commit per task), then delete the
   branch.

### Also

- Never commit secrets: `.env`, keys, tokens, credentials. If you do by
  mistake, tell the maintainer at once; removing the commit is not enough.
- Releases, version numbers, the Snap Store and publishing the website are
  the maintainer's. Don't change `Cargo.toml` versions, `.github/workflows/`
  or the Pages settings without agreeing it in an issue first.
- Discuss anything big in an issue before writing it.
- If a feature, effect or animation can't work on an older Ubuntu, in the Snap
  or in the Flatpak, keep it everywhere it can: check at run time, use it or
  skip it there, and test both paths ([AGENTS.md](../AGENTS.md) rule 13).
- The rules in [AGENTS.md](../AGENTS.md) apply to you too: everything through
  `make` in Docker, never a real home folder, file changes only through
  `steward-core::ops`, tests written with the feature and never weakened, and
  nothing copied from `fileosmac/`.

## macOS and Windows

This repository is the Linux app. The Windows and macOS app is built in a
repository of its own first, and moves in here later: see
[docs/porting.md](../docs/porting.md#windows-and-macos).

## Decisions

Anything that changes the architecture, or a finding that contradicts DESIGN.md,
gets an Architecture Decision Record in [docs/adr/](../docs/adr/). Copy the template.

## Credit and forks

Steward is © 2026 Muhammad Umair Khan and licensed under the GPL-3.0-or-later.
If you fork or redistribute it:

- keep `AUTHORS`, `NOTICE`, `CITATION.cff` and the SPDX lines at the top of each
  source file (new files get the same two lines);
- credit the original project in your README: *"Based on
  [Steward](https://github.com/m-umair-khan-dev/steward) by Muhammad Umair Khan"*,
  and say that your version is changed, with the date;
- when a commit reuses substantial parts of Steward, please add
  `Co-authored-by: Muhammad Umair Khan <umair.ims19@gmail.com>`. This is a request,
  not a licence term.

See [AGENTS.md](../AGENTS.md#credit-to-the-original-author) for the same rules as
they apply to AI agents.

## Code of conduct

Be kind, be specific, assume good intent.
