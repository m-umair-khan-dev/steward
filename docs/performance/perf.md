# Performance (P6-T14)

Measured on 2026-11-20 with `make perf`:
- an optimised build (release profile) with the test interface;
- run in the Ubuntu 26.10 dev container with a headless mutter;
- rendering on software OpenGL (Mesa llvmpipe), since the container has no
  GPU;
- the fixture home, plus a folder of 10,000 empty `.txt` files.

The raw numbers are in `artifacts/perf/app.json` and `artifacts/perf/E3-10.json`.

| Target (DESIGN.md §8.4) | Goal | Measured | Status |
|---|---|---|---|
| Launch to usable window, warm | under 0.5 s | 0.41 s (cold 1.1 s), 2026-12-28 (P14-T84; 0.51 s before) | **Met** |
| Open a folder of 10,000 items: first cards | under 150 ms | 1.0 s (listing done at 0.64 s) | Missed |
| Search as you type, 1 million entries | under 50 ms per keystroke | p95 27 ms, max 33 ms | **Met** |
| First full index of a 500 GB home | background, idle priority, app usable | Runs at nice 19 with idle I/O; not timed here | HUMAN |
| Memory, idle, one window | under 150 MB | 277 MB idle at the fixture home; 361 MB after the 10,000-item folder. With Qt's software renderer instead of llvmpipe: 112 MB | Unknown on real hardware |

## Start-up, 2026-12-28 (P14-T84)

Measured back to back on a quiet machine with `make perf`, main and then the
change, two runs each. Warm launch 503–514 ms to 406–410 ms, cold 1.20 s to
1.11 s, idle memory 412–421 MB to 390–396 MB, first cards in the
10,000-item folder 80–91 ms to 46–49 ms. Found with the traced run
(`make observe`, `STEWARD_OTLP`) and `make qml-profile`: Steward's own work
before the first frame is under 2 ms; the rest is Qt making the window.

- Hidden parts are made the first time they are opened (`LazyPage`): the
  list and columns views, the tool and workspace pages, the dual pane,
  Search, Peek, the sliding sidebar and both right-click menus.
- The style is given to Theme before the window's children are made. Set by
  `Binding`s alone, it arrived after the window was made, and every icon and
  colour was made twice.
- An icon makes its second image (for a colour change, Qt 6.4) only when it
  needs one, the icon tint is one shared component, and recoloured icons are
  remembered on Qt 6.4.

Still possible, not done: show the window first and make what is off to
the side just after. The window would look ready sooner, but things would
appear in a new order and the tests need care.

## Fixed in this pass

- The list view's rows were rebuilt for every file in every view; now only
  in list view. The 10,000-item folder's first cards went from 1.4 s to 1.0 s.
- The file-type description ("PDF document") was looked up in the MIME
  database for every card; it is now looked up once per type.

## Misses, their causes, and the issues to file

The project has no issue tracker yet (HUMAN). These are the issues to open
when it has one.

1. **The first cards of a big folder wait for the whole listing.**
   - `FolderModel` reads every entry before showing any. It asks GIO for the
     full content type, two icons and the thumbnail state of each file; the
     listing alone takes 0.64 s for 10,000 files.
   - After that, building and parsing the grid's JSON for all rows takes
     about 0.35 s.
   - The fix:
     - publish the first batch of 500 entries as soon as it arrives;
     - ask only for `fast-content-type` while listing, and fetch icons and
       thumbnail state for the cards on screen;
     - send rows to QML in pages.
2. **Warm launch is 0.13 s over the target.**
   - QML is compiled when the app starts.
   - The fix: compile it ahead of time (qmlcachegen through cxx-qt-build's
     QML module support), and start the first folder listing while the
     window is still being created.
3. **Memory.**
   - In the container, about 165 MB is Mesa's software OpenGL: compare
     277 MB with 112 MB under Qt's software renderer.
   - A real GPU driver behaves differently, so the target has to be measured
     on real hardware (HUMAN).
   - If it still misses there, look at the QML component cache and the
     thumbnail cache.

## Memory, 2026-12-30 (P14-T88 to T97)

Measured on the Dell test laptop (Ubuntu 26.10, Intel graphics). The full
analysis is in `docs/performance/ENGINEERING_AUDIT_REPORT.md` §13, kept
local.

**On the real desktop**, the dev build against the version before it, same home:

