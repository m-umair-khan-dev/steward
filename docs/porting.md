# Bringing Steward to another platform: the rules

Steward is built and tested on Ubuntu, and ships as a native `.deb` for
Debian and Ubuntu, and as a Snap and a Flatpak for other Linux
distributions. These rules apply to anyone bringing it somewhere else: a
native package for another distribution (Arch, Fedora and Red Hat,
openSUSE, …), or another operating system (macOS, Windows, a BSD, …).

Read [.github/CONTRIBUTING.md](../.github/CONTRIBUTING.md) first: the
branch, pull request and review rules apply to everyone. Why the code is
shaped this way is in [ADR 0026](adr/0026-platform-layer.md) and
[ADR 0029](adr/0029-windows-and-macos-move-in-later.md).

## Two kinds of platform

| | Another Linux distribution | Another operating system |
|---|---|---|
| Examples | Arch, Fedora, Red Hat, openSUSE, Debian | macOS, Windows, FreeBSD |
| The code | the same as Ubuntu's: no changes | an app of its own, in its own repository first |
| What you add | a package in `packaging/<name>/` | see [Windows and macOS](#windows-and-macos) |
| Builds in | Docker, like Ubuntu (AGENTS.md rule 3) | natively on that system |

A different desktop on Linux (KDE, Xfce, …) is not a new platform either.
Steward runs there. The few GNOME-only parts (the Shelf's key, the search
provider) do nothing on other desktops; making one work there is a
run-time check, never a separate build (rule 3 below).

## Where things go

```
crates/
  app/qml/              the screens (QML)
  app/src/              the app: Rust behind the screens
  core/src/             the engine: folders, plans, search
  core/src/ops/         the ONLY place that changes files (AGENTS.md rule 10)
  core/src/platform/    the jobs that differ per operating system
  indexer/              the background search index
  cli/                  the `steward` command
packaging/
  debian/               the .deb (Debian, Ubuntu, Mint, …)
  flatpak/              the Flatpak (the Snap is in snap/)
  macos/                the .app and .dmg (after the move)
  windows/              the installer (after the move)
  <name>/               add one folder per new package or system
docs/
  porting.md            this file
  adr/                  decisions, one file each
```

## Rules for every platform

1. **One codebase for Linux.** Never copy a file to make a version of it for
   one distribution or desktop.
2. **The screens stay shared.** Change a QML file only to hide something a
   platform cannot do yet, never to give one platform its own design.
3. **Hide what is missing; take nothing from the others** (AGENTS.md rule
   13). Where a platform lacks something (a job, an older Qt, a sandbox),
   check at run time and hide the feature or use a fallback there. Never
   remove or weaken it everywhere.
4. **Only `ops` changes files** (rule 10). The `ops` check fails anything
   else.
5. **Never run on a real home folder** (rule 4). A development build starts
   only in a home folder that contains `.steward-fixture`.
   Never remove or work around this check.
6. **Ubuntu stays green.** CI runs on Ubuntu, and every pull request must
   pass it. Test on your platform too, and say how in the pull request.
7. **Write tests with the code** (rule 5). Never weaken a test to make it
   pass (rule 7).
8. **One change per pull request**, with a task ID from
   `docs/PROGRESS.md` and a row in the phase file in `docs/progress/`
   saying what was done.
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

## Windows and macOS

They are built in a separate repository first,
[MSanan791/steward-desktop](https://github.com/MSanan791/steward-desktop):
Windows, then macOS. Once that app works and is tested, it moves in here with
its full history, into a folder of its own
([ADR 0029](adr/0029-windows-and-macos-move-in-later.md)):

```
crates/       the Linux app, as today
desktop/      the Windows and macOS app, built and tested by itself
shared/       parts both apps use, moved here one at a time
packaging/    the packages of every system
```

`desktop/` and `shared/` do not exist yet. So that the move stays possible:

- Keep the licence (GPL-3.0-or-later), and where possible the Rust and
  cxx-qt versions of `rust-toolchain.toml` and `Cargo.toml` here.
- A file copied from here keeps its notices, and names the file and the
  commit it came from.
- One module changes files, every feature comes with a test, and every text
  can be translated, as here.

Please open an issue here when you find a bug that can lose files, even if
you found it in the other app.

A BSD or another system that has GLib and D-Bus is closer to Linux: ask in
Discussions before you start.

## Getting set up

**Another Linux distribution:** the same as Ubuntu. Install Docker with
Compose and `make`, then follow `.github/CONTRIBUTING.md` (`make init`,
`make app`).

Questions go to [Discussions](https://github.com/m-umair-khan-dev/steward/discussions).
