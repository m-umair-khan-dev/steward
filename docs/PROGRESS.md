# Progress

Read this first in every session, and update it before stopping (AGENTS.md
rule 2). This page is the overview. Each phase's tasks, with what was done
and why, are in [docs/progress/](progress/); what waits for a person is in
[progress/human-checks.md](progress/human-checks.md).

## How to update it

- **A task:** add or change its row in the phase file
  (`docs/progress/phase-NN-….md`), as before: ID, task, status, notes.
- **A new phase:** a new file, `docs/progress/phase-NN-<a-few-words>.md`,
  starting with `# Phase NN: <title>` and the task table.
- **Something only a person can do:** a bullet in
  `docs/progress/human-checks.md` (AGENTS.md rule 9).
- **Then run `python3 tests/tools/progress_summary.py`.** It rewrites the
  tables below from the phase files, and `make lint` fails if they are stale.
- Keep **Current phase** and **Next** short and current, by hand.

## Current phase

**Phase 15: OneDrive that never loses an edit** (product owner,
2026-12-21), with the owner's requests as they come. Steward 1.14.0 is the
latest release. Earlier phases are complete on 26.10 for what can be built
without a human; their desktop checks are in
[progress/human-checks.md](progress/human-checks.md).

## Release targets

Develop and gate on **Ubuntu 26.10** (ADR 0007). 24.04 and 26.04 are tested once
the whole project is complete. Code stays within the 24.04 APIs (ADR 0001).

<!-- progress-summary: begin (tests/tools/progress_summary.py writes this part) -->

## Phases

