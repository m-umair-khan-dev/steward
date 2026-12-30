// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search by meaning in the indexer (P13-T05, ADR 0025). When
//! Plain-language search is on, a thread reads the computer, picks a tier,
//! fetches its files (pausing on battery or a metered connection) and times
//! the model on sample names. The person's choice in Preferences decides
//! the model; the timing only advises (ADR 0025). Then the worker
//! embeds the index a batch at a time after its other work, and `Meaning`
//! on D-Bus answers queries from the vectors, mapped from a file beside the
//! index (`held`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use steward_core::index::{Index, MeaningScope, Waiting};
use steward_core::meaning::embed::{Embed, StandIn, similarity};
use steward_core::meaning::fetch::{self, Installed, Source, Stop};
use steward_core::meaning::{Choice, Fit, Reason, Specs, Tier, choose, fit, folder};

use crate::held::{Held, SNAPSHOT_AFTER};

/// Entries embedded per batch; the self-test times one batch.
pub const BATCH: usize = 64;
/// Entries embedded per turn of the worker, so a crawl never waits long.
const PER_TURN: usize = 2048;
/// A batch slower than this is called slow in Preferences (10,000 names
/// would then take over five minutes in the background).
const SLOW_BATCH: Duration = Duration::from_secs(2);

/// With nothing left to read and no search for this long, the model leaves
/// memory (P14-T91): its weights and working memory are most of the
/// indexer's (measured: about 470 MB of 1.1 GB with the Better model). The
/// next search loads it again, which takes about a second.
/// `STEWARD_MEANING_IDLE_S` changes it (tests).
/// How often [`Meaning::unload_if_idle`] runs: every half minute, or
/// sooner when the idle time is shorter.
pub fn idle_check_every() -> Duration {
    idle_unload()
        .min(Duration::from_secs(30))
        .max(Duration::from_secs(1))
}

fn idle_unload() -> Duration {
    std::env::var("STEWARD_MEANING_IDLE_S")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs)
        .unwrap_or(Duration::from_secs(15 * 60))
}

/// Everything about the model the indexer shares between its threads.
pub struct Meaning {
    /// Plain-language search is on.
    pub enabled: AtomicBool,
    /// Bumped on every switch, so an older preparation stops.
    generation: AtomicU64,
    /// What Preferences shows, as the Status JSON's "meaning".
    state: Mutex<serde_json::Value>,
    engine: Mutex<Option<Engine>>,
    vectors: Mutex<Held>,
    /// The vectors' file (P14-T93), beside the index.
    vectors_file: Mutex<Option<PathBuf>>,
    /// On battery with the pause setting, or on a metered connection.
    pub hold: AtomicBool,
    /// "Pause Reading" in Preferences.
    reading_paused: AtomicBool,
    /// The person's choice (`smart-search-model`): auto, filters, light,
    /// standard or better.
    pub choice: Mutex<String>,
    /// Added to every state: how each model fits this computer, and the
    /// self-test's time.
    facts: Mutex<serde_json::Value>,
    /// What the model reads (P14-T90).
    scope: Mutex<Scope>,
    /// How to load the model again after it left memory while idle.
    reload: Mutex<Option<Reload>>,
    /// The last search or reading.
    used: Mutex<Instant>,
}

/// What loading the model again needs (P14-T91).
struct Reload {
    tier: Tier,
    installed: Installed,
    source: Source,
    /// The model's id, as vectors are stored under it.
    model: String,
    /// Numbers per vector.
    width: usize,
}

/// What the model reads. Each entry is checked as the model reaches it;
/// the whole index only at start and when the person's list changes.
struct Scope {
    scope: MeaningScope,
    /// Everything is checked again on the next turn (at start, and when the
    /// person's list changes).
    again: bool,
}

struct Engine {
    embed: Box<dyn Embed>,
    model: String,
    tier: Tier,
    /// Similarity a hit must reach.
    floor: f32,
}

impl Meaning {
    pub fn new() -> Meaning {
        Meaning {
            enabled: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            state: Mutex::new(serde_json::json!({ "state": "off" })),
            engine: Mutex::new(None),
            vectors: Mutex::new(Held::default()),
            vectors_file: Mutex::new(None),
            hold: AtomicBool::new(false),
            reading_paused: AtomicBool::new(false),
            choice: Mutex::new("auto".into()),
            facts: Mutex::new(serde_json::json!({})),
            scope: Mutex::new(Scope {
                scope: MeaningScope::for_home(&glib::home_dir()),
                again: true,
            }),
            reload: Mutex::new(None),
            used: Mutex::new(Instant::now()),
        }
    }