| | Before | After |
|---|---|---|
| Steward, private memory | 154 MB | 61 MB |
| Indexer, private memory (model loaded) | 1,154 MB | 582 MB |
| Files the search model reads | ~205,000 (94% installed software) | 1,472 (the person's) |

**`make perf`**, `main` against this work, same run:

| | `main` | After |
|---|---|---|
| 10,000-file folder: first cards | 1,447 ms | 878 ms |
| 10,000-file folder: listing | 683 ms | 547 ms |
| Launch, warm median | 357 ms | 287 ms |
| Launch, cold | 1,010 ms | 818 ms |
| Idle memory, RSS | 398 MB | 328 MB |

- **The 10,000-file measure was wrong before.** It waited for any card,
  and the cards of the folder before were still on screen, so it read
  16–23 ms. It now waits for a card of the folder it opened.
- **Private memory is above the 150 MB target in the container** (245 MB),
  because there it includes the software renderer (llvmpipe). On the real
  desktop it is 115 MB.

### Release optimisation: thin against fat LTO (P14-T94)

The release build is one fat-LTO unit (`lto = "fat"`, `codegen-units = 1`;
it was thin LTO with 4 units). Same code, same container, clean builds, then
`make perf` twice each, alternating so heat falls on both:

| | Thin | Fat |
|---|---|---|
| Clean release build | 642 s | 668 s (+4%) |
| `steward`, stripped | 29.9 MB | 27.6 MB (−8%) |
| `steward-indexer`, stripped | 9.4 MB | 8.3 MB (−12%) |
| Launch, warm median (two rounds) | 378, 337 ms | 285, 337 ms |
| 10,000-file folder, first cards | 1,294, 918 ms | 1,644, 966 ms |
| Private memory (USS) | 249, 245 MB | 249, 247 MB |

Fat LTO stays: smaller binaries for 4% more build time. Speed and memory
show no difference larger than the noise between two rounds of the same
build (up to 700 ms on this laptop, which throttles when hot), so compare
`make perf` results only within one run.

### The search model's own memory

What the indexer holds with the larger model (multilingual-e5-base, 279 MB
on disk), from `/proc/<pid>/smaps`:

| What | Size | Why |
|---|---|---|
| The word table | ~190 MB | One row of 768 numbers for each of the model's 250,000 words, about 100 languages, read into memory in full |
| Heap | ~290 MB | ONNX Runtime's working copy of the weights (re-packed at load for speed, size estimated) and the tokenizer's 250,000-word vocabulary, parsed from a 17 MB JSON file |
| The rest | ~100 MB | The runtime, threads, buffers |

File names use a small part of the word table, but all of it is in memory.
What can be done, best first:

1. **Run the model from its file instead of a copy.** Convert it once, in
   CI, to a format ONNX Runtime reads in place (its `.ort` format, or the
   weights in a separate file), and turn off its re-packed copy. The word
   table then sits in the page cache: only the rows in use are read, and
   the kernel can drop them. Results stay the same (the same model). Cost:
   we host the converted files (GitHub release assets; the model is MIT).
   Expected: 582 MB to roughly 150–250 MB while reading, to be measured
   first; reading may get a little slower without the re-packed copy.
2. **Read in a short-lived helper process.** It loads the model, reads what
   waits and exits, giving all its memory back. Searches load the model in
   the indexer when needed. This also keeps a stream of new files (a
   virtual machine's logs, for example) from keeping the model loaded all
   day.
3. **A compact tokenizer vocabulary.** Loading a binary vocabulary instead
   of the parsed JSON saves tens of MB (estimated), with the same results.
4. **Trim the vocabulary to Steward's languages.** Search by meaning would
   get worse for file names in other languages. Not recommended: with
   option 1, unused words cost almost nothing anyway.

ONNX Runtime cannot map the `.onnx` files we download today: they hold
their weights inside, and only weights kept in a separate file are mapped.
That is why option 1 needs a converted copy.

## How to repeat

```bash
make perf          # builds, runs E3-10 in release, then tests/tools/perf.py
```

## Finding where the time goes (development only)

Two tools help find the cause before changing anything. Both are built only
with the cargo feature `observe`. `make app`, `make perf` and
`make qml-profile` turn it on. Release packages never do: the .deb, the Snap,
the Flatpak, the Arch package and the release workflow build without it, and
`make lint` fails if one of them names it (`tests/tools/check_release_features.py`).
Without the feature, none of this code is in the binary.

- **Traces.**
  1. `make observe` starts an OpenTelemetry Collector, Jaeger, Prometheus and Grafana, all on localhost.
  2. Run the app with `STEWARD_OTLP=http://localhost:4318`, or `http://host.docker.internal:4318` inside the dev container.
     Scenarios too: `STEWARD_OTLP=http://host.docker.internal:4318 make e2e k=…` builds the app with tracing for that run, so a scenario's clicks and refreshes show up as spans.
  3. Every `log::busy` task becomes a span. Look at them in Jaeger (http://127.0.0.1:16686) and on the "Steward: tasks and responsiveness" dashboard in Grafana (http://127.0.0.1:3000).
  4. `make observe-down` stops the stack.
- **QML profile.** `make qml-profile` records one start-up with Qt's QML profiler and ranks the QML components by the time spent creating and compiling them and running their bindings. The results are in `artifacts/qml-profile/`.

Measure CPU use with tracing off: exporting spans costs time too.