| Phase | Tasks done | Details |
|---|---|---|
| Phase 0: Foundations, harness and spikes (complete) | 13 of 13 | [phase-00-foundations-harness-and-spikes.md](progress/phase-00-foundations-harness-and-spikes.md) |
| Phase 1: Browse (complete on 26.10, pending HUMAN sign-off) | 19 of 19 | [phase-01-browse.md](progress/phase-01-browse.md) |
| Phase 2: File operations and Undo (complete on 26.10) | 13 of 13 | [phase-02-file-operations-and-undo.md](progress/phase-02-file-operations-and-undo.md) |
| Phase 3: Index, folder sizes, search and Peek (complete on 26.10) | 13 of 13 | [phase-03-index-folder-sizes-search-and.md](progress/phase-03-index-folder-sizes-search-and.md) |
| Phase 4: Smart Downloads, Dual pane and Workspaces (complete on 26.10) | 10 of 10 | [phase-04-smart-downloads-dual-pane-and.md](progress/phase-04-smart-downloads-dual-pane-and.md) |
| Phase 5: Smart Clean, Installed and About This Computer (complete on 26.10) | 12 of 12 | [phase-05-smart-clean-installed-and-about.md](progress/phase-05-smart-clean-installed-and-about.md) |
| Phase 6: Release 1.0 (complete on 26.10, website on hold) | 14 of 14 | [phase-06-release-1-0.md](progress/phase-06-release-1-0.md) |
| Phase 7: Developer and content tools (complete on 26.10) | 12 of 12 | [phase-07-developer-and-content-tools.md](progress/phase-07-developer-and-content-tools.md) |
| Phase 8: Around the desktop (complete on 26.10, HUMAN checks pending) | 4 of 7 | [phase-08-around-the-desktop.md](progress/phase-08-around-the-desktop.md) |
| Phase 9: Reach (in progress) | 4 of 7 | [phase-09-reach.md](progress/phase-09-reach.md) |
| Phase 10: The UI with the real mouse (product owner's request, 2026-11-24) | 5 of 5 | [phase-10-the-ui-with-the-real.md](progress/phase-10-the-ui-with-the-real.md) |
| Phase 11: Feedback from GitHub issues (product owner's request, 2026-11-26) | 47 of 49 | [phase-11-feedback-from-github-issues.md](progress/phase-11-feedback-from-github-issues.md) |
| Phase 12: OneDrive (product owner's request, 2026-12-02) | 15 of 16 | [phase-12-onedrive.md](progress/phase-12-onedrive.md) |
| Phase 13: Opt-in assistants, search and versions (product owner, 2026-12-14) | 29 of 29 | [phase-13-opt-in-assistants-search-and.md](progress/phase-13-opt-in-assistants-search-and.md) |
| Phase 14: Ubuntu 24.04 in full, state models and Check for Updates (product own… | 58 of 64 | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| Phase 15: OneDrive that never loses an edit (product owner, 2026-12-21) | 34 of 41 | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |

## Tasks not done yet

| ID | Task | Status | Details |
|---|---|---|---|
| P8-S1 | Spike: shortcut, tray, extension | deferred to HUMAN | [phase-08-around-the-desktop.md](progress/phase-08-around-the-desktop.md) |
| P8-S2 | Spike: phones | on hold | [phase-08-around-the-desktop.md](progress/phase-08-around-the-desktop.md) |
| P8-T05 | Shell extension | waits for P8-S1 and decision O4 | [phase-08-around-the-desktop.md](progress/phase-08-around-the-desktop.md) |
| P9-T02 | Flatpak manifest and build | built offline; Flathub lint clean but for the pub… | [phase-09-reach.md](progress/phase-09-reach.md) |
| P9-T03 | Translation workflow; more languages | on hold | [phase-09-reach.md](progress/phase-09-reach.md) |
| P9-T05 | Snap for the Snap Store and App Center (product owner's request, 2026… | every release reaches edge from CI (1.12.0 is rev… | [phase-09-reach.md](progress/phase-09-reach.md) |
| P11-T26 | End-to-end runs log every action (2026-12-05) | in progress | [phase-11-feedback-from-github-issues.md](progress/phase-11-feedback-from-github-issues.md) |
| P11-T55 | Ubuntu 24.04 fixes (product owner, 2026-12-14) | in progress | [phase-11-feedback-from-github-issues.md](progress/phase-11-feedback-from-github-issues.md) |
| P12-T02 | Sign-in end to end and the keyring | waiting (HUMAN) | [phase-12-onedrive.md](progress/phase-12-onedrive.md) |
| P14-T09 | Flatpak test lanes: the released bundle, and the whole suite inside a… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T11 | Ubuntu 26.04: the whole suite, and switches flipped the way a screen… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T47 | Release 1.14.0 | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T56 | An Arch package, with its own updates | in review | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P6-T34 | News on the website, with a bell | in review | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T58 | Release 1.15.0 | in review | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T63 | UX pass: keyboard focus, readable text sizes, inline name checks, a w… | in progress (branch `ux-improvement-poc`, not com… | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T65 | Installed apps are found off the window's thread | in review (PR #146) | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T66 | A burst of changes in an open folder reaches the window in batches | in review (PR #146) | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T67 | Copies are flushed to disk once per job, not once per file | in review (PR #146) | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T68 | Optional tracing and a local metrics stack for development | in review (PR #146) | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T69 | The window is worked out once at start-up, and hidden menus stop rebu… | in review (PR #146) | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T70 | PROGRESS.md is a short overview; each phase has its own file | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |

## Waiting for a human

19 checks need real hardware, a real desktop session, a decision or a secret (AGENTS.md rule 9): [progress/human-checks.md](progress/human-checks.md).

<!-- progress-summary: end -->

## Next

- Merge order for the open pull requests: #99, then #100 (stacked on it);
  #101 and #102 each add a row after P14-T37 here, so the second to merge
  needs that one-line conflict resolved.
- Their commit messages still end with a "Co-Authored-By: Claude" line,
  which the owner does not want: remove it from the squash message when
  merging (the history rewrite was not allowed).
- HUMAN (P13-T05): try search by meaning on the owner's computer once
  #99 and #100 are released, choosing each model in Preferences.
- Test builds: `make deb` (and UBUNTU_VERSION=24.04) when one is wanted;
  the released .debs are on GitHub Releases.
- Small follow-up from Phase 7: Preferences has no control yet for the
  `content-folders` setting (folders outside Home to read for search).
- Known gaps from Phase 6:
  - The collapsed sidebar rail does not list the tool pages.
  - Smart Clean walks the home folder instead of using the index (fine on
    the fixture; to measure in the performance pass, P6-T14).
