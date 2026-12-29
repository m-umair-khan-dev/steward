<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Pivot

Pivot converts and transforms files on Linux: pictures, video, audio, PDF pages, archives and subtitles. Every conversion runs in a sandbox, and Pivot never overwrites a file. It is a separate program that Steward, other file managers and scripts can call. The plan is in [`../docs/tangerine-integration/`](../docs/tangerine-integration/README.md).

By Muhammad Umair Khan, the author of [Steward](https://github.com/m-umair-khan-dev/steward). GPL-3.0-or-later.

## Status: P1 to P5 are done; P6 (documents and PDF) has Merge PDFs, Split PDF, Organize Pages, PDF to text, Markdown, Word, OpenDocument, EPUB, HTML and SVG, Save as PDF/A, Recognize Text, documents through Pandoc and office files through LibreOffice, and a quality review on real documents (make quality). P5 (the tools) has Compress, Edit Metadata, Resize, Crop, Trim, Change Speed, Remove Sound, Save Frames, Split Video, Join Videos, Normalize Volume, Audio Channels, Bleep Audio, Audio Visualizer, Create PDF and Make Collage, and camera RAW pictures as input

Phases follow the roadmap in [`../docs/tangerine-integration/development-roadmap.md`](../docs/tangerine-integration/development-roadmap.md).

| Part | State |
|---|---|
| `pivot-core`: formats, sniffing, engine registry, sandbox, safe placement, jobs, the job queue | Done and tested |
| `pivot` command (`list`, `ops`, `run`, `engines`, `--json`) | Done and tested, installed with `make install` |
| Engines: ffmpeg, libvips, Poppler (`pdftoppm`), libarchive (`bsdtar`), subtitles (built in); for tools also Ghostscript (`gs`) and ExifTool | Done. An engine that is not installed is skipped, and its formats and tools are not offered. In the sandbox an engine sees its files under its own `/tmp`, which Ubuntu's AppArmor profile for Ghostscript allows |
| `pivot-app`: the window (drop or choose files), the wheel, the job list | Done (P2). Loads on the host's Qt |
| Pivot1 D-Bus service: `Run`, `RunFds`, `ShowWheel`, `OperationsFor`, `GetCapabilities`, `GetAppearance`, job objects | Done (P2), with 11 contract tests on a private bus |
| D-Bus activation, one instance per session, ends by itself when idle | Done (P2) |
| Desktop entry and file-manager entries (Files, Dolphin, Nemo; Thunar by hand) | Done (P2), installed with `make install` |
| `pivot-client`: the Rust crate other apps use | Done (P2), with 4 tests against a real Pivot |
| `Pivot.Ui`: the QML module an app embeds (wheel, job list, theme contract) | Done; Steward uses it in P3 |
| Inside Steward (P3): Convert… in the menu and palette, the wheel on Steward's drags (a "Convert…" pill), results through Steward's ops engine with Undo, Steward serves Pivot1, the wheel follows Steward's Appearance | Done on Steward's local `pivot-inside` branch, with 7 e2e scenarios |
| GNOME Shell drag wheel (P4): `shell/`, the drop wheel window and its private `Shell1` door | Code done, installed with `make shell-install`. The gesture needs a check on a real session (HUMAN) |
| Tools (P5): `tool:<name>` operations with their own options, checked once in the core for `pivot run --set`, D-Bus and the windows | Started. The frame is done: the tools wheel (with Pivot's own icons), one tool window for every tool (options, progress, Stop, results with sizes, errors), in Pivot's app (Use a Tool…) and in Steward (Tools…) |
| Compress (P5): pictures (JPEG, PNG, WebP, HEIC, AVIF) through vips, kept upright, colour profile kept; video (MP4, MOV, MKV, WebM) and sound (MP3, M4A, OGG, Opus) through FFmpeg, video optionally no taller than 1080p, 720p or 480p; PDF through Ghostscript | Done, with engine, command-line, D-Bus and Steward e2e tests |
| Edit Metadata (P5): the details inside pictures and videos (JPEG, PNG, WebP, HEIC, AVIF, TIFF, GIF, MP4, MOV, M4A) read, changed or removed one by one, or all at once (orientation and colour profile kept), through ExifTool; a searchable editor in the tool window; several files: remove all | Done, with engine and Steward e2e tests. PDF waits for P6 (qpdf); MP3, FLAC, OGG, WAV, MKV and WebM later through FFmpeg |
| Resize (P5): pictures by the longest side (presets or exact pixels), by width, by height or by a percentage, proportions kept, never larger unless asked, through vips | Done, with engine and Steward e2e tests |
| Crop (P5): a part of a picture or video, chosen with a box (free, original, square, 4:3, 3:2, 16:9) on the picture or a frame of the video, after turning and flipping; pictures through vips, videos (MP4, MOV, MKV, WebM) through FFmpeg with their sound copied; the box is fractions of the picture, so several files share it | Done, with engine and Steward e2e tests |
| Trim (P5): one stretch of a video (MP4, MOV, MKV, WebM) or recording (MP3, M4A, WAV, FLAC, OGG, Opus), to the frame, through FFmpeg; a timeline of frames or the waveform with two handles, exact Start and End to type; recordings can lose their silent ends | Done, with engine and Steward e2e tests |
| Change Speed (P5): a video at 0.25× to 4×, its sound keeping its pitch (atempo), silent videos too, named for the speed, through FFmpeg | Done, with engine and Steward e2e tests |
| Remove Sound (P5): a silent copy of a video, its pictures and subtitles copied without encoding again, through FFmpeg | Done, with engine and Steward e2e tests |
| Save Frames (P5): chosen frames of a video as full-size PNGs, picked on a scrubber that shows each frame; one is saved beside the video, several in a folder named for their times, through FFmpeg | Done, with engine and Steward e2e tests |
| Split Video (P5): split points on a scrubber (or equal clips), any part removed, the rest saved as separate clips in a folder or joined into one video, through FFmpeg | Done, with engine and Steward e2e tests |
| Join Videos (P5): two or more videos (MP4, MOV, MKV and WebM mixed) one after another in an order set in the window; the first sets the size and frame rate, the others fit inside it, silent ones get silence, through FFmpeg. Tools can now combine their files into one result | Done, with engine and Steward e2e tests |
| Normalize Volume (P5): recordings (MP3, M4A, WAV, FLAC, OGG, Opus) at a target loudness, loudness range and true peak (EBU R128, loudnorm), sample rate kept, through FFmpeg | Done, with engine and Steward e2e tests |
| Audio Channels (P5): a recording as mono (both sides mixed) or stereo (mono on both sides), with a volume for each side, sample rate kept, through FFmpeg | Done, with engine and Steward e2e tests |
| Bleep Audio (P5): parts of a recording marked on its waveform (drag across, or Add Bleep at the position) replaced by a 1 kHz tone, the rest untouched, through FFmpeg | Done, with engine and Steward e2e tests |
| Audio Visualizer (P5): a recording made into an MP4 that moves with it (waveform or spectrum bars), landscape, portrait or square, through FFmpeg | Done, with engine and Steward e2e tests |
| Create PDF (P5): pictures (JPEG, PNG, WebP, HEIC, AVIF, TIFF, GIF) as one PDF, a page each in an order set in the window, on A4, US Letter (turned to suit each picture) or each picture's own shape, with or without margins; vips makes upright JPEGs and Pivot writes the PDF itself | Done, with engine and Steward e2e tests |
| Make Collage (P5): pictures (JPEG, PNG, WebP, HEIC, AVIF, TIFF, GIF) in an even grid as one JPEG, in an order set in the window; each fills its square or is shown whole, with no, thin or wide gaps on white or black; vips does the work | Done, with engine and Steward e2e tests |
| Camera RAW input (P5): DNG, NEF, CR2, CR3, ARW, RAF, ORF, RW2 and other raw pictures convert to JPEG, PNG, TIFF, WebP, HEIC and AVIF; vips reads them itself where built with LibRaw, otherwise LibRaw's `dcraw_emu` (libraw-bin, which the deb recommends) decodes them first with the camera's white balance | Done, with engine and Steward e2e tests |
| Merge PDFs (P6): two or more PDFs as one, in an order set in the window; qpdf copies the pages unchanged | Done, with engine and Steward e2e tests |
| Redact (P7): parts of a picture painted over in one solid colour, drawn on the picture; the copy keeps no stored details. Blur is not offered | Done, with engine and Steward e2e tests |
| Redact a PDF (P7): parts drawn on its pages; each covered page is saved as a picture of itself, painted, the document is rebuilt without its details and bookmarks, and nothing is saved unless pdftotext finds no text left on those pages | Done, with engine and Steward e2e tests |
| Organize Pages (P6): a PDF's pages turned, reordered or removed in a grid of the pages; qpdf moves the pages unchanged | Done, with engine and Steward e2e tests |
| Split PDF (P6): a PDF cut into a PDF per page or every few pages, in a folder beside it; qpdf copies the pages unchanged | Done, with engine and Steward e2e tests |
| PDF to text (P6): a PDF's text as a UTF-8 text file, laid out as on the page, pages apart by form feeds; Poppler's pdftotext | Done, with engine and Steward e2e tests |
| PDF to SVG (P6): each page as an SVG drawing (one page: a file; several: a folder), by Poppler's pdftocairo | Done, with engine and Steward e2e tests |
| Save as PDF/A (P6): a PDF/A-2b copy for archives: Ghostscript embeds the fonts, turns colours to sRGB and names its bundled sRGB profile as the output intent | Done, with engine and Steward e2e tests; not yet checked by a PDF/A validator (veraPDF is not packaged for Ubuntu) |
| Documents (P6): Word (DOCX), OpenDocument (ODT), RTF, EPUB, Markdown and HTML convert to one another and to plain text, keeping headings, lists, tables, links and pictures where the target holds them; Pandoc (its own `--sandbox` where the build allows it, always inside Pivot's sandbox) | Done, with engine and Steward e2e tests |
| Office files (P6): Word (DOCX, DOC), OpenDocument, RTF, Excel (XLSX, XLS), ODS, CSV, TSV, PowerPoint (PPTX, PPT) and ODP to PDF and between formats of their kind, keeping layout; LibreOffice without a window, with its own profile for each run. CSV and TSV convert inside Pivot (RFC 4180 quoting, semicolon files read as such) | Done, with engine and Steward e2e tests (slides only by the unit test so far) |
| PDF to Markdown, Word, OpenDocument, EPUB and HTML (P6): Pivot's helper `pivot-pdf-markdown` reads the PDF with [pdf_oxide](https://crates.io/crates/pdf_oxide) (MIT or Apache-2.0) inside the sandbox and writes Markdown with its headings, lists, tables and links; Pandoc goes on from there. It is installed in `libexec/pivot` beside Pivot's programs. Without it, Pivot writes the Markdown itself from Poppler's `pdftohtml -xml` (headings from larger sizes, paragraphs from line gaps, lists, page numbers and running headers dropped, broken words joined); `PIVOT_PDF_MARKDOWN=builtin` chooses that. Text only; pictures are not carried over. Why pdf_oxide: [tests/quality/pdf-markdown.md](tests/quality/pdf-markdown.md) (`make pdf-markdown-review`) | Done, with unit, engine and Steward e2e tests; checked on the shared-mime-info specification and real papers and forms |
| Recognize Text (P6): the text in a scan, a photo of a page or a scanned PDF, read by Tesseract in any installed language, as a searchable PDF (the page as it looks, its text selectable) or as text; a PDF's pages are drawn at 300 dpi by Poppler first | Done, with engine and Steward e2e tests |
| GNOME Shell drag spike (P0) | Not written. It needs a real desktop session (HUMAN) |

## Using it

- **The app:** "Pivot" in the app grid, or `pivot-app [FILE…]`. Drop files on the window (or Choose Files…) and pick a format on the wheel. Arrow keys move round the wheel, Enter picks, Escape closes it. Use a Tool… opens the tools wheel for the files you choose; a tool's window shows its options, then the result and how much smaller it is. Started again with files, it hands them to the Pivot that is already open.
- **Tools from the command line:** `pivot ops FILE` lists the tools with their options; `pivot run compress --set level=strong photo.jpg` saves `photo (compressed).jpg` beside it. `pivot metadata photo.jpg` lists its details; `pivot run metadata --field XMP-dc:Title=Trip --remove-field GPS:GPSLatitude photo.jpg` saves `photo (edited).jpg`, and `--set remove_all=yes` saves `photo (no metadata).jpg`. `pivot run crop --set area=0.1,0.1,0.8,0.8 --set rotate=90 photo.jpg` saves `photo (cropped).jpg`; `pivot run trim --set span=0:05-0:12 film.mp4` saves `film (trimmed).mp4`.
- **From a file manager:** right-click › Scripts › Convert with Pivot in Files; Convert with Pivot in Dolphin and Nemo. Thunar keeps its actions in one file Pivot does not edit, so add [`data/integrations/thunar/uca-action.xml`](data/integrations/thunar/uca-action.xml) by hand.
- **From another program:** call the Pivot1 interface on `io.github.m_umair_khan_dev.pivot` ([`interfaces/io.github.m_umair_khan_dev.Pivot1.xml`](interfaces/io.github.m_umair_khan_dev.Pivot1.xml)), or use the `pivot-client` crate from Rust. Pivot starts on demand. A program that wants to run jobs without showing Pivot's window (`interactive: false`) is asked about once, in the window; the answers are kept in `~/.config/pivot/allowed-apps.json`.

  ```sh
  gdbus call --session --dest io.github.m_umair_khan_dev.pivot \
    --object-path /io/github/m_umair_khan_dev/pivot \
    --method io.github.m_umair_khan_dev.Pivot1.Run convert:image/jpeg "['file:///home/me/a.png']" "{}"
  ```

## What a conversion does

1. Reads the file's first bytes to find out what it really is. The name alone is not trusted.
2. Picks the first installed engine that can do the conversion (`pivot engines` lists them).
3. Runs the engine under bubblewrap: no network, no home folder, and only the input file and a work folder visible. `PIVOT_NO_SANDBOX=1` turns this off. Without bwrap, Pivot runs the engine directly and says so.
4. Moves the result next to the input under a free name (`clip (2).mp3`), with `renameat2(RENAME_NOREPLACE)`, then deletes the work folder, including after a failure or Ctrl+C.

Exit codes: 0 done, 1 failed, 2 wrong usage, 3 a file Pivot cannot read, 4 engine missing, 130 cancelled.

## Build, test, install

Everything runs in Docker, as in Steward. Nothing is installed on the host except the finished binary.

```sh
make test       # unit, command and engine tests; the engine tests run sandboxed, then again with the sandbox off
make dbus-test  # the Pivot1 contract (Python) and pivot-client (Rust) against a real pivot-app on a private bus
make lint       # rustfmt, clippy -D warnings, desktop-file-validate, shellcheck, pyflakes
make install    # optimised build into dist/; pivot, pivot-app, the desktop entry, D-Bus activation and
                # file-manager entries under ~/.local (PREFIX=… to change). No sudo.
make uninstall
```

`pivot-app` needs Qt 6 with Qt Quick and Qt Quick Dialogs (on Ubuntu: `qml6-module-qtquick`, `qml6-module-qtquick-dialogs`), which Steward already installs.

### Decisions made while building

- **Embedding through a theme object.** `Pivot.Ui` components take a `theme` object with the token names in `interfaces/appearance.schema.json`. An app that embeds Pivot passes its own (Steward will pass one made from its theme), instead of both apps sharing a component library first.
- **The UI crate must be linked by name.** With cxx-qt 0.10, an app that uses `Pivot.Ui` needs `extern crate pivot_ui;`, or the link fails on `cxx_qt_init_crate_pivot_ui`. This answers a [verify] item in the plan.
- **The app's binary is `pivot-app`**, beside the `pivot` command, until the name is decided (HUMAN).
- **The Job interface gained a `Result` property**, so a client that looks after `Finished` was sent can still read the result.
- **The build image is Steward's `steward-dev:26.10`** with the engines added, so Pivot builds with the same Rust and Qt as Steward.

The installed command uses the engines installed on the computer, so the formats it offers depend on them. For picture formats (HEIC, AVIF, WebP, TIFF), install `libvips-tools`, and `libraw-bin` for camera RAW pictures; ffmpeg alone does JPEG, PNG, WebP, TIFF and BMP.

## Screenshots

[`screenshots/`](screenshots/) shows the installed command on Ubuntu 26.10. See its README for how the pictures were made.
