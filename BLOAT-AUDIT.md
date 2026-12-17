# Bloat audit: Steward 1.8.0

Date: 2026-12-17. Code audited: `main` at `a761700` (Steward 1.8.0).

Tools: `cargo-bloat` on release builds, `cargo tree`, `readelf`/`nm`/`size`, and the
published 1.8.0 packages unpacked. Everything ran in the project's Docker images.

## Summary

| # | Finding | Size | Action |
|---|---|---|---|
| 1 | **The Flatpak carries Qt WebEngine, a web browser engine Steward never uses** | 82 MB download (1.7.0: 10 MB), 280 MB installed | **Fixed in PR #82** (in 1.9.0): 14 MB, 49 MB installed |
| 2 | The Git library (gix) is used only for the path bar's Git chip | 163 of 318 libraries in `steward-core`; about 1 MB of code | Keep for now; options below |
| 3 | Three public functions nothing calls | a few KB | Remove |
| 4 | One icon nothing uses (`menu.svg`) | < 1 KB | Remove |
| 5 | Five obsolete translations in each language file | small | Drop with `msgattrib --no-obsolete` |
| 6 | The release build isn't tuned for size | possibly 10–20% of the program | Measure first |

Everything else checked is in proportion: all 40 direct dependencies are used, there are
no unused QML files, every screenshot in the repository is linked from somewhere, and the
.deb is 9.4 MB.

## 1. The Flatpak: Qt WebEngine left in

| Release | Flatpak download | Installed |
|---|---|---|
| 1.7.0 | 10.1 MB | — |
| 1.8.0 | **82 MB** | **280 MB** |

1.8.0 builds on Flathub's Qt WebEngine base app, because Qt PDF (the PDF preview) ships
with it (P14-T15). The browser engine was meant to be removed in the manifest's
`cleanup-commands`. They removed `/app/lib/libQt6WebEngine*`, but the base app keeps its
libraries in `/app/lib/x86_64-linux-gnu/`, so nothing was removed.

Largest files in the installed 1.8.0 Flatpak:

| Size | File | Needed? |
|---|---|---|
| 200 MB | `libQt6WebEngineCore.so` | No |
| 26 MB | `bin/steward` | Yes |
| 19 MB | `libexec/webenginedriver` (WebEngine's test driver) | No |
| 5.3 MB | `bin/steward-cloud` | Yes |
| 4.3 MB | `libpoppler.so` (for `pdftotext`, used by search inside files) | Yes |
| 4.0 MB | `libQt6Pdf.so` | Yes |
| 3.5 MB | `libexec/gn` (a build tool) | No |
| 3.0 MB | `qtwebengine_dictionaries/` (spelling) | No |
| 2.7 MB | `include/` (headers) | No |

`readelf` on the bundle shows `libQt6Pdf` needs only Qt Core, Gui and Network, so WebEngine
can go. **PR #82** removes it from both library folders, with the other files marked "No".

**Result** (shipped in 1.9.0): the bundle is **14 MB** to download and **49 MB** installed.
Every library the programs and Qt modules need is present, and the app starts and loads all
its QML on the KDE runtime. The sandboxed smoke test couldn't run on the new VM: Ubuntu's
`kernel.apparmor_restrict_unprivileged_userns=1` stops bwrap, and 1.8.0's published bundle
fails the same way there.

## 2. What's inside the programs (cargo-bloat)

The 26.10 .deb is 9.4 MB to download and 39 MB installed. Release builds, stripped:

| Program | File | Code | Largest parts of the code |
|---|---|---|---|
| `steward` | 27 MB | 14.5 MB | Qt bridge and C code 4.6 MB, Rust std 1.6 MB, `steward_core` 1.1 MB, the app 0.75 MB, cxx-qt 0.6 MB, gix 0.55 MB (about 1 MB with its parts), rustls 0.5 MB, regex 0.65 MB |
| `steward-cloud` | 5.3 MB | 4.4 MB | rustls + ring (TLS) 0.8 MB, the cloud code 0.5 MB, ureq 0.25 MB |
| `steward-indexer` | 2.5 MB | 2.4 MB | std 0.37 MB, SQLite 0.11 MB, `steward_core` 0.14 MB |
| `steward-update-helper` | 2.7 MB | — | TLS and HTTP for the download |

The rest of `steward`'s file is data (5.2 MB), mostly the compiled QML (Preferences 195 KB,
Tips 199 KB, Main 113 KB…), the syntax-highlighting tables (about 0.8 MB) and icons
(0.27 MB). Plus unwinding and relocation tables (6 MB).

