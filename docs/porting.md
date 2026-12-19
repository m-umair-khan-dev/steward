# Porting Steward to macOS and Windows: the rules

Steward runs on Linux today. This document sets the rules for bringing it to
macOS and Windows. Read [.github/CONTRIBUTING.md](../.github/CONTRIBUTING.md)
first: the branch, pull request and review rules apply to everyone. Why the
port is shaped this way is in [ADR 0026](adr/0026-platform-layer.md).

## Where things go

```
crates/
  app/qml/              the screens (QML): shared by every system
  app/src/              the app: Rust behind the screens
  core/src/             the engine: folders, plans, search
  core/src/ops/         the ONLY place that changes files (AGENTS.md rule 10)
  core/src/platform/    the jobs that differ per system
      mod.rs            the list of jobs, and where the Linux code is
      linux.rs          Linux: every job done
      macos.rs          macOS: the jobs done so far
      windows.rs        Windows: the jobs done so far
  indexer/              the background search index
  cli/                  the `steward` command
packaging/
  debian/  flatpak/     Linux packages (the Snap is in snap/)
  macos/                the .app and .dmg
  windows/              the installer
docs/
  porting.md            this file
  adr/                  decisions, one file each
```

## The rules

1. **One codebase.** Never copy a file to make a macOS or Windows version
   of it. Code that differs sits beside the Linux code, behind
   `#[cfg(target_os = "macos")]` or `#[cfg(target_os = "windows")]`.
2. **The screens stay shared.** Change a QML file only to hide something a
   system cannot do yet, never to give one system its own design.
3. **Port one job per pull request.** The jobs are listed in
   `crates/core/src/platform/mod.rs`. A pull request writes one job,
   tests it, and adds it to `DONE` in that system's file (`macos.rs` or
   `windows.rs`). Task IDs follow `docs/PROGRESS.md`.
4. **Only `ops` changes files** (AGENTS.md rule 10). The Trash, copying,
   moving and deleting for macOS or Windows are written inside
   `crates/core/src/ops/`. The `ops` check fails anything else.
5. **Hide what is missing; take nothing from Linux** (rule 13). Where a
   feature needs a job a system has not done, ask
   `platform::has(Job::…)` and hide the feature there. Never remove or
   weaken it on Linux.
6. **Never run on a real home folder** (rule 4). A development build starts
   only in a home folder that contains `.steward-fixture`. Make a fake home
   (below) and never remove or work around this check.
7. **Linux stays green.** CI runs on Linux only for now, and every pull
   request must pass it. Run `cargo test` on your Mac or Windows computer
   too, and say so in the pull request.
8. **Write tests with the code** (rule 5): unit tests that run on that
   system. Never weaken a test to make it pass (rule 7).
9. **Translations and headers.** Every user-visible string goes through
   `p.t("…")` in QML or gettext in Rust, and every new file starts with the
   two SPDX lines.
10. **Nothing from `fileosmac/`** (rule 12). It is there to look at.
11. **Ask the owner first** about a CI runner for macOS or Windows, signing
    and notarising, publishing a download, or calling a system supported.
    These cost money or need accounts (ADR 0026).

## Does one codebase make the app heavier?

No. Only the source repository grows, by a few small files; the app each
person downloads does not.

- **Code for other systems is removed when the app is built.** Code behind
  `#[cfg(target_os = "macos")]` is left out of the Linux build by the Rust
  compiler, and the other way round. The Linux `.deb` has no macOS or
  Windows code in it.
- **Libraries can be per system too.** List a library that only one system
  needs under `[target.'cfg(target_os = "macos")'.dependencies]` (or
  `windows`) in that crate's `Cargo.toml`. Other systems never download or
  build it, and the Linux-only libraries (GIO, D-Bus) stay out of the
  macOS and Windows builds the same way.
- **The run-time check is tiny.** `platform::has(job)` looks in a list of
  at most eleven items, fixed when the app is built.
- **Each system gets its own package.** Nobody downloads the code for all
  three.

An app's size comes mostly from the Qt libraries, icons, images and
translations, which are the same either way. Separate copies per system
would not make any build smaller; every fix would just have to be made
several times.

## Building natively

On Linux everything runs in Docker (`make`). On macOS and Windows it cannot,
because the window has to be drawn by that system, so you build natively.
This is the one exception to AGENTS.md rule 3. Steward has not been built on
either system yet: making `cargo check -p steward-core` pass is the first
task.

**macOS** (14 or newer):

```sh
xcode-select --install
brew install rustup qt glib pkgconf gettext
rustup-init -y
export QMAKE="$(brew --prefix qt)/bin/qmake"
```

**Windows** (10 or 11):

1. Install Visual Studio Build Tools with "Desktop development with C++".
2. Install Rust from [rustup.rs](https://rustup.rs) (the MSVC toolchain).
3. Install Qt 6 for MSVC with the Qt Online Installer, and set `QMAKE` to
   its `bin\qmake.exe`.

The repository pins Rust in `rust-toolchain.toml`; `cargo` fetches it.

**A fake home to run in** (macOS shown; on Windows set `USERPROFILE`):

```sh
mkdir -p ~/steward-fake-home/{Documents,Downloads,Pictures}
touch ~/steward-fake-home/.steward-fixture
HOME=~/steward-fake-home cargo run -p steward-app
```

## The jobs

Each job's comment in `platform/mod.rs` says where the Linux code is. A good
order, easiest first:

| # | Job | Linux | macOS | Windows |
|---|---|---|---|---|
| 1 | System facts | `/proc` | `sysctl`, `libproc` | `GlobalMemoryStatusEx`, WMI |
| 2 | Settings | GSettings | `NSUserDefaults` | the registry, or a file in `%APPDATA%` |
| 3 | Trash (in `ops`) | FreeDesktop Trash | `NSFileManager.trashItem` | the Recycle Bin (`IFileOperation`) |
| 4 | Watch folders | GIO monitors | FSEvents | `ReadDirectoryChangesW` |
| 5 | Open With | `.desktop` files | Launch Services | file associations (`SHAssocEnumHandlers`) |
| 6 | Places | GIO volume monitor | `/Volumes`, Disk Arbitration | drive letters |
| 7 | Thumbnails | thumbnailers in `bwrap` | QuickLook | `IThumbnailCache` |
| 8 | Status icon | StatusNotifierItem | `NSStatusItem` | the notification area |
| 9 | Global shortcut | GNOME keybinding | a global hotkey | `RegisterHotKey` |
| 10 | Background indexer | D-Bus + systemd | a launchd agent | a startup task |
| 11 | Previous versions | Btrfs, ZFS snapshots | Time Machine snapshots | Volume Shadow Copies |

Questions go to [Discussions](https://github.com/m-umair-khan-dev/steward/discussions).
