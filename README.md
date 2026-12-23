<div align="center">
  <img src="data/icons/hicolor/scalable/apps/io.github.m_umair_khan_dev.steward.svg" width="112" alt="">
  <h1>Steward</h1>
  <p><strong>The file manager for Ubuntu that keeps your folders tidy.</strong><br>
  Sort a messy Downloads in one click, free up space safely, and undo anything.</p>
  <p>🌐 <a href="https://m-umair-khan-dev.github.io/steward/"><strong>m-umair-khan-dev.github.io/steward</strong></a></p>

  <p>
  <a href="LICENSE"><img alt="Licence: GPL-3.0-or-later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-77216f"></a>
  <a href="https://github.com/m-umair-khan-dev/steward/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/m-umair-khan-dev/steward?color=e95420&label=release"></a>
  <img alt="Ubuntu 24.04, 26.04, 26.10" src="https://img.shields.io/badge/Ubuntu-24.04%20%7C%2026.04%20%7C%2026.10-e95420?logo=ubuntu&logoColor=white">
  <img alt="Built with Rust and Qt 6" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Qt%206-f6a31b">
  <img alt="Languages: 6" src="https://img.shields.io/badge/languages-6-77216f">
  </p>
  <p>
  <a href="https://github.com/m-umair-khan-dev/steward/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/m-umair-khan-dev/steward?style=flat&logo=github&color=f6a31b"></a>
  <a href="https://github.com/m-umair-khan-dev/steward/discussions/categories/reviews"><img alt="Reviews" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fm-umair-khan-dev.github.io%2Fsteward%2Fbadge%2Frating.json"></a>
  <a href="https://buymeacoffee.com/umairkhandev"><img alt="Buy me a coffee" src="https://img.shields.io/badge/buy%20me%20a%20coffee-%E2%98%95-ffdd00?logo=buymeacoffee&logoColor=black"></a>
  <a href="https://www.patreon.com/StewardFileManager"><img alt="Support on Patreon" src="https://img.shields.io/badge/patreon-support%20monthly-77216f?logo=patreon&logoColor=white"></a>

  </p>
  <p>
    <a href="https://m-umair-khan-dev.github.io/steward/download/"><img alt="Download" src="https://img.shields.io/badge/%E2%AC%87%20Download-77216f?style=for-the-badge"></a>
    <a href="https://m-umair-khan-dev.github.io/steward/try/"><img alt="Try it in your browser" src="https://img.shields.io/badge/%E2%96%B6%20Try%20it%20in%20your%20browser-e95420?style=for-the-badge"></a>
    <a href="https://m-umair-khan-dev.github.io/steward/"><img alt="Website" src="https://img.shields.io/badge/%F0%9F%8C%90%20Website-f6a31b?style=for-the-badge"></a>
  </p>

  <p>
    <a href="#install"><strong>Install</strong></a> ·
    <a href="#features">Features</a> ·
    <a href="#new-in-16-off-until-you-turn-them-on">New in 1.6</a> ·
    <a href="#highlights">Highlights</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#build-from-source">Build from source</a> ·
    <a href="#contributing">Contribute</a>
  </p>
</div>

![Steward, the calm file manager for Ubuntu: tidy in one click, undo anything, no accounts and no telemetry](docs/screenshots/overview.png)

<div align="center">

**🧹 Tidy in one click** · **👀 The plan before anything moves** · **↩️ One Undo puts it back** · **🔒 No account, no ads, no tracking**

</div>

## Why Steward

Files pile up: downloads you meant to sort, caches nobody cleans, projects
spread over five folders. Steward looks after them the way a good steward
looks after a house. It knows where everything is, keeps things in order,
clears out what is not needed, and **always shows you the plan first**.
Nothing is deleted outright (it goes to the Trash), and one **Undo** puts
everything back.

Your files stay where they are. Nothing is uploaded and nothing is tracked.

## Install

