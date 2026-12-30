// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's side of the index (Phase 3): starting `steward-indexer`,
//! reading `index.db`, folder sizes and counts, the preview outline, and
//! telling the indexer about the app's own changes.

use std::path::{Path, PathBuf};

use gettextrs::{gettext, ngettext};
use gio::prelude::*;
use serde_json::{Value, json};

use steward_core::index::Index;

use super::{Controller, dirty, later};
use crate::format;

const BUS_NAME: &str = "io.github.m_umair_khan_dev.steward.Indexer";
const OBJECT_PATH: &str = "/io/github/m_umair_khan_dev/steward/Indexer";
const INTERFACE: &str = "io.github.m_umair_khan_dev.steward.Indexer1";

#[derive(Default)]
pub struct IndexState {
    reader: Option<Index>,
    /// The indexer owns its bus name.
    pub running: bool,
    /// Folders whose card came on screen (URIs): their numbers are shown.
    seen: std::collections::HashSet<String>,
    /// Bumped on every index change, so views can refresh.
    pub generation: u64,
    /// The search model's state, as the indexer last told it (P13-T05).
    pub meaning: Value,
    /// The tier this computer would get, worked out once (ADR 0025).
    plan: std::cell::OnceCell<steward_core::meaning::Tier>,
    _watch: Option<gio::WatcherId>,
}

impl std::fmt::Debug for IndexState {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("IndexState")
            .field("running", &self.running)
            .finish()
    }
}

fn session() -> Option<gio::DBusConnection> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()
}

/// Where the indexer binary is: next to ours (development, tests), unless
/// STEWARD_INDEXER_BIN says otherwise.
fn indexer_binary() -> Option<PathBuf> {
    if let Some(bin) = std::env::var_os("STEWARD_INDEXER_BIN") {
        return Some(PathBuf::from(bin));
    }
    let sibling = std::env::current_exe()
        .ok()?
        .parent()?
        .join("steward-indexer");
    sibling.exists().then_some(sibling)
}

/// How long the bus may take to start the indexer: its own limit for
/// starting a service. At login the service can take several seconds.
const START_WAIT_MS: i32 = 120_000;

/// How asking the bus to start the indexer went.
#[derive(Debug, PartialEq, Eq)]
enum Activation {
    /// It runs (it was started, or already ran).
    Started,
    /// This system has no indexer service (development, tests): start our
    /// own copy.
    NoService,
    /// The bus gave up waiting; the indexer may still come up.
    Slow,
    Failed(String),
}

fn activation(result: &Result<glib::Variant, glib::Error>) -> Activation {
    match result {
        Ok(_) => Activation::Started,
        Err(e) if e.matches(gio::DBusError::ServiceUnknown) => Activation::NoService,
        Err(e)
            if e.matches(gio::IOErrorEnum::TimedOut)
                || e.matches(gio::DBusError::NoReply)
                || e.matches(gio::DBusError::Timeout)
                || e.matches(gio::DBusError::TimedOut) =>
        {
            Activation::Slow
        }
        Err(e) => Activation::Failed(e.message().to_string()),
    }
}

/// Starts the indexer unless it already runs, without making the window
/// wait (P14-T62): the bus is asked to start its service and answers
/// later; the name watch in `start` turns search on once the indexer is
/// on the bus. Only a system with no indexer service gets our own copy, a
/// child that ends with the app. (The window used to wait up to 7 s for
/// this at login, and took a slow start for a missing indexer.)
pub fn ensure_running() {
    let Some(bus) = session() else { return };
    bus.call(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "StartServiceByName",
        Some(&(BUS_NAME, 0u32).to_variant()),
        Some(glib::VariantTy::new("(u)").expect("type")),
        gio::DBusCallFlags::NONE,
        START_WAIT_MS,
        gio::Cancellable::NONE,
        |result| match activation(&result) {
            Activation::Started => {}
            Activation::NoService => start_child(),
            Activation::Slow => steward_core::log_info!(
                "the indexer is slow to start; search turns on when it is ready"
            ),
            Activation::Failed(message) => {
                steward_core::log_warn!("could not start the indexer: {message}")
            }
        },
    );
}

