// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turning text into vectors (ADR 0022, ADR 0025). Only `steward-indexer`
//! builds this with the `model` feature: the app never loads the model.
//!
//! The e5 models want a role in front of every text: "passage: " for what
//! is stored and "query: " for what is searched. Each text is cut at a
//! number of tokens, embedded in a batch, mean-pooled over its real tokens
//! and normalised. Vectors are kept as int8 (`round(x * 127)`), so a
//! 100,000-file home needs about 38 MB for e5-small.

use std::path::Path;

/// A text's vector, int8, unit length before rounding.
pub type Vector = Vec<i8>;

/// What turns text into vectors: the real model, or a stand-in for tests.
pub trait Embed: Send {
    /// Vectors for `texts`, in order. `query` picks the e5 role.
    fn embed(&mut self, texts: &[String], query: bool) -> Result<Vec<Vector>, String>;
    /// Numbers per vector.
    fn width(&self) -> usize;
}

/// Similarity of two int8 vectors, about -1 to 1.
pub fn similarity(a: &[i8], b: &[i8]) -> f32 {
    let dot: i32 = a.iter().zip(b).map(|(x, y)| *x as i32 * *y as i32).sum();
    dot as f32 / (127.0 * 127.0)
}

/// A unit-length float vector as int8.
pub fn quantise(v: &[f32]) -> Vector {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter()
        .map(|x| ((x / norm) * 127.0).round().clamp(-127.0, 127.0) as i8)
        .collect()
}

/// A stand-in for tests (E13-07, E13-08): words are mapped to concepts by a
/// `concepts.json` in the test source folder (`{"tax": "money", …}`), and
/// each concept (or unmapped word) lights one number. Texts that share a
/// concept are similar, as with a real model, at no cost.
pub struct StandIn {
    concepts: std::collections::HashMap<String, String>,
    width: usize,
}

impl StandIn {
    pub fn load(folder: &Path) -> Result<StandIn, String> {
        let text =
            std::fs::read_to_string(folder.join("concepts.json")).map_err(|e| e.to_string())?;
        let map: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(StandIn {
            concepts: map
                .into_iter()
                .filter_map(|(k, v)| Some((k.to_lowercase(), v.as_str()?.to_string())))
                .collect(),
            width: 64,
        })
    }
}

impl Embed for StandIn {
    fn embed(&mut self, texts: &[String], _query: bool) -> Result<Vec<Vector>, String> {
        Ok(texts
            .iter()
            .map(|text| {
                let mut v = vec![0f32; self.width];
                for word in text
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| w.len() > 1)
                {
                    let key = self.concepts.get(word).map_or(word, String::as_str);
                    let slot = key
                        .bytes()
                        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
                    v[slot as usize % self.width] += 1.0;
                }
                quantise(&v)
            })
            .collect())
    }

    fn width(&self) -> usize {
        self.width
    }
}

#[cfg(feature = "model")]
pub use model::{Model, Vocabulary};

#[cfg(feature = "model")]
mod model {
    use std::path::Path;
    use std::sync::OnceLock;

    use ort::environment::Environment;
    use ort::session::Session;
    use ort::value::Tensor;
    use sentencepiece::SentencePieceProcessor;

    use super::{Embed, Vector, quantise};

    /// ONNX Runtime allows one environment per process; it is made from
    /// the downloaded library on first use.
    static ENVIRONMENT: OnceLock<Result<Environment, String>> = OnceLock::new();