**Note:** `steward-indexer` and `steward-cli` depend on all of `steward-core`, but the linker
drops what they don't use (the indexer has only 139 KB of `steward_core`). Splitting
`steward-core` into optional features would speed up builds, not shrink these programs.

The biggest single functions are the JSON builders for the QML pages (`tools_json` 51 KB,
`about_json` 34 KB, `prefs_json` 26 KB). That's what `serde_json::json!` generates, which
is normal.

## 3. Dependencies

- `steward` builds 348 libraries, and `steward-core` 318.
- All 40 direct dependencies are used.
- **gix** (Git) alone brings 163 of `steward-core`'s 318 libraries. Steward uses it for one
  thing: the path bar's Git chip (branch name and number of changed files, in
  `crates/core/src/git.rs`, 40 lines). The next largest are:

  | Library | Libraries it brings |
  |---|---|
  | ammonia (HTML cleaning) | 71 |
  | syntect (syntax highlighting) | 49 |
  | ureq (HTTP) | 29 |
  | comrak (Markdown) | 23 |

- **Duplicate versions** (12 libraries locked at two versions): most come from the Qt
  bridge's build tools (`syn`, `thiserror`, `codespan-reporting`, `unicode-width`) and
  never reach the program. Two do ship: `hashbrown` 0.14 (via gix) and `phf` 0.13 (via
  comrak's emoji `shortcodes` feature). Some only appear on Windows (`windows-sys`) and
  aren't built here.

**Options for the Git chip:**
1. **Keep gix** (recommended for now). It works everywhere, including inside the Flatpak and
   snap, which have no `git` command. It costs build time and about 1 MB.
2. **Read the branch from `.git/HEAD` directly**, which needs no library, and get the
   change count from gix only if the chip shows it. It doesn't remove gix.
3. **Use the `git` command when it's installed.** This saves 163 libraries, but the Flatpak
   and snap would lose the chip, which AGENTS.md rule 13 doesn't allow.

## 4. Unused code and files

| Item | Where |
|---|---|
| `change_from_json` | `crates/core/src/gate.rs:753` |
| `collection_rename` | `crates/core/src/bookmarks.rs:250` |
| `set_batch_undoable` | `crates/core/src/ops/journal.rs:183` |
| `menu.svg` | `crates/app/qml/icons/` (the main menu uses `more`) |
| Five obsolete (`#~`) entries | each of `po/de.po`, `es`, `fr`, `ja`, `zh_CN` |

`spikes/qt-proof` (55 KB) is the Phase 1 proof that ADR 0009 refers to. Keep it, or move it
to an archive branch.

## 5. The repository

- 725 tracked files, 15 MB, of which 7.6 MB is `docs/` (mostly screenshots of 0.2–0.8 MB
  each). All of them are used by the README, the website or the docs.
- Lossless PNG compression (for example `oxipng`) would probably save a part of that.
  Not measured.

## 6. Build settings worth measuring

`[profile.release]` has `lto = "thin"` and `codegen-units = 4`. To try, one at a time,
measuring size and start-up time for each:

- `lto = "fat"` and `codegen-units = 1`: usually smaller and a little faster, with longer
  release builds.
- `panic = "abort"`: drops the unwinding tables (about 2 MB). **Not safe until checked**:
  the Qt bridge and the worker threads may rely on catching panics.

## Not covered

- Memory and CPU while running (there's a separate memory soak in Phase 13).
- The website's JavaScript and CSS (2 MB in `site/public`, mostly the demo images).
- The snap (26 MB), which wasn't unpacked.
