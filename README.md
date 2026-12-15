<div align="center">
  <img src="data/icons/hicolor/scalable/apps/io.github.m_umair_khan_dev.steward.svg" width="96" alt="">
  <h1>Steward</h1>
  <p><strong>The file manager for Ubuntu that keeps your folders tidy.</strong><br>
  Sort a messy Downloads in one click, free up space safely, and undo anything.</p>

  <a href="LICENSE"><img alt="Licence: GPL-3.0-or-later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-77216f"></a>
  <img alt="Ubuntu 24.04, 26.04, 26.10" src="https://img.shields.io/badge/Ubuntu-24.04%20%7C%2026.04%20%7C%2026.10-e95420?logo=ubuntu&logoColor=white">
  <img alt="Built with Rust and Qt 6" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Qt%206-f6a31b">
  <img alt="Languages: 5" src="https://img.shields.io/badge/languages-5-77216f">
  <br>
  <a href="https://github.com/m-umair-khan-dev/steward/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/m-umair-khan-dev/steward?style=flat&logo=github&color=f6a31b"></a>
  <a href="https://github.com/m-umair-khan-dev/steward/discussions/categories/reviews"><img alt="Reviews" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fm-umair-khan-dev.github.io%2Fsteward%2Fbadge%2Frating.json"></a>
  <a href="https://buymeacoffee.com/umairkhandev"><img alt="Buy me a coffee" src="https://img.shields.io/badge/buy%20me%20a%20coffee-%E2%98%95-ffdd00?logo=buymeacoffee&logoColor=black"></a>

  <p>
    <a href="#install"><strong>Install</strong></a> ·
    <a href="#features">Features</a> ·
    <a href="#highlights">Highlights</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#build-from-source">Build from source</a> ·
    <a href="#contributing">Contribute</a>
  </p>
</div>

![Steward, the calm file manager for Ubuntu: tidy in one click, undo anything, no accounts and no telemetry](docs/screenshots/overview.png)

> [!NOTE]
> Steward is released: .deb packages for Ubuntu 24.04, 26.04 and 26.10 are on the
> [Releases page](https://github.com/m-umair-khan-dev/steward/releases). The snap
> for Ubuntu App Center is in store review.

## Why Steward

Files pile up: downloads you meant to sort, caches nobody cleans, projects
spread over five folders. Steward looks after them the way a good steward
looks after a house. It knows where everything is, keeps things in order,
clears out what is not needed, and **always shows you the plan first**.
Nothing is deleted outright (it goes to the Trash), and one **Undo** puts
everything back.

Your files stay where they are. Nothing is uploaded and nothing is tracked.

## Features

**Find anything**
- Find any file or folder by name as you type (`Ctrl+K`), and search inside
  documents, PDFs and code
- Folder sizes and item counts on every folder, worked out in the background
- Peek at a file with `Space`, without opening it
- **Command palette** (`Ctrl+P`): every command by name, with its shortcut
- **Look Inside** a zip or tar archive as if it were a folder, and open or
  extract just what you need

**Browse your way**
- **Tabs**: `Ctrl+T` opens one, `Ctrl+Tab` moves between them. Pin a tab to
  keep it, or move it to a window of its own
- Cards, a list whose columns fit their contents, or a **column view**
  (`Ctrl+3`) that shows each folder of the path side by side
- **Colour tags** on files and folders, with a dot in the sidebar that
  gathers everything of one colour. Tags never change the file
- **Recent** and **Starred** files a click away
- **Select Matching** (`*.pdf`, `report*`) and **Invert Selection**

**Keep things in order**
- **Tidy** sorts a messy folder (Downloads, Desktop) into neat kind folders,
  after showing you the plan
- **Workspaces** gather a project's folders and files from anywhere on one page
- **Dual pane**: two folders side by side, with copy and move across
- **Shelf**: a place to hold files while you work, a key press away
- Compress, Properties, New Document from your templates, and Delete
  Permanently when you really mean it

**Free up space, safely**
- **Free Up Space** finds caches, old installers, duplicates and leftovers of
  removed apps, explains why each is safe to clear, and moves only what you
  tick to the Trash
- **Installed** lists what apt, Snap, Flatpak and the language tools installed
- **About This Computer**: battery health, storage and security at a glance

**For developers and writers**
- Open any folder in your terminal or editor
- Markdown preview with an outline, and Bookmarks for links
- A command line (`open`, `add-link`, `free-up-space`, …) and every shortcut
  can be changed
- **Open as Administrator** for system folders and files, after your password

**At home on Ubuntu**
- Follows Ubuntu's light or dark style and its accent colour, or uses its own
- Results in Activities search, a tray icon, and start at login if you want
- Works with Files (Nautilus): drag and drop and copy and paste both ways
- In English, German, Spanish, French, Japanese and Simplified Chinese

**Yours to shape**
- **Tips**: a short animated lesson for each feature, with a button to try it
- Turn off what you don't use (Workspaces, Bookmarks, Colour tags, Cloud,
  Free Up Space, Installed, AI Agents and more) and it leaves the sidebar.
  Nothing is deleted

## Highlights