    fn touch(&self) {
        if let Ok(mut used) = self.used.lock() {
            *used = Instant::now();
        }
    }

    /// Called every half minute: the model leaves memory when the reading
    /// is done and nobody searched for [`idle_unload`]. The vectors stay,
    /// so the next search only waits for the model.
    pub fn unload_if_idle(&self) {
        let idle = self.used.lock().map(|u| u.elapsed()).unwrap_or_default();
        if idle < idle_unload() || self.status()["state"].as_str() != Some("ready") {
            return;
        }
        let Ok(mut engine) = self.engine.lock() else {
            return;
        };
        if engine.is_none() || !self.reload.lock().is_ok_and(|r| r.is_some()) {
            return;
        }
        *engine = None;
        drop(engine);
        steward_core::log_info!("search model left memory after {idle:?} idle");
        let mut state = self.status();
        state["loaded"] = false.into();
        self.set(state);
    }

    /// The model, loaded again if it left memory while idle. `None` when
    /// there is no model, or it failed to load.
    fn engine(&self) -> Option<std::sync::MutexGuard<'_, Option<Engine>>> {
        let mut slot = self.engine.lock().ok()?;
        if slot.is_some() {
            return Some(slot);
        }
        let reload = self.reload.lock().ok()?;
        let reload = reload.as_ref()?;
        let started = Instant::now();
        match load(reload.tier, &reload.installed, &reload.source) {
            Ok(engine) => {
                steward_core::log_info!("search model loaded again in {:?}", started.elapsed());
                *slot = Some(engine);
                let mut state = self.status();
                if let Some(map) = state.as_object_mut() {
                    map.remove("loaded");
                }
                self.set(state);
                Some(slot)
            }
            Err(message) => {
                steward_core::log_warn!("search model did not load again: {message}");
                None
            }
        }
    }

    /// The person's "Leave out of search by meaning" list changed.
    pub fn set_leave_out(&self, folders: Vec<PathBuf>) {
        // Compared as the index stores paths: no trailing "/" (the list may
        // have been written by hand with dconf or gsettings).
        let folders: Vec<PathBuf> = folders
            .iter()
            .filter(|f| f.is_absolute())
            .map(|f| f.components().collect())
            .collect();
        if let Ok(mut scope) = self.scope.lock()
            && scope.scope.leave_out != folders
        {
            scope.scope.leave_out = folders;
            scope.again = true;
        }
    }

    /// Keeps the index to what the model reads. At start and when the
    /// person's list changed, every entry is checked; when software folders
    /// appear or go, only those folders. Vectors of entries now left out
    /// go, from the index and from the vectors' file. New entries are
    /// checked as the model reaches them ([`Meaning::readable`]).
    fn keep_to_scope(&self, index: &mut Index) {
        let Ok(mut scope) = self.scope.lock() else {
            return;
        };
        let software = index.meaning_software();
        let started = Instant::now();
        let dropped = if scope.again {
            scope.scope.software = software;
            let result = index
                .meaning_scope_reset()
                .and_then(|()| index.meaning_apply_scope(&scope.scope));
            match result {
                Ok((left_out, dropped)) => {
                    scope.again = false;
                    steward_core::log_info!(
                        "search by meaning leaves out {left_out} entries (software, code, caches, system and chosen folders; {} software folders), checked in {:?}",
                        scope.scope.software.len(),
                        started.elapsed()
                    );
                    dropped
                }
                Err(error) => {
                    steward_core::log_warn!(
                        "could not apply what search by meaning reads: {error}"
                    );
                    return;
                }
            }
        } else if software != scope.scope.software {
            let added: Vec<String> = software
                .iter()
                .filter(|f| !scope.scope.software.contains(f))
                .cloned()
                .collect();
            let removed: Vec<String> = scope
                .scope
                .software
                .iter()
                .filter(|f| !software.contains(f))
                .cloned()
                .collect();
            match index.meaning_scope_under(&added, &removed) {
                Ok(dropped) => {
                    scope.scope.software = software;
                    dropped
                }
                Err(error) => {
                    steward_core::log_warn!(
                        "could not apply what search by meaning reads: {error}"
                    );
                    return;
                }
            }
        } else {
            0
        };
        drop(scope);
        if dropped > 0 {
            self.reload_vectors(index);
        }
    }

    /// Of these waiting entries, the ones the model reads. The others are
    /// marked as left out, so they are not offered again.
    fn readable(&self, index: &mut Index, waiting: Vec<Waiting>) -> Vec<Waiting> {
        let Ok(scope) = self.scope.lock() else {
            return waiting;
        };
        let (out, keep): (Vec<Waiting>, Vec<Waiting>) = waiting
            .into_iter()
            .partition(|w| scope.scope.leaves_out(&w.path, &w.name, &w.kind));
        drop(scope);
        if !out.is_empty() {
            let ids: Vec<i64> = out.iter().map(|w| w.id).collect();
            if let Err(error) = index.meaning_skip(&ids) {
                steward_core::log_warn!(
                    "could not leave entries out of search by meaning: {error}"
                );
            }
        }
        keep
    }

    /// The vectors in memory and in their file, again from the index. Works
    /// with the model loaded or left memory while idle.
    fn reload_vectors(&self, index: &Index) {
        let loaded = self
            .engine
            .lock()
            .ok()
            .and_then(|e| e.as_ref().map(|e| (e.model.clone(), e.embed.width())));
        let Some((model, width)) = loaded.or_else(|| {
            self.reload
                .lock()
                .ok()
                .and_then(|r| r.as_ref().map(|r| (r.model.clone(), r.width)))
        }) else {
            return;
        };
        self.hold_vectors(index.meaning_all(&model), width, &|| {
            self.enabled.load(Ordering::SeqCst)
        });
    }

    pub fn status(&self) -> serde_json::Value {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set(&self, mut value: serde_json::Value) {
        if let (Some(map), Ok(facts)) = (value.as_object_mut(), self.facts.lock())
            && let Some(facts) = facts.as_object()
        {
            for (key, fact) in facts {
                map.entry(key.clone()).or_insert_with(|| fact.clone());
            }
            if map.get("state").and_then(|s| s.as_str()) != Some("off") {
                map.insert(
                    "readingPaused".into(),
                    self.reading_paused.load(Ordering::SeqCst).into(),
                );
            }
        }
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

    /// The model is in memory now (a search answers at once).
    pub fn loaded(&self) -> bool {
        self.engine.lock().is_ok_and(|e| e.is_some())
    }

    /// A model is loaded, or left memory while idle and can come back.
    pub fn ready(&self) -> bool {
        self.engine.lock().is_ok_and(|e| e.is_some())
            || self.reload.lock().is_ok_and(|r| r.is_some())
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
            if let Ok(mut reload) = self.reload.lock() {
                *reload = None;
            }
            if let Ok(mut engine) = self.engine.lock() {
                *engine = None;
            }
            // Under the vectors' lock: a preparation still running writes
            // the file only while it holds it, and checks first.
            if let Ok(mut vectors) = self.vectors.lock() {
                *vectors = Held::default();
                Held::remove_file(&vectors_file(&index_path));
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
        if let Ok(mut file) = self.vectors_file.lock() {
            *file = Some(vectors_file(&index_path));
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
        let specs = Specs::read(&dir);
        let recommended = choose(&specs);
        let choice = Choice::parse(&self.choice.lock().map(|c| c.clone()).unwrap_or_default());
        // What Preferences shows beside each choice: advice, except where
        // a model cannot run at all (ADR 0025, amended 2026-12-18).
        let fits: serde_json::Map<String, serde_json::Value> =
            [Tier::Light, Tier::Standard, Tier::Better]
                .into_iter()
                .map(|t| (t.key().to_string(), fit(t, &specs).key().into()))
                .collect();
        if let Ok(mut facts) = self.facts.lock() {
            *facts = serde_json::json!({
                "recommended": recommended.key(),
                "fits": fits,
                "sizes": {
                    "light": Tier::Light.download_size(),
                    "standard": Tier::Standard.download_size(),
                    "better": Tier::Better.download_size(),
                },
            });
        }
        self.set(serde_json::json!({ "state": "checking" }));
        let tier = match choice {
            Choice::Auto => recommended,
            Choice::Filters => Tier::WordsOnly(Reason::Chosen),
            Choice::Tier(tier) => match fit(tier, &specs) {
                Fit::Unsupported(reason) => Tier::WordsOnly(reason),
                _ => tier,
            },
        };
        let Some(model) = tier.model() else {
            // Filters only: the model stops, but its files stay, so going
            // back to it needs no second download ("Remove Download" in
            // Preferences deletes them).
            self.unload();
            let reason = match tier {
                Tier::WordsOnly(reason) => reason.key(),
                _ => "",
            };
            self.set(serde_json::json!({ "state": "filters", "reason": reason }));
            return;
        };
        if !self.current(generation) {
            return;
        }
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
        // Only the chosen model is kept.
        fetch::remove_others(&dir, model);
        self.set(
            serde_json::json!({ "state": "testing", "tier": tier.key(), "model": model.name }),
        );
        let mut engine = match load(tier, &installed, &source) {
            Ok(engine) => engine,
            Err(message) => {
                steward_core::log_warn!("search model did not load: {message}");
                self.set(
                    serde_json::json!({ "state": "failed", "tier": tier.key(), "error": message }),
                );
                return;
            }
        };
        // The speed test advises and never switches: the person chose this
        // model, and Preferences says when another would be faster.
        let took = self.self_test(&mut engine, tier, generation);
        if !self.current(generation) {
            return;
        }
        let Some(took) = took else {
            self.set(serde_json::json!({ "state": "failed", "tier": tier.key(), "error": "the model did not run" }));
            return;
        };
        steward_core::log_info!(
            "search model {}: {BATCH} names in {took:?} (best of up to three)",
            model.name
        );
        if let Ok(mut facts) = self.facts.lock() {
            facts["msPer64"] = (took.as_millis() as u64).into();
            facts["slow"] = (took > SLOW_BATCH).into();
        }
        engine.tier = tier;
        if !self.current(generation) {
            return;
        }
        let stored = Index::open(index_path)
            .map(|mut i| {
                self.keep_to_scope(&mut i);
                i.meaning_all(&engine.model)
            })
            .unwrap_or_default();
        // Not if the switch went off or another model was chosen meanwhile.
        if !self.hold_vectors(stored, engine.embed.width(), &|| self.current(generation)) {
            return;
        }
        if let Ok(mut reload) = self.reload.lock() {
            *reload = Some(Reload {
                tier,
                installed: installed.clone(),
                source: source.clone(),
                model: engine.model.clone(),
                width: engine.embed.width(),
            });
        }
        if let Ok(mut slot) = self.engine.lock() {
            *slot = Some(engine);
        }
        self.touch();
        self.set(
            serde_json::json!({ "state": "reading", "tier": tier.key(), "model": model.name }),
        );
        nudge();
    }

    /// Time one batch of sample names: the best of up to three, after a
    /// warm-up. `None` when the model fails to run.
    fn self_test(&self, engine: &mut Engine, tier: Tier, generation: u64) -> Option<Duration> {
        if let Some(ms) = std::env::var("STEWARD_MEANING_SELFTEST_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            return Some(Duration::from_millis(ms));
        }
        let samples = sample_names();
        engine.embed.embed(&samples[..8], false).ok()?;
        let mut took = Duration::MAX;
        for attempt in 0..3 {
            if !self.current(generation) {
                break;
            }
            if attempt > 0 {
                if took <= SLOW_BATCH {
                    break;
                }
                std::thread::sleep(Duration::from_secs(3));
            }
            // Processor time, shared by the model's threads: the indexer
            // runs at idle priority, so the clock on the wall counts every
            // other program too.
            let started = Instant::now();
            let cpu = process_cpu();
            engine.embed.embed(&samples, false).ok()?;
            let wall = started.elapsed();
            let used = (process_cpu() - cpu) / tier.threads().max(1) as u32;
            steward_core::log_info!(
                "self-test: {wall:?} on the clock, {used:?} of processor per thread"
            );
            took = took.min(used.min(wall));
        }
        Some(took)
    }

    /// The model stops; its files stay.
    fn unload(&self) {
        if let Ok(mut reload) = self.reload.lock() {
            *reload = None;
        }
        if let Ok(mut engine) = self.engine.lock() {
            *engine = None;
        }
        if let Ok(mut vectors) = self.vectors.lock() {
            *vectors = Held::default();
        }
    }

    /// "Remove Download": the model, its files and its vectors go; the
    /// filters stay. The caller switches the choice to filters.
    pub fn remove_download(&self, index_path: &Path) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.unload();
        if let Ok(_vectors) = self.vectors.lock() {
            Held::remove_file(&vectors_file(index_path));
        }
        if let Ok(mut index) = Index::open(index_path) {
            let _ = index.meaning_clear();
        }
        if let Err(error) = fetch::remove(&folder()) {
            steward_core::log_warn!("could not remove the search model: {error}");
        }
        if let Ok(mut facts) = self.facts.lock()
            && let Some(map) = facts.as_object_mut()
        {
            map.remove("msPer64");
            map.remove("slow");
        }
        self.set(serde_json::json!({ "state": "filters", "reason": "chosen" }));
    }

    /// "Pause Reading" in Preferences: the model stays loaded and reads
    /// nothing until resumed.
    pub fn pause_reading(&self, paused: bool) {
        self.reading_paused.store(paused, Ordering::SeqCst);
        // The same state again, told with the new "readingPaused".
        let state = self.status();
        if state["state"].as_str() != Some("off") {
            self.set(state);
        }
    }

    /// The worker leaves the model alone: on battery, on a metered
    /// connection, or paused in Preferences.
    pub fn holding(&self) -> bool {
        self.hold.load(Ordering::SeqCst) || self.reading_paused.load(Ordering::SeqCst)
    }

    /// The worker's turn: embed up to [`PER_TURN`] waiting entries. Returns
    /// true when more are waiting.
    pub fn embed_some(&self, index: &mut Index, stop: &dyn Fn() -> bool) -> bool {
        self.keep_to_scope(index);
        for _ in 0..PER_TURN / BATCH {
            if stop() || self.holding() {
                return true;
            }
            // What waits, without the entries the model leaves out (marked
            // here, so they are not offered again). Left memory while idle:
            // the model comes back only if something is left to read.
            let Some((model, text)) =
                self.engine
                    .lock()
                    .ok()
                    .and_then(|e| e.as_ref().map(|e| (e.model.clone(), e.tier.reads_text())))
                    .or_else(|| {
                        self.reload.lock().ok().and_then(|r| {
                            r.as_ref().map(|r| (r.model.clone(), r.tier.reads_text()))
                        })
                    })
            else {
                return false;
            };
            let offered = index.meaning_waiting(&model, text, BATCH);
            let any = !offered.is_empty();
            let waiting = self.readable(index, offered);
            if waiting.is_empty() && any {
                // A batch of software and the like: the next one.
                continue;
            }
            let unloaded = self.engine.lock().is_ok_and(|e| e.is_none());
            if unloaded && waiting.is_empty() {
                return false;
            }
            let Some(mut slot) = self.engine() else {
                return false;
            };
            let Some(engine) = slot.as_mut() else {
                return false;
            };
            self.touch();
            if waiting.is_empty() {
                let model = engine.model.clone();
                let tier = engine.tier;
                drop(slot);
                if let Ok(mut held) = self.vectors.lock() {
                    held.snapshot();
                }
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
                // Another model may have taken the vectors' place meanwhile.
                let width = held.width;
                for (id, v) in rows.iter().filter(|(_, v)| v.len() == width) {
                    held.push(*id, v);
                }
                if held.waiting() >= SNAPSHOT_AFTER {
                    held.snapshot();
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
        self.touch();
        let (vector, floor) = {
            let Some(mut slot) = self.engine() else {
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
        let mut scored: Vec<(i64, f32)> = Vec::new();
        held.each(|id, v| {
            let score = similarity(&vector, v);
            if score >= floor {
                scored.push((id, score));
            }
        });
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(limit);
        scored
    }
}

impl Meaning {
    /// These vectors, written to the vectors' file and mapped from it, if
    /// `still()` holds once the vectors' lock is taken. The file is only
    /// written under that lock, so two writers never meet. Returns whether
    /// they were taken.
    fn hold_vectors(
        &self,
        stored: Vec<(i64, Vec<i8>)>,
        width: usize,
        still: &dyn Fn() -> bool,
    ) -> bool {
        let file = self.vectors_file.lock().ok().and_then(|f| f.clone());
        let Ok(mut vectors) = self.vectors.lock() else {
            return false;
        };
        if !still() {
            return false;
        }
        let mut held = Held::new(width, file);
        for (id, v) in stored {
            held.push(id, &v);
        }
        held.snapshot();
        *vectors = held;
        true
    }
}

/// The vectors' file, beside the index.
fn vectors_file(index_path: &Path) -> PathBuf {
    index_path.with_file_name("meaning-vectors.bin")
}

/// Processor time used by this process so far (all its threads).
fn process_cpu() -> Duration {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
    Duration::new(
        t.tv_sec.max(0) as u64,
        t.tv_nsec.clamp(0, 999_999_999) as u32,
    )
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
        &installed.graph,
        &installed.tokenizer,
        model.width,
        tier.threads(),
        tokens,
        model.trailing_space,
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
