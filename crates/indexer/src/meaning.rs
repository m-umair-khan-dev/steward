// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search by meaning in the indexer (P13-T05, ADR 0025). When
//! Plain-language search is on, a thread reads the computer, picks a tier,
//! fetches its files (pausing on battery or a metered connection), times
//! the model on sample names and steps down if it is slow. Then the worker
//! embeds the index a batch at a time after its other work, and `Meaning`
//! on D-Bus answers queries from the vectors held in memory.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use steward_core::index::Index;
use steward_core::meaning::embed::{Embed, StandIn, similarity};
use steward_core::meaning::fetch::{self, Installed, Source, Stop};
use steward_core::meaning::{Reason, Specs, Tier, choose, folder};

/// Entries embedded per batch; the self-test times one batch.
pub const BATCH: usize = 64;
/// Entries embedded per turn of the worker, so a crawl never waits long.
const PER_TURN: usize = 2048;
/// A batch slower than this steps down a tier (10,000 names would then
/// take over five minutes in the background).
const SLOW_BATCH: Duration = Duration::from_secs(2);

/// Everything about the model the indexer shares between its threads.
pub struct Meaning {
    /// Plain-language search is on.
    pub enabled: AtomicBool,
    /// Bumped on every switch, so an older preparation stops.
    generation: AtomicU64,
    /// What Preferences shows, as the Status JSON's "meaning".
    state: Mutex<serde_json::Value>,
    engine: Mutex<Option<Engine>>,
    vectors: Mutex<Vectors>,
    /// On battery with the pause setting, or on a metered connection.
    pub hold: AtomicBool,
    /// "Use It Anyway": the model runs on a computer judged too small or
    /// too slow for it (P13-T05).
    pub anyway: AtomicBool,
}

struct Engine {
    embed: Box<dyn Embed>,
    model: String,
    tier: Tier,
    /// Similarity a hit must reach.
    floor: f32,
}

#[derive(Default)]
struct Vectors {
    ids: Vec<i64>,
    data: Vec<i8>,
    width: usize,
}

impl Meaning {
    pub fn new() -> Meaning {
        Meaning {
            enabled: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            state: Mutex::new(serde_json::json!({ "state": "off" })),
            engine: Mutex::new(None),
            vectors: Mutex::new(Vectors::default()),
            hold: AtomicBool::new(false),
            anyway: AtomicBool::new(false),
        }
    }

    pub fn status(&self) -> serde_json::Value {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set(&self, value: serde_json::Value) {
        if let Ok(mut state) = self.state.lock() {
            *state = value;
        }
        // Told on the main thread, where the bus connection lives, and
        // later: `set` may run inside `with` (switching off), and invoke
        // would call back into it at once.
        glib::idle_add_once(|| {
            crate::with(|m| m.emit_meaning());
        });
    }

    pub fn ready(&self) -> bool {
        self.engine.lock().is_ok_and(|e| e.is_some())
    }

    /// The switch changed. On: prepare in the background, then `nudge` asks
    /// the worker to start embedding. Off: everything goes.
    pub fn switch(
        self: &Arc<Self>,
        on: bool,
        index_path: PathBuf,
        nudge: impl Fn() + Send + 'static,
    ) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.enabled.store(on, Ordering::SeqCst);
        if !on {
            if let Ok(mut engine) = self.engine.lock() {
                *engine = None;
            }
            if let Ok(mut vectors) = self.vectors.lock() {
                *vectors = Vectors::default();
            }
            if let Ok(mut index) = Index::open(&index_path) {
                let _ = index.meaning_clear();
            }
            if let Err(error) = fetch::remove(&folder()) {
                steward_core::log_warn!("could not remove the search model: {error}");
            }
            self.set(serde_json::json!({ "state": "off" }));
            return;
        }
        let this = self.clone();
        let _ = std::thread::Builder::new()
            .name("steward-meaning".into())
            .spawn(move || this.prepare(generation, &index_path, nudge));
    }

    fn current(&self, generation: u64) -> bool {
        self.enabled.load(Ordering::SeqCst) && self.generation.load(Ordering::SeqCst) == generation
    }

