# Bringing Steward to another platform: the rules

Steward is built and tested on Ubuntu, and ships as a native `.deb` for
Debian and Ubuntu, and as a Snap and a Flatpak for other Linux
distributions. These rules apply to anyone bringing it somewhere else: a
native package for another distribution (Arch, Fedora and Red Hat,
openSUSE, …), or another operating system (macOS, Windows, a BSD, …).

Read [.github/CONTRIBUTING.md](../.github/CONTRIBUTING.md) first: the
branch, pull request and review rules apply to everyone. Why the code is
shaped this way is in [ADR 0026](adr/0026-platform-layer.md).

## Two kinds of platform

| | Another Linux distribution | Another operating system |
|---|---|---|
| Examples | Arch, Fedora, Red Hat, openSUSE, Debian | macOS, Windows, FreeBSD |
| The code | the same as Ubuntu's: no changes | the jobs in `platform/` are written for it |
| What you add | a package in `packaging/<name>/` | `platform/<name>.rs`, the code, and `packaging/<name>/` |
| Builds in | Docker, like Ubuntu (AGENTS.md rule 3) | natively on that system |

A different desktop on Linux (KDE, Xfce, …) is not a new platform either.
Steward runs there. The few GNOME-only parts (the Shelf's key, the search
provider) do nothing on other desktops; making one work there is a
run-time check, never a separate build (rule 3 below).

## Where things go

```
crates/
  app/qml/              the screens (QML): shared by every platform
  app/src/              the app: Rust behind the screens
  core/src/             the engine: folders, plans, search
  core/src/ops/         the ONLY place that changes files (AGENTS.md rule 10)
  core/src/platform/    the jobs that differ per operating system
      mod.rs            the list of jobs, and where the Linux code is
      linux.rs          Linux (every distribution): every job done
      macos.rs          macOS: the jobs done so far
      windows.rs        Windows: the jobs done so far
  indexer/              the background search index
  cli/                  the `steward` command
packaging/
  debian/               the .deb (Debian, Ubuntu, Mint, …)
  flatpak/              the Flatpak (the Snap is in snap/)
  macos/                the .app and .dmg (planned)
  windows/              the installer (planned)
  <name>/               add one folder per new package or system
docs/
  porting.md            this file
  adr/                  decisions, one file each
```

## Rules for every platform

1. **One codebase.** Never copy a file to make a version of it for one
   platform. Code that differs sits beside the Linux code, behind
   `#[cfg(target_os = "…")]`.
2. **The screens stay shared.** Change a QML file only to hide something a
   platform cannot do yet, never to give one platform its own design.
3. **Hide what is missing; take nothing from the others** (AGENTS.md rule
   13). Where a platform lacks something (a job, an older Qt, a sandbox),
   check at run time and hide the feature or use a fallback there. Never
   remove or weaken it everywhere.
4. **Only `ops` changes files** (rule 10). The `ops` check fails anything
   else.
5. **Never run on a real home folder** (rule 4). A development build starts
   only in a home folder that contains `.steward-fixture` (see below).
   Never remove or work around this check.
6. **Ubuntu stays green.** CI runs on Ubuntu, and every pull request must
   pass it. Test on your platform too, and say how in the pull request.
7. **Write tests with the code** (rule 5). Never weaken a test to make it
   pass (rule 7).
8. **One change per pull request**, with a task ID from
   `docs/PROGRESS.md` and a row there saying what was done.
9. **Translations and headers.** Every user-visible string goes through
   `p.t("…")` in QML or gettext in Rust, and every new file starts with the
   two SPDX lines.
10. **Credit stays.** Keep the copyright lines, `AUTHORS`, `NOTICE` and the
    licence in every package.
11. **Nothing from `fileosmac/`** (rule 12). It is there to look at.
12. **Ask the owner first** about a new CI runner, signing or notarising,
    publishing to a store or a download page, or calling a platform
    supported. These cost money, need accounts, or speak for the project.

## Extra rules for another Linux distribution

