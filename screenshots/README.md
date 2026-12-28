<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Pivot screenshots

The installed `pivot` command (P1 has no window yet), run on Ubuntu 26.10 on 2026-12-27 with the computer's own engines and bubblewrap. Each command's real output was saved and drawn as a terminal window with headless Chrome at 2×. The only edit is that the long scratch folder path is shortened to `…/pivot-try`. libvips is not installed on that computer, so its formats are missing from `9-list.png`.

| File | Command |
|---|---|
| `1-engines.png` | `pivot engines`: engines found and the sandbox in use |
| `2-ops.png` | `pivot ops clip.mp4`: what fits a video |
| `3-run.png` | `pivot run convert:audio/mpeg clip.mp4` |
| `4-json.png` | The same with `--json` (`pivot.result/1`) |
| `5-again.png` | The run again: a free name, `clip (2).mp3`, never an overwrite |
| `6-subs.png` | SRT to WebVTT, done in Pivot itself |
| `7-unsupported.png` | A file Pivot cannot read: exit code 3 |
| `8-usage.png` | Wrong usage: help, exit code 2 |
| `9-list.png` | `pivot list`: every type and target on this computer |