    fn environment(runtime: &Path) -> Result<&'static Environment, String> {
        ENVIRONMENT
            .get_or_init(|| {
                ort::init_from(runtime)
                    .map_err(|e| format!("ONNX Runtime: {e}"))?
                    .with_name("steward")
                    .build()
                    .map_err(|e| format!("ONNX Runtime: {e}"))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// An e5 model loaded with ONNX Runtime.
    pub struct Model {
        session: Session,
        tokenizer: Vocabulary,
        width: usize,
    }

    /// XLM-R's tokenizer, from its SentencePiece model (P14-T99): the same
    /// ids as the models' `tokenizer.json` (checked on 5,000 names by
    /// `packaging/models/convert`), in a sixth of the memory (39 MB against
    /// 243 MB with the `tokenizers` library).
    pub struct Vocabulary {
        pieces: SentencePieceProcessor,
        /// Where a text is cut, counting `<s>` and `</s>`.
        tokens: usize,
        /// Trailing whitespace becomes one "▁" piece (e5-small's
        /// tokenizer.json does this; SentencePiece drops it).
        trailing_space: bool,
    }

    /// XLM-R's special ids: SentencePiece's ids are shifted by one to make
    /// room for them, and its unknown piece (0) is `<unk>`.
    const START: i64 = 0;
    const END: i64 = 2;
    const UNKNOWN: i64 = 3;
    /// The "▁" piece.
    const SPACE: i64 = 6;
    /// What the batch is padded with; the mask leaves it out (the
    /// `tokenizers` library's default, kept so the vectors stay the same).
    const PAD: i64 = 0;

    impl Vocabulary {
        pub fn open(
            path: &Path,
            tokens: usize,
            trailing_space: bool,
        ) -> Result<Vocabulary, String> {
            let pieces = SentencePieceProcessor::open(path).map_err(|e| e.to_string())?;
            Ok(Vocabulary {
                pieces,
                tokens: tokens.max(2),
                trailing_space,
            })
        }

        /// The model's ids for `text`, cut at `tokens`.
        pub fn ids(&self, text: &str) -> Result<Vec<i64>, String> {
            let mut body: Vec<i64> = self
                .pieces
                .encode(text)
                .map_err(|e| e.to_string())?
                .iter()
                .map(|p| {
                    if p.id == 0 {
                        UNKNOWN
                    } else {
                        i64::from(p.id) + 1
                    }
                })
                .collect();
            if self.trailing_space && text.trim_end() != text {
                body.push(SPACE);
            }
            body.truncate(self.tokens - 2);
            let mut ids = Vec::with_capacity(body.len() + 2);
            ids.push(START);
            ids.extend(body);
            ids.push(END);
            Ok(ids)
        }
    }

    impl Model {
        /// `graph`: the model's graph, with its weights beside it.
        /// `tokens`: where each text is cut (64 for names, more for text).
        pub fn load(
            runtime: &Path,
            graph: &Path,
            vocabulary: &Path,
            width: usize,
            threads: usize,
            tokens: usize,
            trailing_space: bool,
        ) -> Result<Model, String> {
            let env = environment(runtime)?;
            // The inputs change size with every batch (how many names, how
            // long the longest), so ONNX Runtime's arena and memory pattern
            // would only keep the largest batch's working memory for good:
            // close to a gigabyte that went to swap once the first reading
            // was done (P14-T61). Without them, each run gives its memory
            // back; the weights stay loaded, so searches stay quick.
            let mut builder = Session::builder(env)
                .map_err(|e| e.to_string())?
                .with_execution_providers([ort::ep::CPU::default()
                    .with_arena_allocator(false)
                    .build()])
                .map_err(|e| e.to_string())?
                .with_memory_pattern(false)
                .map_err(|e| e.to_string())?
                .with_intra_threads(threads.max(1))
                .map_err(|e| e.to_string())?
                .with_inter_threads(1)
                .map_err(|e| e.to_string())?
                // The weights are read in place from their file, as page
                // cache; a re-packed copy would put them back in private
                // memory (P14-T99, docs/performance/perf.md). Measured: the
                // same speed without it.
                .with_prepacking(false)
                .map_err(|e| e.to_string())?;
            let session = builder.commit_from_file(graph).map_err(|e| e.to_string())?;
            let tokenizer = Vocabulary::open(vocabulary, tokens, trailing_space)?;
            Ok(Model {
                session,
                tokenizer,
                width,
            })
        }
    }

    impl Embed for Model {
        fn embed(&mut self, texts: &[String], query: bool) -> Result<Vec<Vector>, String> {
            if texts.is_empty() {
                return Ok(Vec::new());
            }
            let role = if query { "query: " } else { "passage: " };
            let encodings = texts
                .iter()
                .map(|t| self.tokenizer.ids(&format!("{role}{t}")))
                .collect::<Result<Vec<_>, _>>()?;
            // Padded to the longest in the batch.
            let batch = encodings.len();
            let length = encodings.iter().map(Vec::len).max().unwrap_or(0);
            let mut ids = Vec::with_capacity(batch * length);
            let mut mask = Vec::with_capacity(batch * length);
            for e in &encodings {
                ids.extend(e.iter().copied());
                ids.extend(std::iter::repeat_n(PAD, length - e.len()));
                mask.extend(std::iter::repeat_n(1i64, e.len()));
                mask.extend(std::iter::repeat_n(0i64, length - e.len()));
            }
            let shape = [batch as i64, length as i64];
            let mut named = Vec::new();
            for outlet in self.session.inputs() {
                let values = match outlet.name() {
                    "input_ids" => ids.clone(),
                    "attention_mask" => mask.clone(),
                    _ => vec![0i64; batch * length], // token_type_ids
                };
                let tensor = Tensor::from_array((shape, values)).map_err(|e| e.to_string())?;
                named.push((outlet.name().to_string(), tensor));
            }
            let outputs = self.session.run(named).map_err(|e| e.to_string())?;
            let (dims, hidden) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            let width = *dims.last().unwrap_or(&0) as usize;
            if width != self.width {
                return Err(format!(
                    "the model gives {width} numbers, not {}",
                    self.width
                ));
            }
            // Mean over the real tokens of each text, then unit length.
            let mut vectors = Vec::with_capacity(batch);
            for b in 0..batch {
                let mut sum = vec![0f32; width];
                let mut count = 0f32;
                for t in 0..length {
                    if mask[b * length + t] == 0 {
                        continue;
                    }
                    count += 1.0;
                    let row = &hidden[(b * length + t) * width..(b * length + t + 1) * width];
                    for (s, x) in sum.iter_mut().zip(row) {
                        *s += x;
                    }
                }
                sum.iter_mut().for_each(|s| *s /= count.max(1.0));
                vectors.push(quantise(&sum));
            }
            Ok(vectors)
        }

        fn width(&self) -> usize {
            self.width
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantised_vectors_keep_their_angles() {
        let a = quantise(&[3.0, 4.0]);
        assert_eq!(a, vec![76, 102]);
        assert!((similarity(&a, &a) - 1.0).abs() < 0.01);
        let b = quantise(&[-3.0, -4.0]);
        assert!((similarity(&a, &b) + 1.0).abs() < 0.01);
        let c = quantise(&[4.0, -3.0]);
        assert!(similarity(&a, &c).abs() < 0.01);
    }

    /// The ids SentencePiece gives match the models' own tokenizers. The
    /// expected ids come from each model's tokenizer.json; the vocabulary
    /// (5 MB, `packaging/models/README.md`) is not in the repository, so
    /// this runs where `STEWARD_TEST_VOCABULARY` names it.
    #[cfg(feature = "model")]
    #[test]
    fn the_vocabulary_gives_the_models_own_ids() {
        let Some(path) = std::env::var_os("STEWARD_TEST_VOCABULARY") else {
            eprintln!("STEWARD_TEST_VOCABULARY is not set: skipped");
            return;
        };
        let path = std::path::Path::new(&path);
        let base = Vocabulary::open(path, 64, false).unwrap();
        let small = Vocabulary::open(path, 64, true).unwrap();
        assert_eq!(base.ids("Ñandú").unwrap(), [0, 6, 131022, 66, 37053, 2]);
        assert_eq!(base.ids("x  y").unwrap(), [0, 1022, 113, 2]);
        // e5-small keeps trailing whitespace as "▁" (6); e5-base drops it.
        assert_eq!(
            small.ids("a  double  spaces ").unwrap(),
            [0, 10, 41929, 32628, 7, 6, 2]
        );
        assert_eq!(
            base.ids("a  double  spaces ").unwrap(),
            [0, 10, 41929, 32628, 7, 2]
        );
        // Cut at 64 ids with <s> and </s> kept.
        let long = base.ids(&"word ".repeat(100)).unwrap();
        assert_eq!(long.len(), 64);
        assert_eq!((long[0], long[63]), (0, 2));
    }

    #[test]
    fn the_stand_in_groups_words_by_concept() {
        let dir = std::env::temp_dir().join(format!("steward-standin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("concepts.json"), r#"{"tax":"money","income":"money","statement":"money","holiday":"trip","beach":"trip"}"#).unwrap();
        let mut s = StandIn::load(&dir).unwrap();
        let v = s
            .embed(
                &[
                    "tax papers".into(),
                    "Income statement 2025.pdf".into(),
                    "beach photos".into(),
                ],
                false,
            )
            .unwrap();
        assert!(similarity(&v[0], &v[1]) > similarity(&v[0], &v[2]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