/// Our own copy of the indexer, next to our binary.
fn start_child() {
    let Some(binary) = indexer_binary() else {
        glib::g_warning!(
            "steward",
            "steward-indexer not found; search and folder sizes are off"
        );
        return;
    };
    let launcher = gio::SubprocessLauncher::new(gio::SubprocessFlags::NONE);
    launcher.setenv("STEWARD_INDEXER_CHILD", "1", true);
    if let Err(error) = launcher.spawn(&[binary.as_os_str()]) {
        glib::g_warning!("steward", "could not start {}: {error}", binary.display());
    }
}

/// Tells the indexer about paths the app just changed (it would see them
/// anyway; this makes it immediate).
pub fn notify(paths: &[PathBuf]) {
    let Some(bus) = session() else { return };
    let paths: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    if paths.is_empty() {
        return;
    }
    bus.call(
        Some(BUS_NAME),
        OBJECT_PATH,
        INTERFACE,
        "Notify",
        Some(&(paths,).to_variant()),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        2000,
        gio::Cancellable::NONE,
        |_| {},
    );
}

/// Asks the indexer for the files whose meaning is close to `words`
/// (P13-T05). The answer comes back to `meaning_found` for `query`.
/// "Remove Download" in Preferences › Optional: filters only, and the
/// model's files go (P14-T39).
pub fn remove_model() {
    let Some(bus) = session() else { return };
    bus.call(
        Some(BUS_NAME),
        OBJECT_PATH,
        INTERFACE,
        "RemoveModel",
        None,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        10_000,
        gio::Cancellable::NONE,
        |result| {
            if let Err(error) = result {
                steward_core::log_warn!("could not remove the search model: {error}");
            }
        },
    );
}

pub fn ask_meaning(words: String, query: String) {
    let Some(bus) = session() else { return };
    bus.call(
        Some(BUS_NAME),
        OBJECT_PATH,
        INTERFACE,
        "Meaning",
        Some(&(words, 50u32).to_variant()),
        Some(glib::VariantTy::new("(s)").expect("type")),
        gio::DBusCallFlags::NO_AUTO_START,
        // The first search after the model left memory waits for it to
        // load again (a few seconds for the larger models, from disk).
        30_000,
        gio::Cancellable::NONE,
        move |result| {
            let Ok(reply) = result else { return };
            let json: String = reply.child_get(0);
            let paths: Vec<PathBuf> = serde_json::from_str::<Value>(&json)
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|h| h.get("path")?.as_str().map(PathBuf::from))
                .collect();
            later(move |c| c.meaning_found(&query, paths));
        },
    );
}

/// Reads the search model's state once (the indexer just started).
fn ask_meaning_status() {
    let Some(bus) = session() else { return };
    bus.call(
        Some(BUS_NAME),
        OBJECT_PATH,
        INTERFACE,
        "Status",
        None,
        Some(glib::VariantTy::new("(s)").expect("type")),
        gio::DBusCallFlags::NO_AUTO_START,
        5000,
        gio::Cancellable::NONE,
        |result| {
            let Ok(reply) = result else { return };
            let json: String = reply.child_get(0);
            let status = serde_json::from_str::<Value>(&json).unwrap_or(Value::Null);
            // An indexer from before an update still runs the old code
            // (P14-T27): it is asked to stop, and the new one starts.
            if status["version"].as_str() != Some(env!("CARGO_PKG_VERSION"))
                && let Some(pid) = status["pid"].as_u64()
            {
                restart_indexer(pid);
                return;
            }
            let meaning = status.get("meaning").cloned().unwrap_or(Value::Null);
            later(move |c| c.meaning_changed(meaning));
        },
    );
}