> [!TIP]
> The [download page](https://m-umair-khan-dev.github.io/steward/download/)
> picks the right file for you, with the steps for your system.

<details open>
<summary><strong>Ubuntu 24.04 LTS, 26.04 LTS and 26.10</strong>: the <code>.deb</code></summary>

<br>

Download the `.deb` for your Ubuntu release from the
[latest release](https://github.com/m-umair-khan-dev/steward/releases/latest),
then install it with apt, which also fetches what it needs:

```sh
sudo apt install ./steward_*_amd64.deb
```

Check the download against `SHA256SUMS` on the same page if you like
(`sha256sum -c SHA256SUMS --ignore-missing`).

</details>

<details>
<summary><strong>Ubuntu 22.04</strong>: the snap</summary>

<br>

Download `steward_*_amd64.snap` from the
[latest release](https://github.com/m-umair-khan-dev/steward/releases/latest), then:

```sh
sudo snap install --dangerous ./steward_*_amd64.snap
for i in removable-media mount-observe system-observe hardware-observe upower-observe password-manager-service network-manager-observe; do sudo snap connect steward:$i; done
```

`--dangerous` is needed only because the file comes from GitHub rather than the
Snap Store, where Steward is in review. A snap installed by hand connects only
its basic permissions; the second line gives it drives, system information and
OneDrive. It doesn't update itself, so once the App Center has the same
version, switch with `sudo snap remove steward && sudo snap install steward`
(your settings stay).

</details>

<details>
<summary><strong>Arch Linux, CachyOS, EndeavourOS and Manjaro</strong>: the Arch package</summary>

<br>

Download `steward-file-manager-*-x86_64.pkg.tar.zst` from the
[latest release](https://github.com/m-umair-khan-dev/steward/releases/latest)
and install it with pacman, which also installs what it needs:

```sh
sudo pacman -U ./steward-file-manager-*-x86_64.pkg.tar.zst
```

Steward's Software Update offers each new version and installs it with pacman.

</details>

<details>
<summary><strong>Fedora, openSUSE, RHEL, Debian, Mint and other Linux</strong>: the Flatpak</summary>

<br>

Download `steward_*_x86_64.flatpak` from the
[latest release](https://github.com/m-umair-khan-dev/steward/releases/latest).
If your system doesn't have Flatpak yet, the
[download page](https://m-umair-khan-dev.github.io/steward/download/) has the
one command for your distribution. Then:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./steward_*_x86_64.flatpak
flatpak run io.github.m_umair_khan_dev.steward
```

There is no `.rpm`: on RPM-based systems the Flatpak is the way to install
Steward. A few features need the host and say so inside the sandbox.

</details>

| Channel | Status |
|---|---|
| **`.deb`** for 24.04, 26.04 and 26.10 | ✅ On the [Releases page](https://github.com/m-umair-khan-dev/steward/releases) |
| **Snap file** for 22.04 | ✅ On the [Releases page](https://github.com/m-umair-khan-dev/steward/releases) |
| **Arch package** for Arch Linux and CachyOS | ✅ On the [Releases page](https://github.com/m-umair-khan-dev/steward/releases) |
| **Flatpak file** for other Linux | ✅ On the [Releases page](https://github.com/m-umair-khan-dev/steward/releases) |
| **Snap Store** (Ubuntu App Center) | ⏳ In store review |
| **Flathub** | 🗓️ Planned |
| **apt repository** (signed, with updates) | 🗓️ Planned |

Or [build it from source](#build-from-source) and run it against a safe,
generated test home folder.

## Features

<table>
<tr>
<td width="50%" valign="top">

### 🔎 Find anything
- Find any file or folder by name as you type (`Ctrl+K`), and search inside
  documents, PDFs and code
- Folder sizes and item counts on every folder, worked out in the background
- Peek at a file with `Space`, without opening it
- **Command palette** (`Ctrl+P`): every command by name, with its shortcut
- **Look Inside** a zip or tar archive as if it were a folder, and open or
  extract just what you need

</td>
<td width="50%" valign="top">

### 🗂️ Browse your way
- **Tabs**: `Ctrl+T` opens one, `Ctrl+Tab` moves between them. Pin a tab to
  keep it, or move it to a window of its own
- Cards, a list whose columns fit their contents, or a **column view**
  (`Ctrl+3`) that shows each folder of the path side by side
- **Colour tags** on files and folders, with a dot in the sidebar that
  gathers everything of one colour. Tags never change the file
- **Recent** and **Starred** files a click away
- **Select Matching** (`*.pdf`, `report*`) and **Invert Selection**

</td>
</tr>
<tr>
<td valign="top">

### 🧹 Keep things in order
- **Tidy** sorts a messy folder (Downloads, Desktop) into neat kind folders,
  after showing you the plan
- **Workspaces** gather a project's folders and files from anywhere on one page
- **Dual pane**: two folders side by side, with copy and move across
- **Shelf**: a place to hold files while you work, a key press away
- Compress, Properties, New Document from your templates, and Delete
  Permanently when you really mean it

</td>
<td valign="top">

### 💾 Free up space, safely
- **Free Up Space** finds caches, old installers, duplicates and leftovers of
  removed apps, explains why each is safe to clear, and moves only what you
  tick to the Trash
- **Installed** lists what apt, Snap, Flatpak and the language tools installed
- **About This Computer**: battery health, storage and security at a glance

</td>
</tr>
<tr>
<td valign="top">

### 🛠️ For developers and writers
- Open any folder in your terminal or editor
- Markdown preview with an outline, and Bookmarks for links
- A command line (`open`, `add-link`, `free-up-space`, …) and every shortcut
  can be changed
- **Open as Administrator** for system folders and files, after your password

</td>
<td valign="top">

### 🟠 At home on Ubuntu
- Follows Ubuntu's light or dark style and its accent colour, or uses its own
- Results in Activities search, a tray icon, and start at login if you want
- Works with Files (Nautilus): drag and drop and copy and paste both ways
- In English, German, Spanish, French, Japanese and Simplified Chinese

</td>
</tr>
<tr>
<td colspan="2" valign="top">

### 🎨 Yours to shape
- **Tips**: a short animated lesson for each feature, with a button to try it
- Turn off what you don't use (Workspaces, Bookmarks, Colour tags, Cloud,
  Free Up Space, Installed, AI Agents and more) and it leaves the sidebar.
  Nothing is deleted

</td>
</tr>
</table>

## New in 1.6: off until you turn them on

Three optional features, each off by default. Turn them on in
**Preferences › Optional**.

| Feature | What it does |
|---|---|
| 🕰️ **Previous versions** | A file's earlier copies from your disk's snapshots (Snapper or Timeshift on btrfs). **Open** one read-only, or **Restore** it: the current file goes to the Trash first, and one Undo reverses both. Steward never makes or deletes a snapshot. |
| 💬 **Plain-language search** | Type *pdf from last week bigger than 1 MB* and it becomes filters for kind, date and size, in all six languages. The search box shows what it understood. |
| 🤖 **AI assistant gate** | An AI assistant reaches your files only through `steward mcp`, and only the folders you add, read-only unless you tick *May change*. Every change waits in Steward's window for your **Approve**, nothing is deleted permanently, and secret files (`.ssh`, keyrings, `.env`, keys) stay hidden. An Activity page lists every request. |

More on the [AI features page](https://m-umair-khan-dev.github.io/steward/ai/).

## Highlights

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/tidy-demo-dark.gif">
    <img alt="Steward tidying a messy Downloads: the plan first, sorted in one click, and Ctrl+Z puts everything back" src="docs/screenshots/tidy-demo-light.gif" width="900">
  </picture>
  <br><sub>Tidy in action, in the real app: the plan first, sorted in one click, and Ctrl+Z puts everything back.</sub>
</p>

| | |
|---|---|
| ![A tidy Downloads in one click: the plan first, Undo with Ctrl+Z](docs/screenshots/tidy.png) | ![Tabs, the column view and the command palette](docs/screenshots/power.png) |
| **Tidy**: see the plan, then sort in one click | **Pinned tabs, a column view** and every command with Ctrl+P |
| ![Colour tags on files, and a zip archive opened like a folder](docs/screenshots/organise.png) | ![Free Up Space: every suggestion says why it is safe](docs/screenshots/free-up-space.png) |
| **Colour tags and Look Inside**: tag anything, browse archives | **Free Up Space**: gigabytes back, safely |
| ![Aqua Splash, the colour of the year 2027, with six palettes](docs/screenshots/aqua-splash.png) | ![Everything in one calm app](docs/screenshots/everything.png) |
| **Aqua Splash**: the colour of 2027, six palettes, free | **And more**: search, two panes, Workspaces, OneDrive |

## Screenshots

In your style, light or dark (this one follows GitHub's theme):

![Steward showing a folder as cards, in the dark style](docs/screenshots/folder-dark.png#gh-dark-mode-only)
![Steward showing a folder as cards, in the light style](docs/screenshots/folder-light.png#gh-light-mode-only)

<details>
<summary><strong>More screenshots</strong>: Tidy, the command palette, columns, tabs, tags, archives, search, dual pane, Free Up Space and Installed</summary>

<br>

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

</details>

## Build from source

You need only **Docker (with Compose) and `make`**. No Rust, Qt or other
toolchain goes on your machine.

```sh
make init     # build the images and the fake home folder the app runs against
make app      # run the app
make check    # lint, unit tests and every end-to-end test
make deb      # build the .deb into dist/
make flatpak  # build the Flatpak bundle into dist/flatpak/
make arch-test  # build the Arch package in a clean Arch Linux and test it (dist/arch/)
```

> [!NOTE]
> The development build always runs against a generated fake home folder,
> never your real files. With Docker Engine the window opens on your desktop.
> With Docker Desktop it is shown in your browser at <http://127.0.0.1:8085>.

How it is built, phase by phase: [DESIGN.md](DESIGN.md). Where it is up to:
[docs/PROGRESS.md](docs/PROGRESS.md). Architecture decisions: [docs/adr/](docs/adr/).

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](.github/CONTRIBUTING.md) first: every change goes through a branch
and a pull request, comes with its test, and is merged after review.

**Translations:** the messages are in [po/](po/). Corrections to the five
translated languages are especially welcome, since they are first drafts.

Please follow the [Code of Conduct](.github/CODE_OF_CONDUCT.md). Security issues: see
[SECURITY.md](.github/SECURITY.md).

## Reviews and support

<table>
<tr>
<td valign="top">

**⭐ Used Steward for a while?**
[Write a review](https://github.com/m-umair-khan-dev/steward/discussions/new?category=reviews).
It takes a minute, and it appears on the [website](https://m-umair-khan-dev.github.io/steward/#reviews)
with the others. A ⭐ on this repository helps other people find Steward too.

**☕ Saved you time?** Steward is free, with no ads, no account and no
tracking, and one developer builds and tests it on three Ubuntu releases. A
[coffee](https://buymeacoffee.com/umairkhandev) pays for the evenings that go
into fixes, testing and new features. Rather help a little every month?
[Support Steward on Patreon](https://www.patreon.com/StewardFileManager).

<a href="https://buymeacoffee.com/umairkhandev"><img alt="Buy me a coffee" src="https://img.shields.io/badge/%E2%98%95%20Buy%20me%20a%20coffee-ffdd00?style=for-the-badge&logo=buymeacoffee&logoColor=black"></a>
<a href="https://www.patreon.com/StewardFileManager"><img alt="Support monthly on Patreon" src="https://img.shields.io/badge/%E2%99%A5%20Support%20monthly%20on%20Patreon-77216f?style=for-the-badge&logo=patreon&logoColor=white"></a>

</td>
<td width="180" align="center" valign="top">

<a href="https://buymeacoffee.com/umairkhandev"><img alt="QR code for Buy me a coffee: scan with your phone" src="site/public/coffee-qr.png" width="160"></a><br>
<sub>Scan with your phone</sub>

</td>
</tr>
</table>

## Licence

Steward is free software under the [GNU GPL, version 3 or later](LICENSE).
Copyright © 2026 [Muhammad Umair Khan](https://github.com/m-umair-khan-dev), who created it; see [AUTHORS](AUTHORS) and [NOTICE](NOTICE).

Forks and redistributions keep these notices and credit the original project, as the GPL asks: *"Based on [Steward](https://github.com/m-umair-khan-dev/steward) by Muhammad Umair Khan."*

<div align="center">
  <br>
  <img src="data/icons/hicolor/scalable/apps/io.github.m_umair_khan_dev.steward.svg" width="40" alt=""><br>
  <sub>Made for Ubuntu, with care ·
  <a href="https://m-umair-khan-dev.github.io/steward/">Website</a> ·
  <a href="https://m-umair-khan-dev.github.io/steward/docs/">Guide</a> ·
  <a href="https://m-umair-khan-dev.github.io/steward/changelog/">What's new</a></sub>
</div>