| | |
|---|---|
| ![A tidy Downloads in one click: the plan first, Undo with Ctrl+Z](docs/screenshots/tidy.png) | ![Tabs, the column view and the command palette](docs/screenshots/power.png) |
| **Tidy**: see the plan, then sort in one click | **New in 1.5**: pinned tabs, a column view and every command with Ctrl+P |
| ![Colour tags on files, and a zip archive opened like a folder](docs/screenshots/organise.png) | ![Free Up Space: every suggestion says why it is safe](docs/screenshots/free-up-space.png) |
| **Colour tags and Look Inside**: tag anything, browse archives | **Free Up Space**: gigabytes back, safely |
| ![Aqua Splash, the colour of the year 2027, with six palettes](docs/screenshots/aqua-splash.png) | ![Everything in one calm app](docs/screenshots/everything.png) |
| **Aqua Splash**: the colour of 2027, six palettes, free | **And more**: search, two panes, Workspaces, OneDrive |

## Screenshots

In your style, light or dark (this one follows GitHub's theme):

![Steward showing a folder as cards, in the dark style](docs/screenshots/folder-dark.png#gh-dark-mode-only)
![Steward showing a folder as cards, in the light style](docs/screenshots/folder-light.png#gh-light-mode-only)

| | |
|---|---|
| ![Tidy shows the plan before anything moves](docs/screenshots/tidy-light.png) | ![The command palette, narrowed to the commands that match](docs/screenshots/palette-light.png) |
| **Tidy**: see the plan, then sort in one click | **Command palette**: every command by name, with Ctrl+P |
| ![The column view, with the folders above as columns](docs/screenshots/columns-light.png) | ![Three tabs, the first one pinned](docs/screenshots/tabs-light.png) |
| **Column view**: walk the tree with the arrow keys, Ctrl+3 | **Tabs**: pin the folders you always need |
| ![Files with colour tags, and the tags in the sidebar](docs/screenshots/tags-light.png) | ![A zip archive opened like a folder](docs/screenshots/archive-light.png) |
| **Colour tags**: seven colours, gathered in the sidebar | **Look Inside**: open one file or extract the lot |
| ![Search with Ctrl+K](docs/screenshots/search-light.png) | ![Two folders side by side](docs/screenshots/dual-pane-light.png) |
| **Search**: find anything as you type, with Ctrl+K | **Dual pane**: copy and move across |
| ![Free Up Space](docs/screenshots/free-up-space-light.png) | ![Installed apps](docs/screenshots/installed-light.png) |
| **Free Up Space**: see why before anything goes | **Installed**: apt, Snap, Flatpak and more |

Every image here is made by `make shots` (the captures, on the generated test
home) and `make store-images` (the framed Highlights, from `site/store/`).

## Install

Steward supports **Ubuntu 24.04 LTS, 26.04 LTS and 26.10**.

Download the `.deb` for your Ubuntu release from the
[latest release](https://github.com/m-umair-khan-dev/steward/releases/latest),
then install it with apt, which also fetches what it needs:

```sh
sudo apt install ./steward_*_amd64.deb
```

Check the download against `SHA256SUMS` on the same page if you like
(`sha256sum -c SHA256SUMS --ignore-missing`).

| Channel | Status |
|---|---|
| **`.deb`** for 24.04, 26.04 and 26.10 | On the [Releases page](https://github.com/m-umair-khan-dev/steward/releases) |
| **Snap** (Ubuntu App Center) | In store review |
| **apt repository** (signed, with updates) | Planned |
| **Flatpak** | Planned for Flathub. Some features need the host and say so inside the sandbox |

Or [build it from source](#build-from-source) and run it against a safe,
generated test home folder.

## Build from source

You need only **Docker (with Compose) and `make`**. No Rust, Qt or other
toolchain goes on your machine.

```sh
make init     # build the images and the fake home folder the app runs against
make app      # run the app
make check    # lint, unit tests and every end-to-end test
make deb      # build the .deb into dist/
make flatpak  # build the Flatpak bundle into dist/flatpak/
```

The development build always runs against a generated fake home folder,
never your real files. With Docker Engine the window opens on your desktop.
With Docker Desktop it is shown in your browser at <http://127.0.0.1:8085>.

How it is built, phase by phase: [DESIGN.md](DESIGN.md). Where it is up to:
[docs/PROGRESS.md](docs/PROGRESS.md). Architecture decisions: [docs/adr/](docs/adr/).

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first: every change comes with its test,
and `make check` must stay green.

**Translations:** the messages are in [po/](po/). Corrections to the five
existing languages are especially welcome, since they are first drafts.

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Security issues: see
[SECURITY.md](SECURITY.md).

## Reviews and support

Used Steward for a while? [Write a review](https://github.com/m-umair-khan-dev/steward/discussions/new?category=reviews).
It takes a minute, and it appears on the [website](https://m-umair-khan-dev.github.io/steward/#reviews)
with the others. A ⭐ on this repository helps other people find Steward too.

Steward is free, with no ads, no account and no tracking, and one developer builds and tests it on three
Ubuntu releases. If it saved you time, you can
[buy me a coffee](https://buymeacoffee.com/umairkhandev). It pays for the evenings that go into fixes,
testing and new features.

<a href="https://buymeacoffee.com/umairkhandev"><img alt="Buy me a coffee" src="https://img.shields.io/badge/%E2%98%95%20Buy%20me%20a%20coffee-ffdd00?style=for-the-badge&logo=buymeacoffee&logoColor=black"></a>

<a href="https://buymeacoffee.com/umairkhandev"><img alt="QR code for Buy me a coffee: scan with your phone" src="site/public/coffee-qr.png" width="160"></a>

## Licence

Steward is free software under the [GNU GPL, version 3 or later](LICENSE).