    fn prepare(&self, generation: u64, index_path: &Path, nudge: impl Fn()) {
        let dir = folder();
        let source = Source::from_env();
        self.set(serde_json::json!({ "state": "checking" }));
        let specs = Specs::read(&dir);
        // A tier chosen before (and perhaps stepped down by a slow
        // self-test) is kept, unless the computer now rates lower.
        let fitting = choose(&specs);
        let mut tier = remembered(&dir)
            .filter(|t| rank(*t) <= rank(fitting))
            .unwrap_or(fitting);
        // "Use It Anyway" on a computer judged too small or too slow: the
        // lightest model, on names only with one thread, and no verdict.
        // "Use It Anyway" holds whatever the tier: also after switching off
        // and on, when the folder (and the verdict) went and the computer's
        // own tier would be tested again.
        let anyway = self.anyway.load(Ordering::SeqCst);
        if anyway && forcible(tier) {
            tier = Tier::Light;
        }
        let mut slow_ms: Option<u128> = None;
        loop {
            if !self.current(generation) {
                return;
            }
            let Some(model) = tier.model() else {
                // A slow computer keeps the files, so "Use It Anyway" needs
                // no second download; the verdict is kept too, so the
                // self-test is not run again on every start.
                // A model loaded before ("Use It Anyway", now off) stops.
                if let Ok(mut engine) = self.engine.lock() {
                    *engine = None;
                }
                if let Ok(mut vectors) = self.vectors.lock() {
                    *vectors = Vectors::default();
                }
                if tier == Tier::WordsOnly(Reason::TooSlow) {
                    remember(&dir, tier);
                } else {
                    let _ = fetch::remove(&dir);
                }
                self.set(serde_json::json!({
                    "state": "words", "tier": tier.key(),
                    "canForce": forcible(tier), "tookMs": slow_ms,
                }));
                return;
            };
            let total = tier.download_size();
            let installed = loop {
                self.set(serde_json::json!({
                    "state": "downloading", "tier": tier.key(), "model": model.name,
                    "licence": model.licence, "done": 0, "total": total,
                }));
                let keep_going = || self.current(generation) && !self.hold.load(Ordering::SeqCst);
                let mut last = Instant::now();
                let result = fetch::install(
                    tier,
                    &dir,
                    &source,
                    &mut |done, total| {
                        if last.elapsed() >= Duration::from_millis(250) {
                            last = Instant::now();
                            self.set(serde_json::json!({
                                "state": "downloading", "tier": tier.key(), "model": model.name,
                                "licence": model.licence, "done": done, "total": total,
                            }));
                        }
                    },
                    &keep_going,
                );
                match result {
                    Ok(installed) => break installed,
                    Err(Stop::Paused) => {
                        if !self.current(generation) {
                            return;
                        }
                        self.set(serde_json::json!({ "state": "waiting", "tier": tier.key(), "model": model.name }));
                        while self.current(generation) && self.hold.load(Ordering::SeqCst) {
                            std::thread::sleep(Duration::from_secs(5));
                        }
                    }
                    Err(Stop::Failed(message)) => {
                        steward_core::log_warn!("search model download failed: {message}");
                        self.set(serde_json::json!({ "state": "failed", "tier": tier.key(), "error": message }));
                        return;
                    }
                }
            };
            self.set(
                serde_json::json!({ "state": "testing", "tier": tier.key(), "model": model.name }),
            );
            let mut engine = match load(tier, &installed, &source) {
                Ok(engine) => engine,
                Err(message) => {
                    steward_core::log_warn!("search model did not load: {message}");
                    self.set(serde_json::json!({ "state": "failed", "tier": tier.key(), "error": message }));
                    return;
                }
            };
            // The same short names every time, so the verdict compares with
            // the measurements in ADR 0022. The first run warms the engine
            // up (memory, threads) and is not counted; the best of three
            // counts, because the indexer runs at idle priority and a busy
            // moment on the computer is not the model's speed.
            let samples = sample_names();
            let warm = engine.embed.embed(&samples[..8], false);
            let mut tested = warm.map(|_| ());
            let mut took = Duration::MAX;
            for attempt in 0..3 {
                if tested.is_err() || !self.current(generation) {
                    break;
                }
                if attempt > 0 {
                    if took <= SLOW_BATCH {
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(3));
                }
                // Processor time, shared by the model's threads: the
                // indexer runs at idle priority, so the clock on the wall
                // counts every other program too.
                let started = Instant::now();
                let cpu = process_cpu();
                tested = engine.embed.embed(&samples, false).map(|_| ());
                let wall = started.elapsed();
                let used = (process_cpu() - cpu) / tier.threads().max(1) as u32;
                steward_core::log_info!(
                    "self-test: {wall:?} on the clock, {used:?} of processor per thread"
                );
                took = took.min(used.min(wall));
            }
            if !self.current(generation) {
                return;
            }
            steward_core::log_info!(
                "search model {}: {} names in {:?} (best of up to three)",
                model.name,
                samples.len(),
                took
            );
            if tested.is_err() || (took > SLOW_BATCH && !anyway) {
                slow_ms = Some(took.as_millis());
                let lower = tier.lower();
                steward_core::log_warn!(
                    "search model too slow on this computer ({took:?}); trying {}",
                    lower.key()
                );
                remember(&dir, lower);
                if lower.model().is_some_and(|m| m.id != model.id) {
                    let _ = fetch::remove(&dir);
                    if lower.model().is_some() {
                        let _ = std::fs::create_dir_all(&dir); // E2-13 allow: Steward's model folder
                        remember(&dir, lower);
                    }
                }
                tier = lower;
                continue;
            }
            // "Use It Anyway" keeps the verdict, so turning it off goes back
            // to the word rules.
            if !anyway {
                remember(&dir, tier);
            }
            let stored = Index::open(index_path)
                .map(|i| i.meaning_all(&engine.model))
                .unwrap_or_default();
            if let Ok(mut vectors) = self.vectors.lock() {
                *vectors = Vectors {
                    width: engine.embed.width(),
                    ..Vectors::default()
                };
                for (id, v) in stored {
                    vectors.push(id, &v);
                }
            }
            engine.tier = tier;
            if !self.current(generation) {
                return;
            }
            if let Ok(mut slot) = self.engine.lock() {
                *slot = Some(engine);
            }
            self.set(
                serde_json::json!({ "state": "reading", "tier": tier.key(), "model": model.name }),
            );
            nudge();
            return;
        }
    }