/// Stops an outdated indexer and starts the installed one.
fn restart_indexer(pid: u64) {
    steward_core::log_info!("the running indexer is from another version; restarting it");
    let stopped = std::process::Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success());
    if stopped {
        glib::timeout_add_local_once(std::time::Duration::from_millis(1500), ensure_running);
    }
}

fn call(method: &str) {
    if let Some(bus) = session() {
        bus.call(
            Some(BUS_NAME),
            OBJECT_PATH,
            INTERFACE,
            method,
            None,
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            5000,
            gio::Cancellable::NONE,
            |_| {},
        );
    }
}

/// Called once from `controller::init`.
pub fn start(c: &mut Controller) {
    ensure_running();
    let watch = gio::bus_watch_name(
        gio::BusType::Session,
        BUS_NAME,
        gio::BusNameWatcherFlags::NONE,
        |_, _, _| later(|c| c.index_up(true)),
        |_, _| later(|c| c.index_up(false)),
    );
    c.index.watch_id(watch);
    if let Some(bus) = session() {
        // The newer subscribe_to_signal needs GLib 2.82+; 24.04 has 2.80 (ADR 0001).
        #[allow(deprecated)]
        bus.signal_subscribe(
            Some(BUS_NAME),
            Some(INTERFACE),
            Some("Changed"),
            Some(OBJECT_PATH),
            None,
            gio::DBusSignalFlags::NONE,
            |_, _, _, _, _, params| {
                let folders: Vec<String> = params.child_get(0);
                later(move |c| c.index_changed(&folders));
            },
        );
        #[allow(deprecated)]
        bus.signal_subscribe(
            Some(BUS_NAME),
            Some(INTERFACE),
            Some("MeaningChanged"),
            Some(OBJECT_PATH),
            None,
            gio::DBusSignalFlags::NONE,
            |_, _, _, _, _, params| {
                let json: String = params.child_get(0);
                let meaning = serde_json::from_str::<Value>(&json).unwrap_or(Value::Null);
                later(move |c| c.meaning_changed(meaning));
            },
        );
    }
}

impl IndexState {
    fn watch_id(&mut self, id: gio::WatcherId) {
        self._watch = Some(id);
    }

    /// The index, opened read-only on first use.
    pub fn reader(&mut self) -> Option<&Index> {
        if self.reader.is_none() {
            let path = Index::default_path();
            if path.exists() {
                self.reader = Index::open_read_only(&path).ok();
            }
        }
        self.reader.as_ref()
    }

    pub fn reader_ref(&self) -> Option<&Index> {
        self.reader.as_ref()
    }
}

impl Controller {
    fn index_up(&mut self, running: bool) {
        self.index.running = running;
        if running {
            ask_meaning_status();
        } else {
            self.index.meaning = Value::Null;
        }
        self.mark(dirty::COUNTS | dirty::PREVIEW | dirty::SEARCH);
    }

    fn index_changed(&mut self, folders: &[String]) {
        let _busy = steward_core::log::busy("the index changed: reading it again");
        // After a full crawl the file may be new (rebuilt): open it again.
        if folders.iter().any(|f| f == "*") {
            self.index.reader = None;
        }
        let _ = self.index.reader();
        self.index.generation += 1;
        self.search_again();
        self.mark(dirty::COUNTS | dirty::PREVIEW);
    }

    pub fn start_indexer(&mut self) {
        ensure_running();
    }

    /// Pause or resume: the setting, and the indexer told directly.
    pub fn set_index_paused(&mut self, paused: bool) {
        let _ = crate::settings::get().set_boolean("index-paused", paused);
        call(if paused { "Pause" } else { "Resume" });
        self.mark(dirty::PREFS | dirty::SEARCH);
    }

    pub fn rebuild_index(&mut self) {
        call("Rescan");
    }

