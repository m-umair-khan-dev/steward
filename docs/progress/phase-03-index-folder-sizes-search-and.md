# Phase 3: Index, folder sizes, search and Peek (complete on 26.10)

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