    /// The worker's turn: embed up to [`PER_TURN`] waiting entries. Returns
    /// true when more are waiting.
    pub fn embed_some(&self, index: &mut Index, stop: &dyn Fn() -> bool) -> bool {
        for _ in 0..PER_TURN / BATCH {
            if stop() || self.hold.load(Ordering::SeqCst) {
                return true;
            }
            let Ok(mut slot) = self.engine.lock() else {
                return false;
            };
            let Some(engine) = slot.as_mut() else {
                return false;
            };
            let waiting = index.meaning_waiting(&engine.model, engine.tier.reads_text(), BATCH);
            if waiting.is_empty() {
                let model = engine.model.clone();
                let tier = engine.tier;
                drop(slot);
                self.set(serde_json::json!({
                    "state": "ready", "tier": tier.key(),
                    "model": tier.model().map(|m| m.name).unwrap_or_default(),
                    "count": index.meaning_counts(&model).0,
                }));
                return false;
            }
            let texts: Vec<String> = waiting.iter().map(|w| w.text.clone()).collect();
            let vectors = match engine.embed.embed(&texts, false) {
                Ok(v) => v,
                Err(message) => {
                    steward_core::log_warn!("search model: {message}");
                    return false;
                }
            };
            let model = engine.model.clone();
            let tier = engine.tier;
            drop(slot);
            let rows: Vec<(i64, Vec<i8>)> = waiting.iter().map(|w| w.id).zip(vectors).collect();
            if let Err(error) = index.meaning_store(&model, &rows) {
                steward_core::log_warn!("could not store vectors: {error}");
                return false;
            }
            if let Ok(mut held) = self.vectors.lock() {
                for (id, v) in &rows {
                    held.push(*id, v);
                }
            }
            let (done, total) = index.meaning_counts(&model);
            self.set(serde_json::json!({
                "state": "reading", "tier": tier.key(),
                "model": tier.model().map(|m| m.name).unwrap_or_default(),
                "done": done, "total": total,
            }));
        }
        true
    }

