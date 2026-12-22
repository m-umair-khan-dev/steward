# ADR 0029: Windows and macOS are built separately first, then move in

- Status: accepted (product owner, 2026-12-21)
- Phase: 14 (P14-T48)
- Amends: ADR 0026 (its decision 1 for Windows and macOS, and decisions 2,
  5 and 6 for them)

## Context

ADR 0026 planned the Windows and macOS versions inside this codebase, one job
at a time. Issue #111 looked at what that takes at release 1.14.0, and the
counts hold: 95 of the 138 Rust source files use GLib, GIO, D-Bus or other
Linux interfaces, and the app and its engine schedule work through GLib in at
least 47 places. The port would change working Linux code almost everywhere,
under tests that cannot run on the other systems.

## Decision

1. **Windows, and macOS after it, are built in a separate repository first**
   ([MSanan791/steward-desktop](https://github.com/MSanan791/steward-desktop)).
   This repository stays the Linux app, for every distribution.
2. **Once that app works and is tested, it moves in here**, into a folder of
   its own, `desktop/`, with its full history and its authors' credit. It is
   built and tested by itself, beside the Linux app, not mixed into it.
3. **What both use is shared afterwards, one part at a time,** in `shared/`
   (sorting, file kinds, search rules, translations). A part moves there when
   both apps use it and its tests pass on every system.
4. **Nothing moves now.** The Linux app keeps its folders. `desktop/` and
   `shared/` are made when there is something to put in them.

## So that the move stays possible

- The same licence (GPL-3.0-or-later), and where possible the same Rust and
  cxx-qt versions.
- A file copied from here keeps its notices and names the file and commit it
  came from.
- The same rules hold there: one module changes files, a test comes with
  each feature, every text can be translated.

## Consequences

- Until the move, a fix reaches the other app only when someone copies it.
- `steward-core::platform` stays as it is: a list of the jobs that differ per
  system. Nothing else uses it yet. Whether it is still needed is decided at
  the move.
- After the move, CI needs Windows and macOS runners, which run only when
  `desktop/` or `shared/` changes. HUMAN: runners and signing cost money.
