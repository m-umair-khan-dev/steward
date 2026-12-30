<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

<div align="center">

<img src="data/icons/hicolor/128x128@2/apps/io.github.m_umair_khan_dev.pivot.png" width="128" height="128" alt="Pivot's icon: a page that turns on a pin and becomes another">

# Pivot

**Convert and edit any file on Linux in two clicks. Nothing leaves your computer.**

Pictures, video, sound, documents and PDFs: pick a file, pick a format, done.

[![CI](https://github.com/m-umair-khan-dev/pivot/actions/workflows/ci.yml/badge.svg)](https://github.com/m-umair-khan-dev/pivot/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/m-umair-khan-dev/pivot?label=download)](https://github.com/m-umair-khan-dev/pivot/releases/latest)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

[**Download**](#install) · [What it does](#what-it-does) · [With Steward](#with-steward) · [For developers](#for-developers)

<img src="docs/screenshots/wheel-light.png" width="820" alt="The format wheel open over a photo: PNG, WebP, TIFF and BMP around the file, WebP chosen">

</div>

## Why Pivot

- **Two clicks, no menus to dig through.** Select a file and a wheel of the formats it can become opens around it. Choose one and the new file appears next to the old one.
- **Private.** Everything runs on your computer. No uploads, no account, no web service reading your files.
- **Safe.** Your original is never changed or overwritten. Each conversion runs in a sandbox that cannot see your home folder or the network.
- **One tool instead of ten.** The proven engines Linux already has (FFmpeg, libvips, Poppler, Ghostscript, Pandoc, LibreOffice, Tesseract, ExifTool) behind one simple window.

## What it does

| | |
|---|---|
| **Convert** | Pictures (JPEG, PNG, WebP, HEIC, AVIF, TIFF, GIF, camera RAW), video (MP4, MOV, MKV, WebM, GIF), sound (MP3, M4A, FLAC, OGG, Opus, WAV), documents (Word, OpenDocument, EPUB, Markdown, HTML, RTF), office files and spreadsheets, archives and subtitles |
| **PDF** | Merge, split, organize pages, PDF to pictures, text, Markdown (headings and tables kept), Word or EPUB, archive-ready PDF/A, recognize text in scans, compress |
| **Pictures** | Compress, resize, crop, edit or remove hidden details (location, camera), make a collage |
| **Video and sound** | Trim, split, join, change speed, remove sound, save frames, even out the volume, bleep a word, mono and stereo |

<table>
<tr>
<td><img src="docs/screenshots/tool-light.png" alt="Compress: holiday.jpg went from 53 kB to 25 kB, 53% smaller"></td>
<td><img src="docs/screenshots/trim-light.png" alt="Trim: a video's frames with two handles, 1.5 seconds selected"></td>
</tr>
<tr>
<td align="center">Compress: half the size, same picture</td>
<td align="center">Trim to the frame on a strip of the video</td>
</tr>
</table>

## Install

**Ubuntu 26.10:** download the `.deb` from the [latest release](https://github.com/m-umair-khan-dev/pivot/releases/latest) and open it, or:

```sh
sudo apt install ./pivot_*_amd64.deb
```

apt also installs the programs Pivot converts with. If you leave some out, Pivot simply offers fewer formats.

**Steward users:** turn Pivot on in Steward's *Preferences › Extensions*. Steward installs it for you from this page, after checking it.

Ubuntu 24.04 and 26.04, Flatpak and Snap packages are planned. Until then you can [build from source](#for-developers).

## How to use it

- **From your file manager:** right-click files, then *Convert with Pivot* (Files, Dolphin and Nemo).
- **From the Pivot window:** drop files on it, or choose them.
- **From the terminal:** `pivot ops photo.heic` lists what a file can become, `pivot run convert:image/jpeg photo.heic` makes `photo.jpg` beside it, and `pivot run tool:compress *.png` makes smaller copies. `--json` makes the output easy to script.
- **From another app:** Pivot offers a D-Bus service (`Pivot1`), so any program can ask it to convert files. See [`interfaces/`](interfaces/).

## With Steward

[Steward](https://github.com/m-umair-khan-dev/steward), a file manager for GNOME by the same author, uses Pivot as an extension. Turn it on and *Convert…* appears in Steward's menus, the wheel opens while you drag files, and *Undo* takes back any conversion. Inside Steward, Pivot wears Steward's colours.

## Privacy and safety

- Pivot makes no network connections.
- Each engine runs inside [bubblewrap](https://github.com/containers/bubblewrap): it sees only the file it converts, through read-only access, and the folder it writes to. It has no network and no view of your home folder.
- Results are written beside the original under a new name. Pivot never overwrites a file, and moving an original to the Trash only happens if you ask for it.
- A sandboxed app (Flatpak or Snap) has to be allowed once before it can use Pivot without showing its window.

## For developers

Everything builds and runs in Docker, so you need nothing else on your computer:

```sh
make image      # the build image: Ubuntu, Rust, Qt 6 and the engines
make test       # unit and engine tests, with the sandbox on and off
make dbus-test  # the Pivot1 D-Bus contract against a real Pivot
make deb        # the .deb, into dist/
make install    # install for you in ~/.local (make uninstall removes it)
```

Pivot is written in Rust with a Qt Quick interface (cxx-qt). Its parts are in [`crates/`](crates/): `pivot-core` (formats, engines, sandbox, jobs), `pivot-cli`, `pivot-app`, `pivot-ui` (the screens, also installed as the QML module `Pivot.Screens` for other apps), `pivot-client` (a Rust client for `Pivot1`) and `pivot-pdf-markdown`.

Releases: push a tag `vX.Y.Z` that matches `Cargo.toml`, and the [release workflow](.github/workflows/release.yml) tests, builds the `.deb` and publishes it with `SHA256SUMS`.

What is done and what is next: [docs/STATUS.md](docs/STATUS.md).

## Licence

Pivot is free software under the [GNU General Public License, version 3 or later](LICENSE). Made by [Muhammad Umair Khan](https://github.com/m-umair-khan-dev). If you build on it, please keep the [NOTICE](NOTICE).
