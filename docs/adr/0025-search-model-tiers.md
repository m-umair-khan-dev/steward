# ADR 0025: The search model is chosen for the computer, and fetched with its engine

- Status: accepted
- Phase: 13 (P13-T05). Replaces the packaging part of ADR 0022.

## Context

The owner asked (2026-12-16) that turning on **Preferences › Optional ›
Plain-language search** should be all the user does. Steward checks the
computer, picks the best model it can run without strain, and fetches it
in the background. It downloads only that one model.

ADR 0022 picked `ort` (ONNX Runtime) with the int8 `multilingual-e5-small`,
and planned to ship ONNX Runtime inside every package. That adds about 20 MB
for everyone, including people who never turn the feature on.

## What was checked (2026-12-16, from the upstream sources)

| Candidate | Licence | Int8 ONNX | Width | Verdict |
|---|---|---|---|---|
| `intfloat/multilingual-e5-base` @ `d128750597153bb5987e10b1c3493a34e5a4502a` | MIT | 278.7 MB | 768 | Better at meaning, about 3× the work per file |
| `intfloat/multilingual-e5-small` @ `614241f622f53c4eeff9890bdc4f31cfecc418b3` | MIT | 118.3 MB | 384 | Measured in ADR 0022: 70 s per 10,000 names, 6.4 ms a query |
| `sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2` | Apache-2.0 | 118.4 MB | 384 | Dropped: as much work per file as e5-small, and weaker at search |
| `minishlab/potion-multilingual-128M` (static) | MIT | 512 MB | 256 | Dropped: very fast, but a larger download than the computers it would serve can spare |

Both e5 models need their own `onnx/tokenizer.json`, about 17 MB each.
`ort` 2.0.0-rc.15 is built against ONNX Runtime 1.31. Microsoft publishes
`onnxruntime-linux-x64-1.31.1.tgz` (11.4 MB) on GitHub with a SHA-256.

## Decision

- **Tiers.** Steward reads the computer from `/proc`, needing no root:
  logical cores, AVX2 and VNNI (`avx512_vnni` or `avx_vnni`), memory, and
  free space in the cache folder. It then picks the first tier that fits.

  | Tier | Needs | Model | Reads | Indexing threads |
  |---|---|---|---|---|
  | Better | 8+ cores, 16 GB memory, AVX2 | e5-base | names, and file text when Search inside files is on | 2 |
  | Standard | 4+ cores, 8 GB, AVX2 | e5-small | names, and file text | 2 |
  | Light | 2+ cores, 4 GB | e5-small | names only | 1 |
  | Words only | anything less, or under 1 GB free disk, or not x86-64 | none | none | none |

  "Words only" keeps the switch on with the word rules from P13-T04, and
  Preferences says why the model was skipped.
- **One switch.** The existing switch does everything. Under it, one line
  names what is fetched, for example "Downloads about 150 MB:
  multilingual-e5-small (MIT) from Hugging Face, and ONNX Runtime from
  Microsoft". Progress and the result show on the same line. There is no
  extra dialog.
- **Fetched with its engine.** `libonnxruntime.so.1.31.1` comes from
  Microsoft's GitHub release, and the model and tokenizer come from the
  pinned Hugging Face revisions. Every file's size and SHA-256 are fixed in
  the code and checked before use. Nothing is fetched from a third-party
  mirror. `ort` uses `load-dynamic`, so no package links ONNX Runtime and
  every package stays the same size.
- **Where it runs.** `steward-indexer` already works in the background,
  pauses on battery and runs at low priority. It downloads the files,
  embeds names (and file text, by tier) in batches, and answers queries
  over its D-Bus interface. The app does not load the model. Downloads
  pause while on battery or on a metered connection, and resume later.
- **A self-test before use.** After the download, the indexer times 64 sample
  names. If the batch takes longer than 2 s (a 10,000-name folder would then
  take over 5 minutes), it drops a tier: Better becomes Standard (another
  download), and Standard becomes Light. If Light is still too slow, the
  model is removed and the result is "Words only".
- **Storage.** Vectors are stored as int8 in `index.db`, in the table
  `meaning(entry_id, model, vec)`. They are compared in memory. A different
  model (another tier, or a new computer) means re-embedding in the
  background. Turning the switch off deletes the files and the vectors.
- **Ranking.** Hits from the name search keep their order. Meaning hits
  above a similarity line join them, mixed by score, and the filters read
  from the query still apply.
- **Tests.** The e2e scenarios must not fetch 150 MB. Test builds read the
  computer's facts from `STEWARD_MEANING_SPECS` (a JSON file) and the files
  from `STEWARD_MEANING_SOURCE` (a local folder with a tiny stand-in
  embedder and the same checks). E13-07 covers tier choice and the
  words-only reason, and E13-08 covers on, results by meaning, and off
  removing everything. One ignored integration test runs the real model
  (`cargo test -- --ignored meaning_real`). HUMAN: turn it on once on a
  real desktop.

## Consequences

- The .deb, snap and Flatpak no longer ship ONNX Runtime, so ADR 0022's
  packaging plan is withdrawn.
- The Flatpak sandbox already allows network access. The download lands in
  the app's own cache folder there.
- An x86-64 assumption: ARM computers get "Words only" until an ARM build
  of ONNX Runtime is added.

## Amendment (2026-12-18): the person chooses the model

Found on the owner's computer (1.11.0): the self-test stepped a working
model down to "words only", and "Use It Anyway" was the only way back. The
owner asked for every choice to be shown, with what it means for this
computer.

- Preferences › Optional lists four choices under Plain-language search:
  Filters only (no model), Lightweight, Standard and Thorough (`smart-search-model`:
  `auto`, `filters`, `light`, `standard`, `better`). Each shows its download
  size and how it fits: Recommended, Fits this computer, May be slow here, or
  Can't run here. Only "Can't run here" (not x86-64, or under 1 GB free)
  refuses; a model that needs more than the computer has runs, slower.
- Automatic (the default) still picks the tier above, or filters only on a
  small computer, which says why.
- The self-test advises and never switches. A model slower than 2 s per 64
  names is called slow, with "Switch to Lightweight" when it is not Lightweight already.
  Reading shows the time left from the measured speed.
- Pause Reading (`smart-search-paused`) stops reading and keeps the model.
- Filters only keeps the model's files, so going back needs no download;
  Remove Download (D-Bus `RemoveModel`) deletes them and the vectors.
  Choosing another model deletes the other model's files.
- "Words only" is called "Filters only" in the interface. "Use It Anyway"
  and "Use Word Rules Only" are gone; a 1.11 `smart-search-anyway` becomes
  the choice of Lightweight once.
- Scenarios: E13-07 (a small computer gets filters and may still choose
  Lightweight), E13-08 (Filters only keeps the files; Remove Download), E13-17 (a
  slow model is kept and offers Lightweight).