    /// Adds or removes a folder the index leaves out ("+path" or "-path").
    /// The indexer restarts with the new rules.
    pub fn edit_index_exclude(&mut self, change: &str) {
        edit_folder_list("index-exclude", change);
        self.mark(dirty::PREFS);
        // It exits to pick up the new rules; start it again shortly.
        glib::timeout_add_local_once(std::time::Duration::from_millis(500), ensure_running);
    }

    /// Adds or removes a folder search by meaning leaves out ("+path" or
    /// "-path", P14-T90). The indexer applies it on its next turn.
    pub fn edit_meaning_exclude(&mut self, change: &str) {
        edit_folder_list("smart-search-exclude", change);
        self.mark(dirty::PREFS);
    }

    /// A folder card came on screen: show its numbers.
    pub fn folder_seen(&mut self, uri: &str) {
        if self.index.seen.insert(uri.to_string()) {
            let _ = self.index.reader();
            self.mark(dirty::COUNTS);
        }
    }

    /// (items, bytes) of a folder from the index, if it knows it.
    pub fn folder_numbers(&self, path: &Path) -> Option<(u64, u64)> {
        if !self.index.running {
            return None;
        }
        self.index
            .reader_ref()?
            .folder_stats(path)
            .map(|s| (s.items, s.bytes))
    }