1. **Use the distribution's own format**: a `PKGBUILD` for Arch (the AUR),
   an RPM `.spec` for Fedora, Red Hat and openSUSE, and so on, in
   `packaging/<name>/`.
2. **Build it in that distribution's container**, through `make`, like the
   `.deb` (rule 3).
3. **Install the same files as the `.deb`.** The list is `assets` under
   `[package.metadata.deb]` in `crates/app/Cargo.toml`: the binaries in
   `/usr/bin` and `/usr/libexec`, the desktop file, the icons, the GSettings
   schema, the D-Bus service and the systemd user unit, the GNOME search
   provider, the polkit policy, the metainfo, the man page and the
   translations. A missing one breaks a feature without an error.
4. **Name the same dependencies.** The list is `depends` and `recommends`
   in the same place: Qt 6.4 or newer with its QML modules and Wayland and
   SVG plugins, `shared-mime-info`, `bubblewrap` (for thumbnails),
   `python3`, `bsdtar` (`libarchive-tools`) and D-Bus; and, recommended,
   gvfs, `xdg-user-dirs`, poppler and gnome-keyring. Use the
   distribution's own package names.
5. **No code changes for one distribution.** If a distribution lacks
   something, that is a run-time check (rule 3 above), which then helps
   every distribution that lacks it.
6. **Prove it installs and upgrades**: a CI job that builds the package
   in that distribution's container, installs it with the distribution's
   package manager, and upgrades it to a newer version, like the `.deb`'s
   check (`docker/scripts/apt-e2e`).

## Extra rules for another operating system

1. **Port one job per pull request.** The jobs are listed in
   `crates/core/src/platform/mod.rs`. A pull request writes one job, tests
   it, and adds it to `DONE` in that system's file (`macos.rs`,
   `windows.rs`, or a new `<name>.rs` added to `mod.rs`).
2. **File-changing jobs go inside `ops`**: the Trash, copying, moving and
   deleting.
3. **Libraries for one system are listed for that system only**, under
   `[target.'cfg(target_os = "…")'.dependencies]` in the crate's
   `Cargo.toml`.
4. **It builds natively.** A Linux container cannot show the window on
   another system. This is the one exception to AGENTS.md rule 3.
5. **The tests that drive the app** read Linux's accessibility bus
   (AT-SPI). Until the owner decides how to test on another system, unit
   tests (`cargo test`) are the proof, run on that system and reported in
   the pull request.

## Does one codebase make the app heavier?

No. Only the source repository grows, by a few small files; the app each
person downloads does not.

- **Code for other systems is removed when the app is built.** Code behind
  `#[cfg(target_os = "macos")]` is left out of the Linux build by the Rust
  compiler, and the other way round. The Linux packages have no macOS or
  Windows code in them.
- **Libraries can be per system too** (rule 3 above). Other systems never
  download or build them, and the Linux-only libraries (GIO, D-Bus) stay
  out of the macOS and Windows builds the same way.
- **The run-time check is tiny.** `platform::has(job)` looks in a list of
  at most eleven items, fixed when the app is built.
- **Each platform gets its own package.** Nobody downloads the code for all
  of them.

An app's size comes mostly from the Qt libraries, icons, images and
translations, which are the same either way. Separate copies per platform
would not make any build smaller; every fix would just have to be made
several times.

## Getting set up

**Another Linux distribution:** the same as Ubuntu. Install Docker with
Compose and `make`, then follow `.github/CONTRIBUTING.md` (`make init`,
`make app`).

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
Steward has not been built on macOS or Windows yet: making
`cargo check -p steward-core` pass is the first task there.

**A fake home to run in** (outside Docker; on Windows set `USERPROFILE`
instead of `HOME`):

```sh
mkdir -p ~/steward-fake-home/{Documents,Downloads,Pictures}
touch ~/steward-fake-home/.steward-fixture
HOME=~/steward-fake-home cargo run -p steward-app
```

## The jobs that differ per operating system

Each job's comment in `platform/mod.rs` says where the Linux code is. A
new operating system adds its own column here. A good order, easiest
first:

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
