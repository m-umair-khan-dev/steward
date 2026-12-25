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
pub use model::Model;

#[cfg(feature = "model")]
mod model {
    use std::path::Path;
    use std::sync::OnceLock;

    use ort::environment::Environment;
    use ort::session::Session;
    use ort::value::Tensor;
    use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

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
        tokenizer: Tokenizer,
        width: usize,
    }

    impl Model {
        /// `tokens`: where each text is cut (64 for names, more for text).
        pub fn load(
            runtime: &Path,
            weights: &Path,
            tokenizer: &Path,
            width: usize,
            threads: usize,
            tokens: usize,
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
                .map_err(|e| e.to_string())?;
            let session = builder
                .commit_from_file(weights)
                .map_err(|e| e.to_string())?;
            let mut tokenizer = Tokenizer::from_file(tokenizer).map_err(|e| e.to_string())?;
            tokenizer
                .with_truncation(Some(TruncationParams {
                    max_length: tokens,
                    ..Default::default()
                }))
                .map_err(|e| e.to_string())?;
            tokenizer.with_padding(Some(PaddingParams {
                strategy: PaddingStrategy::BatchLongest,
                ..Default::default()
            }));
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
            let inputs: Vec<String> = texts.iter().map(|t| format!("{role}{t}")).collect();
            let encodings = self
                .tokenizer
                .encode_batch(inputs, true)
                .map_err(|e| e.to_string())?;
            let batch = encodings.len();
            let length = encodings.first().map_or(0, |e| e.get_ids().len());
            let mut ids = Vec::with_capacity(batch * length);
            let mut mask = Vec::with_capacity(batch * length);
            for e in &encodings {
                ids.extend(e.get_ids().iter().map(|&i| i as i64));
                mask.extend(e.get_attention_mask().iter().map(|&m| m as i64));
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
