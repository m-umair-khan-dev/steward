# Search models for Steward

Steward's search by meaning downloads these files when it is turned on in
Preferences. They are published on the pre-release
[`models-1`](https://github.com/m-umair-khan-dev/steward/releases/tag/models-1),
which is not an app version: the app's update check and the website ignore
pre-releases.

| File | What it is |
|---|---|
| `e5-small-614241f.onnx`, `.weights` | multilingual-e5-small (Light and Standard) |
| `e5-base-d128750.onnx`, `.weights` | multilingual-e5-base (Better) |
| `xlm-roberta-sentencepiece.model` | The vocabulary both models use |
| `SHA256SUMS` | The files' checksums, as `crates/core/src/meaning/mod.rs` pins them |

## Where they come from

The models are by intfloat (Liang Wang and others), published under the MIT
licence on Hugging Face, at these revisions:

- https://huggingface.co/intfloat/multilingual-e5-small, revision `614241f622f53c4eeff9890bdc4f31cfecc418b3`, `onnx/model_qint8_avx512_vnni.onnx`
- https://huggingface.co/intfloat/multilingual-e5-base, revision `d128750597153bb5987e10b1c3493a34e5a4502a`, `onnx/model_qint8_avx512_vnni.onnx`
- `sentencepiece.bpe.model` from either repository (the same file)

Nothing in the models is changed. Each `.onnx` file is split into a small
graph and its weights, so ONNX Runtime can read the weights in place instead
of copying them into memory (docs/performance/perf.md, "The search model's
own memory").

## Making them again

`packaging/models/convert` downloads the files above, checks their
checksums, splits each model, and checks the result before anything is
published:

- the split model gives the same output as the original;
- SentencePiece gives the same token ids as each model's `tokenizer.json`,
  on 5,000 names in many scripts.

```bash
docker run --rm -v "$PWD:/w" -w /w python:3.12-slim bash -c \
  'pip install -q onnx onnxruntime "tokenizers==0.21.1" sentencepiece numpy &&
   packaging/models/convert artifacts/models'
gh release create models-2 --prerelease --latest=false \
  --title "Search models 2" --notes-file packaging/models/README.md \
  artifacts/models/*.onnx artifacts/models/*.weights \
  artifacts/models/*.model artifacts/models/SHA256SUMS
```

A new release gets a new tag (`models-2`, ...); `models-1` stays, so the
Steward versions that point at it keep working.
