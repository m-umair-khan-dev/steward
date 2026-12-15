# ADR 0020: A small on-device model for meaning-based search (spike P13-S1)

- Status: superseded in part by ADR 0022 (measured: candle too slow; ort with int8 chosen)
- Phase: 13 (P13-S1, before P13-T05)

## Context

Plain-language search step 2 (ADR 0019) adds an optional model that matches
meaning as well as words. The model must run on the CPU, work in all six
languages Steward ships, have a licence that allows redistribution, and be
downloaded only after the user agrees, with its size and source shown.

## What was found

- **Model.** `intfloat/multilingual-e5-small` covers about 100 languages,
  including all six, and produces 384-number vectors. It is published under
  MIT. Some third-party conversions label it Apache-2.0, so Steward
  downloads only from the upstream repository, at a pinned revision.
  - The int8 ONNX export is about 118 MB.
  - The fp32 weights are about 470 MB.
- **Runtime.** The question was which crate runs the model.
  - `ort`, and `fastembed`, which is built on it, wrap the C++ ONNX
    Runtime. Benchmarks put them around 1 to 2 ms per short text on a modern
    CPU. They need a prebuilt native library, which Ubuntu 24.04 does not
    package. That complicates both the .deb and the snap.
  - `candle` is pure Rust and builds wherever Steward builds. It is several
    times slower on the CPU, but it still takes only milliseconds per file
    name. It loads safetensors, not ONNX: f16 weights are about 235 MB.
  - The `tokenizers` crate can be built without its C regex dependency.
- Nothing could be measured on a 2020 laptop from here. This project runs
  no builds or benchmarks on the development machine, and CI runners are not
  laptops.

## Decision (proposed)

- **Model:** `multilingual-e5-small`, downloaded from its upstream Hugging
  Face repository at a pinned revision. The SHA-256 is checked before use.
- **Runtime:** `candle`, with no native libraries. `ort` stays the fallback
  if candle turns out too slow.
- **What gets embedded:** names and paths, plus the first lines of text
  files when Search inside files is on. This runs in the background,
  stored beside the index, and stops on battery like the indexer.
- **Size and consent:** before anything is fetched, Preferences shows the
  size (about 235 MB), the source address and the licence. Turning the
  model off deletes the weights and the vectors.

## [verify] before P13-T05 starts (HUMAN)

On a 2020-class laptop (4 cores, no GPU), embedding 10,000 file names must
take under 2 minutes in the background, and one query under 100 ms.

- If it is slower: try `ort` with the int8 model.
- If neither is fast enough: the fallback from PROGRESS applies. Step 2 is
  dropped and the query reader (P13-T04) is the whole feature.

Until that measurement exists, P13-T05 waits. Phase 13 continues with the
assistant gate (P13-T06 to T08), which does not depend on the model.
