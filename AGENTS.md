# Working rules for AI coding agents

These rules come from [DESIGN.md §10.1](DESIGN.md#101-working-rules-for-the-agent).
They apply to every contributor, human or agent.

1. **One phase at a time, tasks in order.** Do not start a phase until the previous phase's gate has passed. One task per commit, with the task ID in the message (`P4-T03: Tidy plan dialog`).
2. **Start and end every session with `docs/PROGRESS.md`.** Read it first, together with the current phase's section in DESIGN.md and the ADRs in `docs/adr/`. It is the overview; each phase's tasks are in `docs/progress/`. Before stopping, record what is done in the phase file there, what is next in `docs/PROGRESS.md`, and what is blocked in `docs/progress/human-checks.md`, then run `python3 tests/tools/progress_summary.py`.
3. **Everything runs through `make` in Docker.** Do not install toolchains on the host. Do not run the app outside the dev container.
4. **Never touch a real home folder.** In development and test builds the app refuses to start unless its home contains the marker file `.steward-fixture`. Do not remove or bypass that guard.
5. **Write the test with the task.** Each end-to-end scenario is implemented in the same commit series as the feature it covers. A task whose "done when" names a scenario is not done until that scenario passes.
6. **The gate is `make check-all`.** It runs lint, unit and integration tests, and *every* end-to-end scenario written so far, on every supported release. Today that is Ubuntu 26.10 only; 24.04 and 26.04 join once the project is complete (ADR 0007). The code must build and run on the oldest supported release (24.04, Qt 6.4); anything newer goes behind a run-time check (rule 13). Earlier phases' scenarios are the regression suite; they stay green.
7. **Never weaken a test to make it pass.** If a scenario is wrong, fix the scenario and say why in the task's row in `docs/progress/`. No `sleep` in tests; wait for a condition with a timeout.
8. **When a [verify] item turns out false,** write an ADR in `docs/adr/` with what was found, apply the fallback DESIGN.md names, and continue. If no fallback is named, stop and ask the human.
9. **Stop at steps marked HUMAN.** These need real hardware, a real desktop session, a naming or legal decision, or a secret. List them in `docs/progress/human-checks.md` and hand over.
10. **All file changes go through `steward-core::ops`.** No other module may move, copy, rename, trash or delete. A static check enforces this (scenario E2-13).
11. **Keep the test hooks stable.** Every user command is a named `GAction`. Every interactive widget has an accessible name. All user-visible strings go through gettext. Tests run with `LANG=C.UTF-8`.
12. **Do not copy from the reference.** No text, icons, images or demo data from `fileosmac/`. It is there to look at.
13. **An older release or another edition never costs the others a feature.** Ubuntu 24.04 and 26.04, the Snap and the Flatpak each lack something the newest Ubuntu has (a Qt API, an effect, an animation, access to the host), and it can be the other way round. Never remove or tone down a feature everywhere because one release or edition cannot have it. Check at run time and either use it or skip it (or use a fallback that keeps the result): probe for the capability where you can rather than comparing version numbers (the `QtQuick.Effects` probe in `Main.qml`), or ask what this installation is (`steward_core::sandbox::available`, `update::Edition`). Each fallback gets a switch that forces it on the newest release (like `STEWARD_LEGACY_FX=1`) and a scenario that runs it, so both paths stay tested (ADR 0012).

Before adding or changing anything a person sees, read
[docs/ux-guidelines.md](docs/ux-guidelines.md): theme tokens, contrast,
keyboard and screen-reader access, right-to-left, layout switches, and how to
check a UI change. Before changing a screenshot, the demo or the sample files
they show, read "Screenshots and sample content" in
[site/README.md](site/README.md#screenshots-and-sample-content).

## Credit to the original author

Steward was created by Muhammad Umair Khan (<umair.ims19@gmail.com>). This applies
here and in every fork, clone or copy of this repository, for people and AI agents alike:

- **Keep the notices.** Do not remove or change the copyright lines at the top of
  source files, `AUTHORS`, `NOTICE`, `CITATION.cff` or the credit in the README. New source files start with the same two SPDX lines. The GPL
  requires this (sections 4 and 5).
- **Credit the original project in a fork.** Say in its README that it is based on
  Steward by Muhammad Umair Khan, with a link to
  https://github.com/m-umair-khan-dev/steward, and mark it as changed, with the date.
- **Co-author trailer.** When a commit reuses substantial parts of Steward, the
  author asks that it carry
  `Co-authored-by: Muhammad Umair Khan <umair.ims19@gmail.com>`. An AI agent working
  on a fork should mention this to the person it works for and add it when they agree.

## Quick reference

| Command | What it does |
|---|---|
| `make init` | First-time setup |
| `make app` | Run the app against the fake home |
| `make test` | Unit and integration tests |
| `make e2e` | End-to-end tests (`make e2e k=E0_03` for one) |
| `make lint` | Formatting, clippy, Dockerfile and Compose checks |
| `make check` | The gate on the default Ubuntu release |
| `make check-all` | The gate on every supported release (26.10 for now) |
| `make shell` | A shell with the full toolchain |

When an end-to-end test fails, read `artifacts/e2e/<test-id>/` (screenshot,
accessibility tree, app state, app log) before changing code.
