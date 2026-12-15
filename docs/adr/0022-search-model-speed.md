# ADR 0022: The search model's speed, measured (P13-S1)

- Status: accepted
- Phase: 13 (the [verify] item of ADR 0020; unblocks P13-T05)

## The criterion (ADR 0020)

On a 2020-class laptop (4 cores, no GPU):

- embedding 10,000 file names must take under 2 minutes, in the background;
- one query must take under 100 ms.

If candle is slower, try `ort` with the int8 model.

## The machine

- An Intel N150: 4 cores, 6 W, AVX2 and AVX-VNNI, no GPU, 10 GB of memory.
- On multi-core benchmarks it scores a little below the Core i5 laptops of
  2020 (i5-10210U, i5-8250U), so it is a fair, slightly pessimistic stand-in.
- The runs were in Docker, with Steward's indexer running alongside.

## The test

- Model: `intfloat/multilingual-e5-small`, upstream revision
  `614241f622f53c4eeff9890bdc4f31cfecc418b3`, MIT.
- 10,000 made-up file names in six languages, such as "Rechnung 2023
  budget 4711.pdf".
- Each name is prefixed "passage: ", cut at 64 tokens, embedded in batches
  of 64, then mean-pooled and normalised.
- One query, "query: invoices from last spring", run 20 times.

## Results

| Runtime and weights | Threads | 10,000 names | One query (median) |
|---|---|---|---|
| candle 0.9, f32 safetensors (470 MB) | 4 | 182 s ❌ | 29 ms |
| candle 0.9, f32 | 2 | 203 s ❌ | 22 ms |
| ort 2.0 (ONNX Runtime), upstream int8 `onnx/model_qint8_avx512_vnni.onnx` (118 MB) | 4 | 70 s ✅ | 6.4 ms |
| ort, upstream int8 | 2 | 77 s ✅ | 6.6 ms |
| ort, third-party int8 (Xenova, 118 MB) | 4 | 52 s | 6.9 ms |

Loading took under 1 s in every case.

## Decision

- **Runtime: `ort` with the upstream int8 model.** Indexing uses two
  threads in the background, about 80 s per 10,000 names. Candle fails the
  criterion.
- **Download:** the upstream int8 file and `onnx/tokenizer.json`, from the
  pinned revision, with the checksum checked. The model is
  `dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88`.
  The consent dialog shows "about 120 MB" and the source. Third-party
  conversions are not used (ADR 0020: licence labels differ).
- **Native library:** `ort` brings ONNX Runtime, a native library. The .deb
  and the snap ship it with Steward. P13-T05 has to settle how it is
  fetched in the package builds (not at run time).

## Caveat

- The N150 has AVX-VNNI, which speeds up int8 maths. Many 2020 laptops
  (Comet Lake, Zen 2) lack it, and there int8 may take up to about twice
  as long, roughly 140–155 s per 10,000 names.
- That is over the 2-minute line, but it runs in the background at the
  lowest priority and only once per file.
- So P13-T05 indexes in small batches, shows progress, and pauses on
  battery, as the index already does.
- A timing on a real non-VNNI laptop is welcome. It is no longer a gate.
