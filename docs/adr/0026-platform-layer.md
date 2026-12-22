# ADR 0026: One codebase, with the system-specific jobs in a platform layer

- Status: accepted; amended by ADR 0029 (Windows and macOS are built
  separately first)
- Phase: 14 (P14-T46)

## Context

A contributor (Sanan) will bring Steward to macOS and Windows
(2026-12-19). The owner asked for the folders and the rules first; the
porting comes in later pull requests. Today Steward runs only on Linux:
a native .deb for Debian and Ubuntu, and the Snap and Flatpak for other
distributions.

The screens (QML on Qt Quick) and Qt itself run on macOS and Windows. The
Rust behind them does not, as it stands. About 90 source files use GIO and
GLib (settings, trash, file monitors, mounts, app info), D-Bus (the
indexer service, the tray), `/proc`, `bwrap` or GNOME's keybindings.

The owner first suggested a `platform/` folder with a subfolder for each
system (Ubuntu, macOS, Windows, Arch), each holding that system's code.
Another Linux distribution (Arch, Fedora, Red Hat, …) is not a separate
platform: it runs the Linux code, and only its packaging differs.
`docs/porting.md` sets the rules for both kinds.

## Decision

1. **One codebase.** The screens, plans (Tidy, Clean Up), search ranking,
   translations and tests are shared. No copy of the code per system: each
   fix would have to be made several times, and the copies would drift.
2. **A platform layer for the jobs that differ.** `steward-core::platform`
   lists them (`Job`: trash, folder watching, settings, thumbnails, the
   background indexer, previous versions, the global shortcut, the status
   icon, Open With, places, system facts). Each system has a file
   (`linux.rs`, `macos.rs`, `windows.rs`) naming the jobs its build has
   done; `platform::has(job)` answers at run time. The code for a job sits
   beside the Linux code it replaces, behind `#[cfg(target_os = "…")]`.
3. **Linux is one platform.** Ubuntu, Debian, Fedora and Arch run the same
   code; they differ only in packaging. Packaging lives in `packaging/`:
   `debian/`, `flatpak/`, the Snap in `snap/`, and now `macos/` and
   `windows/`.
4. **Rule 10 holds.** A job that changes files (the Trash) is written inside
   `ops`, like every file change. The platform module only answers
   questions.
5. **Rule 13 holds.** A system that lacks a job hides what needs it (as the
   Snap and Flatpak already do through `sandbox::available`); it never takes
   the feature away from Linux.
6. **Rule 3 has one exception.** macOS and Windows cannot show the app
   from a Linux container, so work for them builds natively, following
   `docs/porting.md`. Linux work stays in Docker.
7. **The gate stays Linux** (`make check-all`) until a system has a CI runner
   and its own way to drive the app in tests: the end-to-end harness reads
   the Linux accessibility bus (AT-SPI), which macOS and Windows do not
   have. Until then a pull request for either must keep Linux green, and
   its author runs `cargo test` on that system and says so in the pull
   request. Neither is a supported release, and nothing is published for
   it, until the owner decides it is ready (HUMAN: runners cost money;
   signing needs an Apple Developer account and a Windows code-signing
   certificate).

## Consequences

- Linux behaviour does not change. `platform::has` is true for every job on
  Linux, and a unit test says so.
- A contributor ports one job per pull request, in the order
  `docs/porting.md` suggests, and the app tells them what is still missing
  (`platform::missing()`).
- `macos.rs` and `windows.rs` are compiled only on those systems, so Linux
  CI does not check them; they stay tiny until a runner exists.