    /// Per folder card: "N items" and the size (a dash when the index does
    /// not know it, E3-12).
    pub fn counts_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        for uri in &self.index.seen {
            let Some(path) = gio::File::for_uri(uri).path() else {
                continue;
            };
            let entry = match self.folder_numbers(&path) {
                Some((items, bytes)) => json!({
                    "count": format::items(items as u32), "size": format::size(bytes),
                    "items": items, "bytes": bytes,
                }),
                None => match self.counts.get(uri) {
                    Some(n) => json!({ "count": format::items(*n), "size": "—", "items": n }),
                    None => continue,
                },
            };
            map.insert(uri.clone(), entry);
        }
        Value::Object(map)
    }

    /// The preview pane's outline of a folder, two levels deep.
    pub fn outline_json(&self, path: &Path) -> Option<Value> {
        if !self.index.running {
            return None;
        }
        let lines = self.index.reader_ref()?.outline(path, 14);
        if lines.is_empty() {
            return None;
        }
        Some(Value::Array(
            lines
                .iter()
                .map(|l| json!({
                    "name": l.name, "path": l.path.to_string_lossy(), "depth": l.depth, "dir": l.is_dir,
                    "items": if l.is_dir { format::items(l.items as u32) } else { String::new() },
                }))
                .collect(),
        ))
    }

    fn meaning_changed(&mut self, meaning: Value) {
        let was = self.meaning_state().to_string();
        self.index.meaning = meaning;
        self.mark(dirty::PREFS);
        // The model just became usable: the open search gains its matches.
        if was != self.meaning_state() && self.meaning_usable() {
            self.search_again();
        }
    }

    fn meaning_state(&self) -> &str {
        self.index.meaning["state"].as_str().unwrap_or("off")
    }

    /// The model can answer: it is loaded (reading files or done).
    pub fn meaning_usable(&self) -> bool {
        matches!(self.meaning_state(), "reading" | "ready")
    }

    fn meaning_plan(&self) -> steward_core::meaning::Tier {
        use steward_core::meaning::{Specs, choose, folder};
        *self
            .index
            .plan
            .get_or_init(|| choose(&Specs::read(&folder())))
    }

    /// Why search uses filters only on this computer.
    fn filters_reason(reason: &str) -> String {
        match reason {
            "not-x86" => gettext(
                "Finding files by meaning needs a 64-bit Intel or AMD processor, so search uses filters only here.",
            ),
            "few-cores" => gettext(
                "This processor has too few cores for a search model, so search uses filters only. You can still choose the Lightweight model.",
            ),
            "little-memory" => gettext(
                "This computer has little memory for a search model, so search uses filters only. You can still choose the Lightweight model.",
            ),
            "little-disk" => gettext(
                "There is under 1 GB of free space for a search model, so search uses filters only.",
            ),
            _ => gettext(
                "Search reads dates, sizes and kinds from what you type. Choose a model below to also find files by meaning.",
            ),
        }
    }

    pub fn remove_smart_model(&mut self) {
        remove_model();
    }

    /// Plain words for a stretch of time, rounded.
    fn time_words(ms: u64) -> String {
        let minutes = ms / 60_000;
        if minutes < 1 {
            gettext("under a minute")
        } else if minutes < 90 {
            let n = minutes as u32;
            ngettext("about {} minute", "about {} minutes", n).replace("{}", &n.to_string())
        } else {
            let n = minutes.div_ceil(60) as u32;
            ngettext("about {} hour", "about {} hours", n).replace("{}", &n.to_string())
        }
    }

    /// The line under Plain-language search in Preferences › Optional: what
    /// turning it on will download, then how far it got (P13-T05).
    pub fn smart_status_text(&self) -> String {
        use steward_core::meaning::Tier;
        let s = crate::settings::get();
        let on = s.boolean("smart-search");
        let state = self.meaning_state().to_string();
        let m = &self.index.meaning;
        let tier = m["tier"]
            .as_str()
            .and_then(Tier::from_key)
            .unwrap_or_else(|| self.meaning_plan());
        let name = tier.model().map(|m| m.name).unwrap_or_default();
        if !on || state == "off" {
            let plan = self.meaning_plan();
            return match plan {
                Tier::WordsOnly(reason) => Self::filters_reason(reason.key()),
                _ => gettext("Also finds files by meaning: “tax papers” finds “Income statement”. Turning this on downloads {size} once: {model} ({licence}), chosen for this computer; you can choose another. It runs here, and turning this off deletes it.")
                    .replace("{size}", &format::size(plan.download_size()))
                    .replace("{model}", plan.model().map(|m| m.name).unwrap_or_default())
                    .replace("{licence}", plan.model().map(|m| m.licence).unwrap_or_default()),
            };
        }
        let number = |key: &str| m[key].as_u64().unwrap_or(0);
        // The model reads names only while indexing runs (P13-T05).
        let paused = s.boolean("index-paused");
        let waits = |text: String| {
            if paused {
                format!(
                    "{} {}",
                    text,
                    gettext(
                        "Indexing is paused, so your files are not read for meaning until it resumes."
                    )
                )
            } else {
                text
            }
        };
        let left = || {
            let ms = number("msPer64");
            let waiting = number("total").saturating_sub(number("done"));
            if ms == 0 || waiting == 0 || paused || m["readingPaused"].as_bool() == Some(true) {
                return String::new();
            }
            format!(
                " {}",
                gettext("{time} left.")
                    .replace("{time}", &Self::time_words(waiting.div_ceil(64) * ms))
            )
        };
        match state.as_str() {
            "checking" => gettext("Checking what this computer can run…"),
            "filters" => Self::filters_reason(m["reason"].as_str().unwrap_or_default()),
            "downloading" => gettext("Downloading the search model ({model}): {done} of {total}")
                .replace("{model}", name)
                .replace("{done}", &format::size(number("done")))
                .replace("{total}", &format::size(number("total"))),
            "waiting" => gettext("The download waits while this computer is on battery or a metered connection. It carries on by itself."),
            "failed" => gettext("The search model could not be fetched: {error}. Turn this off and on to try again.")
                .replace("{error}", m["error"].as_str().unwrap_or_default()),
            "testing" => gettext("Testing the search model on this computer…"),
            // Nothing listed yet (a new or paused index): not "0 of 0".
            "reading" if number("total") == 0 => waits(gettext(
                "The search model is ready and waits for the search index to list your files."
            )),
            "reading" if m["readingPaused"].as_bool() == Some(true) => gettext("Reading is paused: {done} of {total} names read. Search uses what is read.")
                .replace("{done}", &number("done").to_string())
                .replace("{total}", &number("total").to_string()),
            "reading" => waits(gettext("Reading your files’ names for meaning: {done} of {total}. Search already uses what is read.")
                .replace("{done}", &number("done").to_string())
                .replace("{total}", &number("total").to_string()) + &left()),
            "ready" => waits(gettext("Ready: search also finds files by meaning ({model}, on this computer).")
                .replace("{model}", name)),
            _ => String::new(),
        }
    }

    /// The choices under Plain-language search, each with how it fits this
    /// computer (ADR 0025, amended 2026-12-18), and the buttons beside them.
    pub fn smart_json(&self) -> Value {
        use steward_core::meaning::{Tier, fetch, folder};
        let s = crate::settings::get();
        let m = &self.index.meaning;
        let choice = s.string("smart-search-model").to_string();
        let state = self.meaning_state();
        // The tile shown as chosen: the person's choice, or, on Automatic,
        // what the indexer picked.
        let current = match choice.as_str() {
            "auto" => match (state, m["tier"].as_str()) {
                ("filters", _) => "filters".to_string(),
                (_, Some(tier)) if Tier::from_key(tier).is_some_and(|t| t.model().is_some()) => {
                    tier.to_string()
                }
                _ => m["recommended"]
                    .as_str()
                    .filter(|t| !t.starts_with("words"))
                    .unwrap_or("filters")
                    .to_string(),
            },
            other => other.to_string(),
        };
        let fit_label = |key: &str| -> (String, String) {
            let fit = m["fits"][key].as_str().unwrap_or("");
            let label = match fit {
                "recommended" => gettext("Recommended"),
                "fits" => gettext("Fits this computer"),
                "heavy" => gettext("May be slow here"),
                f if f.starts_with("unsupported") => gettext("Can’t run here"),
                _ => String::new(),
            };
            (fit.split(':').next().unwrap_or("").to_string(), label)
        };
        let size = |tier: Tier| format::size(tier.download_size());
        let option = |key: &str, title: String, text: String, size: String| {
            let (fit, label) = if key == "filters" {
                ("fits".to_string(), gettext("No download"))
            } else {
                fit_label(key)
            };
            let enabled = fit != "unsupported";
            json!({
                "key": key, "title": title, "text": text, "size": size,
                "fit": fit, "fitLabel": label,
                "selected": current == key,
                "enabled": enabled,
            })
        };
        let options = vec![
            option(
                "filters",
                gettext("Filters only"),
                gettext("Reads dates, sizes and kinds from what you type."),
                String::new(),
            ),
            option(
                "light",
                gettext("Lightweight"),
                gettext("Finds files by meaning from their names. Gentle on older computers."),
                size(Tier::Light),
            ),
            option(
                "standard",
                gettext("Standard"),
                gettext("Also reads the text inside documents."),
                size(Tier::Standard),
            ),
            option(
                "better",
                gettext("Thorough"),
                gettext("A larger model that matches meaning more closely."),
                size(Tier::Better),
            ),
        ];
        let usable = self.meaning_usable();
        let slow = usable && m["slow"].as_bool() == Some(true);
        let tier = m["tier"].as_str().unwrap_or("");
        let slow_note = if !slow {
            String::new()
        } else if tier == "light" {
            gettext(
                "The model is slow on this computer, so reading your files takes a while. Search works meanwhile, and you can pause reading.",
            )
        } else {
            gettext("This model is slow on this computer. Lightweight reads faster.")
        };
        let files = fetch::size_on_disk(&folder());
        json!({
            "choice": choice,
            "options": options,
            "slowNote": slow_note,
            "switchLight": slow && tier != "light",
            "canPause": usable && state == "reading" && m["readingPaused"].as_bool() != Some(true),
            "canResume": usable && m["readingPaused"].as_bool() == Some(true),
            // Filters only keeps the model's files until they are removed.
            "removeSize": if state == "filters" && files > 0 { format::size(files) } else { String::new() },
        })
    }

    /// How far the search model has got (0–1), or -1 when there is no
    /// number to show (P14-T27).
    pub fn smart_progress(&self) -> f64 {
        let m = &self.index.meaning;
        let on = crate::settings::get().boolean("smart-search");
        match (on, self.meaning_state()) {
            (true, "downloading" | "reading") => {
                let total = m["total"].as_f64().unwrap_or(0.0);
                if total > 0.0 {
                    (m["done"].as_f64().unwrap_or(0.0) / total).clamp(0.0, 1.0)
                } else {
                    -1.0
                }
            }
            _ => -1.0,
        }
    }

    /// The search model is working on something.
    pub fn smart_busy(&self) -> bool {
        let s = crate::settings::get();
        // Reading stops while indexing or reading is paused, and there is
        // nothing to read before the index lists files: no moving bar then.
        if self.meaning_state() == "reading"
            && (s.boolean("index-paused")
                || s.boolean("smart-search-paused")
                || self.index.meaning["total"].as_u64().unwrap_or(0) == 0)
        {
            return false;
        }
        s.boolean("smart-search")
            && matches!(
                self.meaning_state(),
                "checking" | "downloading" | "testing" | "reading"
            )
    }

    pub fn index_status_text(&self) -> String {
        if self.index.running {
            String::new()
        } else {
            gettext("The search index is not running.")
        }
    }

    #[cfg(feature = "e2e")]
    pub fn index_test_json(&self) -> Value {
        json!({
            "running": self.index.running,
            "generation": self.index.generation,
            "open": self.index.reader_ref().is_some(),
            "meaning": self.index.meaning,
            "plan": self.meaning_plan().key(),
        })
    }
}