    /// Entry ids most like `query`, best first, with their similarity.
    pub fn search(&self, query: &str, limit: usize) -> Vec<(i64, f32)> {
        let (vector, floor) = {
            let Ok(mut slot) = self.engine.lock() else {
                return Vec::new();
            };
            let Some(engine) = slot.as_mut() else {
                return Vec::new();
            };
            let Ok(mut v) = engine.embed.embed(&[query.to_string()], true) else {
                return Vec::new();
            };
            (v.pop().unwrap_or_default(), engine.floor)
        };
        let Ok(held) = self.vectors.lock() else {
            return Vec::new();
        };
        if held.width == 0 || vector.len() != held.width {
            return Vec::new();
        }
        let mut scored: Vec<(i64, f32)> = held
            .ids
            .iter()
            .zip(held.data.chunks_exact(held.width))
            .map(|(id, v)| (*id, similarity(&vector, v)))
            .filter(|(_, s)| *s >= floor)
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(limit);
        scored
    }
}

impl Vectors {
    fn push(&mut self, id: i64, v: &[i8]) {
        if v.len() == self.width {
            self.ids.push(id);
            self.data.extend_from_slice(v);
        }
    }
}

/// Better > Standard > Light > words only.
/// Processor time used by this process so far (all its threads).
fn process_cpu() -> Duration {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
    Duration::new(
        t.tv_sec.max(0) as u64,
        t.tv_nsec.clamp(0, 999_999_999) as u32,
    )
}

/// Word rules for a reason the person may overrule with "Use It Anyway".
fn forcible(tier: Tier) -> bool {
    matches!(
        tier,
        Tier::WordsOnly(Reason::FewCores | Reason::LittleMemory | Reason::TooSlow)
    )
}

fn rank(tier: Tier) -> u8 {
    match tier {
        Tier::Better => 3,
        Tier::Standard => 2,
        Tier::Light => 1,
        Tier::WordsOnly(_) => 0,
    }
}

fn remembered(dir: &Path) -> Option<Tier> {
    std::fs::read_to_string(dir.join("tier"))
        .ok()
        .and_then(|t| Tier::from_key(t.trim()))
}

fn remember(dir: &Path, tier: Tier) {
    let made = std::fs::create_dir_all(dir); // E2-13 allow: Steward's model folder
    if made.is_ok() {
        let _ = std::fs::write(dir.join("tier"), tier.key()); // E2-13 allow: Steward's model folder
    }
}

/// The real model, or the stand-in when the files come from a test folder
/// that provides one.
fn load(tier: Tier, installed: &Installed, source: &Source) -> Result<Engine, String> {
    let model = tier.model().ok_or("no model")?;
    if let Source::Folder(dir) = source
        && dir.join("concepts.json").exists()
    {
        return Ok(Engine {
            embed: Box::new(StandIn::load(dir)?),
            model: format!("{}+stand-in", model.id),
            tier,
            floor: 0.5,
        });
    }
    let tokens = if tier.reads_text() { 128 } else { 64 };
    let embed = steward_core::meaning::embed::Model::load(
        &installed.runtime,
        &installed.weights,
        &installed.tokenizer,
        model.width,
        tier.threads(),
        tokens,
    )?;
    Ok(Engine {
        embed: Box::new(embed),
        model: model.id.to_string(),
        tier,
        floor: 0.8,
    })
}

/// Names for the self-test when the index has too few yet.
fn sample_names() -> Vec<String> {
    const NAMES: [&str; 16] = [
        "Documents / Income statement 2025.pdf",
        "Pictures / Goa 2026 / IMG_0412.jpg",
        "Downloads / Rechnung 2023 budget 4711.pdf",
        "Music / 夏の思い出.mp3",
        "Projects / steward / README.md",
        "Desktop / facture électricité mars.pdf",
        "Videos / cumpleaños de Ana.mp4",
        "Documents / 会议记录 2026-11.docx",
        "Work / quarterly report Q3 draft v2.xlsx",
        "Pictures / Screenshot 2026-12-04 222102.png",
        "Downloads / ubuntu-26.10-desktop-amd64.iso",
        "Documents / CV Muhammad 2026.pdf",
        "Music / podcast episode 42 notes.txt",
        "Archive / tax return 2024 receipts.zip",
        "School / Physik Hausaufgaben Woche 3.pdf",
        "Recipes / biryani family recipe.md",
    ];
    NAMES
        .iter()
        .cycle()
        .take(BATCH)
        .map(|s| s.to_string())
        .collect()
}
