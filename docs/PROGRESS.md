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
2026-12-21), with the owner's requests as they come. Steward 1.15.0 is the
latest release (2026-12-22). Earlier phases are complete on 26.10 for what
can be built without a human; their desktop checks are in
[progress/human-checks.md](progress/human-checks.md).

Since 1.15.0, the owner's requests have been a UX pass and a reliability
and performance pass (rows P14-T63 to P14-T70, in the Phase 15 file):

- **UX (P14-T63, merged in #144):**
  - an audit against Apple's HIG, the GNOME HIG and WCAG 2.2;
  - keyboard focus everywhere, F6 between regions, text that follows the system's size;
  - name checks while you type, a way out of empty pages, small dialogs as popovers;
  - a switch in Preferences for each major layout change, and a stricter-contrast option.

  The guide for future UI work is [ux-guidelines.md](ux-guidelines.md).
- **Start-up (P14-T64 in #145, P14-T69 in #146):**
  - dialogs are made the first time they open;
  - the window is worked out once;
  - hidden menus no longer rebuild on every selection change.

  Warm launch went from 1,107 ms to 531 ms, and idle memory from 462 MB to 401 MB.
- **Reliability (P14-T65 to T67 in #146):**
  - app scan off the window's thread;
  - folder changes applied in batches: 3,000 new files no longer freeze the window for 5 s;
  - one disk sync per copy job: a folder of 1,500 files copies in about 0.3 s instead of up to 8.9 s.
- **Observability (P14-T68 in #146), development only:**
  - OTLP spans (`STEWARD_OTLP`) and a local Collector, Jaeger, Prometheus and Grafana stack (`make observe`);
  - Qt's QML profiler (`make qml-profile`);
  - built only with the cargo feature `observe`; release packages never turn it on, and `make lint` checks that. See [perf.md](perf.md).
- **This overview (P14-T70, #147):** each phase's rows are now in [progress/](progress/).
- **Real hardware, memory and tests (P14-T88 to T95, branch `perf-tasks`, 2026-12-30):**
  measured on the Dell test laptop with the observability stack, then eight tasks:
  - the grid's rows as a Rust list model (T88);
  - `make e2e jobs=… gpu=…`: the suite in about 30 minutes instead of 2 hours, set up
    for any machine in [tests/README.md](../tests/README.md) (T89);
  - search by meaning reads the person's files, not software, caches or the system,
    with its own leave-out list (T90);
  - the indexer's model leaves memory when idle (T91), glibc gives freed memory back
    (T92), the vectors are mapped from a file (T93);
  - `make perf` measures private memory, fat-LTO release builds (T94); start-up (T95).

  The analysis, the reasons and the measurements are in
  `docs/ENGINEERING_AUDIT_REPORT.md` section 13 (kept local: listed in
  `.git/info/exclude`). Testing each task on the Dell is next.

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
| Phase 14: Ubuntu 24.04 in full, state models and Check for Updates (product own… | 66 of 75 | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| Phase 15: OneDrive that never loses an edit (product owner, 2026-12-21) | 46 of 56 | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |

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
| P14-T88 | The grid's rows come from a Rust list model, not a JSON text parsed i… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T90 | Search by meaning reads the person's files, not software, caches or t… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T91 | The search model leaves memory after a long idle and comes back for t… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T92 | The indexer runs with glibc memory settings that give freed memory ba… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T93 | Search by meaning reads its vectors from a mapped file, not a copy in… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T94 | `make perf` measures private memory (USS) and PSS beside RSS, with th… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T95 | Start-up: parts hidden at first are made after the first frame (task… | in progress | [phase-14-ubuntu-24-04-in-full.md](progress/phase-14-ubuntu-24-04-in-full.md) |
| P14-T75 | A kind opens in place without moving the view, with a short animation | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T76 | Show sizes on folders, a choice in Appearance, off by default | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T77 | The homepage's screenshots, captured again from 1.16, and a gallery t… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T78 | The website on every screen: 1080p to 4K, Retina, phones and tablets | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T79 | "Up close" you can try: light and dark in one picture, a gliding tab,… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T80 | The fixture home's pictures, videos and PDFs are Steward illustration… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T81 | The homepage's Tidy animation on today's layout, and a guided tour on… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T82 | The Try page: the Steward guides the tour, Show me where leads step b… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T83 | The website fits the browser window it is in, at any scale and zoom;… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |
| P14-T84 | Steward opens faster: hidden parts are made when first opened, the st… | in review | [phase-15-onedrive-that-never-loses-an.md](progress/phase-15-onedrive-that-never-loses-an.md) |

## Waiting for a human

21 checks need real hardware, a real desktop session, a decision or a secret (AGENTS.md rule 9): [progress/human-checks.md](progress/human-checks.md).

<!-- progress-summary: end -->

## Next

- **Review and merge P14-T75 to T78** (one PR): a kind that opens in place keeps the view where it is, with a short animation; Show sizes on folders (off by default); the homepage's screenshots captured again from 1.16, sharp at twice the size; the whole website checked and fixed on 29 screens from phones to 4K (E6-14). Then release them as 1.16.1 or with the next version.
- **HUMAN after that release:** see [progress/human-checks.md](progress/human-checks.md).
  - Open a few menus and dialogs and check that they open as quickly and look the same as before (P14-T64, T69).
  - Run Orca and the screen magnifier through the toolbar, sidebar and dialogs (P14-T63).
- **Performance work found but not done:**
  - **Next start-up costs:** the folder grid's first cards and the Markdown page. Run `make qml-profile` before changing anything.
  - **Big folders:** a 10,000-item folder takes about 930 ms to list before its first cards show. Showing items as they arrive changes what you see, so it is the owner's call.
  - **Undo journal:** it commits once per item, so copying many separately selected files is not faster. Batching several steps per transaction would help, keeping `synchronous=FULL`.
  - **Preferences:** they are published as one JSON. Splitting them would spare the window re-reading all of them on each change.
  - **Span names include paths**, which gives Prometheus one series per folder. Give them fixed names, with the path as an attribute.
- **HUMAN (P13-T05):** try search by meaning on the owner's computer, choosing each model in Preferences.
- **Test builds:** `make deb` (and `UBUNTU_VERSION=24.04`) when one is wanted. The released .debs are on GitHub Releases.
- **Small follow-up from Phase 7:** Preferences has no control yet for the `content-folders` setting (folders outside Home to read for search).
- **Known gaps from Phase 6:**
  - The collapsed sidebar rail does not list the tool pages.
  - Smart Clean walks the home folder instead of using the index. That is fine on the fixture; it is to be measured in a performance pass (P6-T14).