/// "+path" adds a folder to a list setting (with `~` expanded), "-path"
/// removes it.
fn edit_folder_list(key: &str, change: &str) {
    let s = crate::settings::get();
    let mut list: Vec<String> = s.strv(key).iter().map(|x| x.to_string()).collect();
    if let Some(path) = change.strip_prefix('+') {
        // One spelling per folder, as the index stores paths: absolute (a
        // relative path is taken from the home), no trailing "/" or "./".
        let typed = path.trim();
        let path = if typed.is_empty() {
            String::new()
        } else {
            let home = glib::home_dir();
            crate::paths::expand(typed, Some(&home))
                .components()
                .collect::<std::path::PathBuf>()
                .display()
                .to_string()
        };
        if !path.is_empty() && !list.contains(&path) {
            list.push(path);
        }
    } else if let Some(path) = change.strip_prefix('-') {
        list.retain(|x| x != path);
    }
    let refs: Vec<&str> = list.iter().map(String::as_str).collect();
    let _ = s.set_strv(key, refs.as_slice());
}

#[cfg(test)]
mod tests {
    use super::{Activation, activation};

    fn failed(error: glib::Error) -> Activation {
        activation(&Err(error))
    }

    #[test]
    fn the_bus_answer_decides_what_happens_next() {
        assert_eq!(
            activation(&Ok(glib::Variant::from((1u32,)))),
            Activation::Started
        );
        // No service file: our own copy.
        assert_eq!(
            failed(glib::Error::new(gio::DBusError::ServiceUnknown, "none")),
            Activation::NoService
        );
        // Slow at login: wait for it; never a second copy.
        for slow in [
            glib::Error::new(gio::IOErrorEnum::TimedOut, "slow"),
            glib::Error::new(gio::DBusError::NoReply, "slow"),
            glib::Error::new(gio::DBusError::Timeout, "slow"),
            glib::Error::new(gio::DBusError::TimedOut, "slow"),
        ] {
            assert_eq!(failed(slow), Activation::Slow);
        }
        assert_eq!(
            failed(glib::Error::new(gio::DBusError::SpawnChildExited, "exit 1")),
            Activation::Failed("exit 1".into())
        );
    }
}
