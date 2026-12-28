<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Pivot

Pivot converts and transforms files on Linux: pictures, video, audio, PDF pages, archives and subtitles. Every conversion runs in a sandbox, and Pivot never overwrites a file. It is a separate program that Steward, other file managers and scripts can call. The plan is in [`../docs/tangerine-integration/`](../docs/tangerine-integration/README.md).

By Muhammad Umair Khan, the author of [Steward](https://github.com/m-umair-khan-dev/steward). GPL-3.0-or-later.

## Status: phase P1 is done (the core and the command)

| Part | State |
|---|---|
| `pivot-core`: formats, sniffing, engine registry, sandbox, safe placement, jobs | Done and tested |
| `pivot` command (`list`, `ops`, `run`, `engines`, `--json`) | Done and tested, installed with `make install` |
| Engines: ffmpeg, libvips, Poppler (`pdftoppm`), libarchive (`bsdtar`), subtitles (built in) | Done. An engine that is not installed is skipped, and its formats are not offered |
| Published interfaces: D-Bus XML, JSON schemas, Rust client sketch | Written, in [`interfaces/`](interfaces/) |
| The Pivot window and wheel (P2), D-Bus service (P3), Steward menu (P4), GNOME Shell drag (P5) | Not started |
| GNOME Shell drag spike (P0) | Not written. It needs a real desktop session (HUMAN) |

## What a conversion does

1. Reads the file's first bytes to find out what it really is. The name alone is not trusted.
2. Picks the first installed engine that can do the conversion (`pivot engines` lists them).
3. Runs the engine under bubblewrap: no network, no home folder, and only the input file and a work folder visible. `PIVOT_NO_SANDBOX=1` turns this off. Without bwrap, Pivot runs the engine directly and says so.
4. Moves the result next to the input under a free name (`clip (2).mp3`), with `renameat2(RENAME_NOREPLACE)`, then deletes the work folder, including after a failure or Ctrl+C.

Exit codes: 0 done, 1 failed, 2 wrong usage, 3 a file Pivot cannot read, 4 engine missing, 130 cancelled.

## Build, test, install

Everything runs in Docker, as in Steward. Nothing is installed on the host except the finished binary.

```sh
make test       # 31 unit, 5 command and 10 engine tests; the engine tests run sandboxed, then again with the sandbox off
make lint       # rustfmt and clippy -D warnings
make install    # optimised build into dist/, copied to ~/.local/bin/pivot (PREFIX=… to change)
make uninstall
```

The installed command uses the engines installed on the computer, so the formats it offers depend on them. For picture formats (HEIC, AVIF, WebP, TIFF), install `libvips-tools`; ffmpeg alone does JPEG, PNG, WebP, TIFF and BMP.

## Screenshots

[`screenshots/`](screenshots/) shows the installed command on Ubuntu 26.10. See its README for how the pictures were made.
