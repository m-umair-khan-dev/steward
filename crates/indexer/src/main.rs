// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! steward-indexer: keeps `index.db` up to date (DESIGN.md §7.1, Phase 3).
//!
//! - Crawls the roots at idle priority, then watches the folders a person
//!   works in (GIO file monitors, i.e. inotify; see `watches`). Hidden
//!   folders and build output are crawled again every half hour instead.
//!   Folders past the watch limit wait for room, re-crawled on a timer.
//! - Is the only writer of the index; the app reads it.
//! - D-Bus `io.github.m_umair_khan_dev.steward.Indexer1` at `/io/github/m_umair_khan_dev/steward/Indexer`: Status, Pause,
//!   Resume, Rescan, WaitIdle, Notify (the app's own changes), and the
//!   signal Changed(folders).
//! - Reads the text of documents for search inside files (P7-T09), each in
//!   a `bwrap` sandbox: this same program started as `steward-indexer extract
//!   FILE` inside it. Only under Home, plus folders the user adds.
//! - Reads the same settings as the app (roots, exclusions, pause, pause on
//!   battery). Started by the app in development; a systemd user service and
//!   D-Bus activation once installed.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gio::prelude::*;

use steward_core::extract::{self, Sandbox};
use steward_core::index::{Index, Rules};

mod held;
mod meaning;
mod watches;

use watches::{Stop, Watches};

const BUS_NAME: &str = "io.github.m_umair_khan_dev.steward.Indexer";
const OBJECT_PATH: &str = "/io/github/m_umair_khan_dev/steward/Indexer";
const INTERFACE: &str = r#"
<node>
  <interface name="io.github.m_umair_khan_dev.steward.Indexer1">
    <method name="Status"><arg type="s" name="json" direction="out"/></method>
    <method name="Pause"/>
    <method name="Resume"/>
    <method name="Rescan"/>
    <method name="WaitIdle">
      <arg type="u" name="timeout_ms" direction="in"/><arg type="b" name="idle" direction="out"/>
    </method>
    <method name="Notify"><arg type="as" name="paths" direction="in"/></method>
    <method name="RemoveModel"/>
    <method name="Meaning">
      <arg type="s" name="query" direction="in"/>
      <arg type="u" name="limit" direction="in"/>
      <arg type="s" name="json" direction="out"/>
    </method>
    <signal name="Changed"><arg type="as" name="folders"/></signal>
    <signal name="MeaningChanged"><arg type="s" name="json"/></signal>
  </interface>
</node>"#;

/// Folders changed in a burst are refreshed together after this pause.
const SETTLE: Duration = Duration::from_millis(150);
/// A burst of changes is handled after at most this long, even if it goes on.
const MAX_WAIT: Duration = Duration::from_secs(2);
/// A folder is refreshed at most this often; changes in between wait.
const COOLDOWN: Duration = Duration::from_secs(5);
/// Quiet folders (see `quiet`) are not watched; a quick crawl this often
/// keeps them, and anything missed, up to date.
const QUICK_EVERY: Duration = Duration::from_secs(30 * 60);
/// While some folders wait for room under the watch limit, everything is
/// re-crawled this often.
const POLL_EVERY: Duration = Duration::from_secs(15 * 60);

enum Work {
    Crawl,
    Refresh(PathBuf),
    /// Embed waiting entries for search by meaning (P13-T05).
    Meaning,
}

/// What the worker shares with the main thread.
struct Shared {
    state: Mutex<&'static str>,
    counts: Mutex<(u64, u64)>,
    /// Files whose text was read: (ok, failed, timeout).
    contents: Mutex<(u64, u64, u64)>,
    complete: AtomicBool,
    /// Paused by the user (setting).
    paused: AtomicBool,
    /// On battery (and the setting allows it): names and sizes only, the
    /// text inside documents waits for the charger (P11-T09).
    light: AtomicBool,
    /// Work queued or running.
    busy: AtomicUsize,
    /// A crawl stopped by Pause, to finish on Resume.
    crawl_owed: AtomicBool,
    /// Search by meaning (P13-T05).
    meaning: Arc<meaning::Meaning>,
}

struct Main {
    shared: Arc<Shared>,
    jobs: Sender<Work>,
    connection: Option<gio::DBusConnection>,
    /// The roots, to tell which folders are hidden below them.
    roots: Vec<PathBuf>,
    watches: Watches<gio::FileMonitor>,
    /// The re-crawl timer, while some folders wait for room.
    poll: Option<glib::SourceId>,
    pending: HashSet<PathBuf>,
    /// When the oldest pending change came in.
    pending_since: Option<Instant>,
    /// When each folder was last sent for a refresh.
    refreshed: HashMap<PathBuf, Instant>,
    settle: Option<glib::SourceId>,
    settings: gio::Settings,
    on_battery: bool,
    /// The index, read-only, for turning vector hits into paths.
    reader: Option<Index>,
    index_path: PathBuf,
}

thread_local! {
    static MAIN: RefCell<Option<Main>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Main) -> R) -> Option<R> {
    MAIN.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn settings() -> gio::Settings {
    #[cfg(any(debug_assertions, feature = "e2e"))]
    {
        let dir = concat!(env!("OUT_DIR"), "/schemas");
        let parent = gio::SettingsSchemaSource::default();
        if let Ok(source) = gio::SettingsSchemaSource::from_directory(dir, parent.as_ref(), false)
            && let Some(schema) = source.lookup(steward_core::APP_ID, false)
        {
            return gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None);
        }
    }
    gio::Settings::new(steward_core::APP_ID)
}

fn roots_and_rules(settings: &gio::Settings) -> (Vec<PathBuf>, Rules) {
    let home = glib::home_dir();
    let mut roots: Vec<PathBuf> = settings
        .strv("index-roots")
        .iter()
        .map(|r| PathBuf::from(r.as_str()))
        .collect();
    if roots.is_empty() {
        roots.push(home.clone());
    }
    let mut rules = Rules::for_home(&home);
    rules.exclude.extend(
        settings
            .strv("index-exclude")
            .iter()
            .map(|r| PathBuf::from(r.as_str())),
    );
    (roots, rules)
}

// --- the worker -------------------------------------------------------------------------

fn worker(
    mut index: Index,
    jobs: Receiver<Work>,
    shared: Arc<Shared>,
    roots: Vec<PathBuf>,
    rules: Rules,
    sandbox: Option<Sandbox>,
    content: Vec<PathBuf>,
) {
    let set_state = |s: &'static str| {
        if let Ok(mut state) = shared.state.lock() {
            *state = s;
        }
    };
    for job in jobs {
        // Where new text may be waiting: everywhere after a crawl, only the
        // refreshed folder after a refresh (P11-T07).
        let mut read_in: Vec<PathBuf> = content.clone();
        while shared.paused.load(Ordering::SeqCst) {
            set_state("paused");
            std::thread::sleep(Duration::from_millis(100));
        }
        match job {
            Work::Crawl => {
                set_state("crawling");
                let keep_going = || !shared.paused.load(Ordering::SeqCst);
                let mut finished = true;
                // A quick crawl trusts folders whose time has not changed
                // (P11-T07); a full one runs when that is not safe.
                let quick = index.quick_crawl_ok(&rules);
                for root in &roots {
                    match index.crawl_with(root, &rules, &keep_going, quick) {
                        Ok(stats) => finished &= stats.finished,
                        Err(error) => {
                            steward_core::log_warn!("crawl of {} failed: {error}", root.display())
                        }
                    }
                }
                shared.crawl_owed.store(!finished, Ordering::SeqCst);
                shared.complete.store(index.is_complete(), Ordering::SeqCst);
                let folders: Vec<PathBuf> =
                    roots.iter().flat_map(|r| index.folders_under(r)).collect();
                after_work(&index, &shared, folders, vec!["*".to_string()]);
            }
            Work::Meaning => set_state("understanding"),
            Work::Refresh(dir) => {
                set_state("updating");
                read_in = if content.iter().any(|c| dir.starts_with(c)) {
                    vec![dir.clone()]
                } else {
                    Vec::new()
                };
                if let Err(error) = index.refresh_dir(&dir, &rules) {
                    steward_core::log_warn!("refresh of {} failed: {error}", dir.display());
                }
                let folders = index.folders_under(&dir);
                after_work(
                    &index,
                    &shared,
                    folders,
                    vec![dir.to_string_lossy().into_owned()],
                );
            }
        }
        // Then the text of new and changed documents (P7-T09).
        if let Some(sandbox) = &sandbox
            && !shared.paused.load(Ordering::SeqCst)
            && !shared.light.load(Ordering::SeqCst)
        {
            set_state("reading");
            read_contents(&mut index, sandbox, &read_in, &shared);
            if let Ok(mut contents) = shared.contents.lock() {
                *contents = index.content_counts();
            }
        }
        // Then vectors for search by meaning, a turn at a time (P13-T05).
        if shared.meaning.ready() && !shared.paused.load(Ordering::SeqCst) {
            set_state("understanding");
            let stop = || shared.paused.load(Ordering::SeqCst);
            if shared.meaning.embed_some(&mut index, &stop) && !shared.meaning.holding() {
                glib::MainContext::default().invoke(|| {
                    with(|m| m.queue(Work::Meaning));
                });
            }
        }
        shared.busy.fetch_sub(1, Ordering::SeqCst);
        if shared.busy.load(Ordering::SeqCst) == 0 {
            set_state(if shared.paused.load(Ordering::SeqCst) {
                "paused"
            } else {
                "idle"
            });
        }
    }
}

/// Publishes counts, asks the main thread to watch `folders`, and announces
/// the change.
fn after_work(index: &Index, shared: &Shared, folders: Vec<PathBuf>, changed: Vec<String>) {
    if let Ok(mut counts) = shared.counts.lock() {
        *counts = index.counts();
    }
    glib::MainContext::default().invoke(move || {
        with(|main| {
            main.watch(&folders);
            main.emit_changed(&changed);
        });
    });
}

/// A watch on one folder: its changes are refreshed once they settle.
fn monitor(folder: &Path) -> Option<gio::FileMonitor> {
    let Ok(monitor) = gio::File::for_path(folder)
        .monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
    else {
        return None;
    };
    let dir = folder.to_path_buf();
    monitor.connect_changed(move |_, file, other, event| {
        let mut touched = vec![dir.clone()];
        use gio::FileMonitorEvent as E;
        match event {
            E::Deleted
            | E::MovedOut
            | E::Renamed
            | E::MovedIn
            | E::Created
            | E::Changed
            | E::AttributeChanged
            | E::ChangesDoneHint => {}
            _ => return,
        }
        // A folder that went away (or came in) is handled through its parent.
        if let Some(path) = file.path().filter(|p| *p == dir)
            && let Some(parent) = path.parent()
        {
            touched.push(parent.to_path_buf());
        }
        if let Some(path) = other
            .and_then(|o| o.path())
            .and_then(|p| p.parent().map(Path::to_path_buf))
        {
            touched.push(path);
        }
        with(|main| main.touch(touched));
    });
    Some(monitor)
}

impl Stop for gio::FileMonitor {
    fn stop(&self) {
        self.cancel();
    }
}

// --- the main thread ----------------------------------------------------------------------

impl Main {
    fn queue(&mut self, work: Work) {
        self.shared.busy.fetch_add(1, Ordering::SeqCst);
        let _ = self.jobs.send(work);
    }

    fn effective_pause(&mut self) {
        let paused = self.settings.boolean("index-paused");
        let was = self.shared.paused.swap(paused, Ordering::SeqCst);
        if was && !paused && self.shared.crawl_owed.swap(false, Ordering::SeqCst) {
            self.queue(Work::Crawl);
        }
        // On battery: lighter, not stopped. Back on the charger, a (quick)
        // crawl is followed by reading the text that waited.
        let light = self.on_battery && self.settings.boolean("index-pause-on-battery");
        let was_light = self.shared.light.swap(light, Ordering::SeqCst);
        if was_light && !light && !paused {
            self.queue(Work::Crawl);
        }
        // The search model waits for the charger and for a connection that
        // is not metered, for its download as for its reading (ADR 0025).
        let metered = gio::NetworkMonitor::default().is_network_metered();
        let held = self
            .shared
            .meaning
            .hold
            .swap(light || metered, Ordering::SeqCst);
        if held && !(light || metered) && self.shared.meaning.ready() {
            self.queue(Work::Meaning);
        }
        let reading = self.settings.boolean("smart-search-paused");
        let was_reading = self.shared.meaning.holding();
        self.shared.meaning.pause_reading(reading);
        if was_reading && !self.shared.meaning.holding() && self.shared.meaning.ready() {
            self.queue(Work::Meaning);
        }
    }

    /// Paths most like `query` (P13-T05), as JSON: `[{"path", "score"}]`.
    /// The matches as the app's JSON: paths and scores, best first.
    fn meaning_hits(&mut self, found: Vec<(i64, f32)>) -> String {
        if found.is_empty() {
            return "[]".into();
        }
        if self.reader.is_none() {
            self.reader = Index::open_read_only(&self.index_path).ok();
        }
        let Some(reader) = &self.reader else {
            return "[]".into();
        };
        let mut out = Vec::new();
        for (id, score) in found {
            // An entry removed since its vector was held is skipped.
            if let Some(hit) = reader.hits_by_id(&[id]).pop() {
                out.push(serde_json::json!({ "path": hit.path.to_string_lossy(), "score": score }));
            }
        }
        serde_json::Value::Array(out).to_string()
    }

    /// The folders search by meaning leaves out (P14-T90).
    fn read_meaning_exclude(&self) {
        let folders = self
            .settings
            .strv("smart-search-exclude")
            .iter()
            .map(|f| PathBuf::from(f.as_str()))
            .collect();
        self.shared.meaning.set_leave_out(folders);
    }

    /// Plain-language search turned on or off (P13-T05).
    fn switch_meaning(&mut self) {
        self.read_meaning_exclude();
        let on = self.settings.boolean("smart-search");
        if let Ok(mut choice) = self.shared.meaning.choice.lock() {
            *choice = self.settings.string("smart-search-model").to_string();
        }
        self.shared.meaning.switch(on, self.index_path.clone(), || {
            glib::MainContext::default().invoke(|| {
                with(|m| m.queue(Work::Meaning));
            });
        });
    }

    fn watch(&mut self, folders: &[PathBuf]) {
        // The limit is read now, not once at start: it can be raised while
        // Steward runs.
        let budget = watches::budget(
            std::fs::read_to_string(watches::limit_file())
                .ok()
                .as_deref(),
        );
        let roots = &self.roots;
        let waiting = self.watches.update(
            folders,
            budget,
            |folder| folder.is_dir() && watches::wanted(folder, roots),
            monitor,
        );
        match (waiting, self.poll.is_some()) {
            (true, false) => {
                steward_core::log_warn!(
                    "{} folders wait for room under the watch limit ({budget}); re-crawling every 15 minutes",
                    self.watches.waiting()
                );
                self.poll = Some(glib::timeout_add_local(POLL_EVERY, || {
                    with(|main| main.queue(Work::Crawl));
                    glib::ControlFlow::Continue
                }));
            }
            (false, true) => {
                steward_core::log_info!("every folder is watched again");
                if let Some(poll) = self.poll.take() {
                    poll.remove();
                }
            }
            _ => {}
        }
    }

    /// Folders changed: refresh them once things settle, or after
    /// `MAX_WAIT` if changes keep coming (a busy folder used to delay every
    /// refresh for as long as it was busy).
    fn touch(&mut self, folders: Vec<PathBuf>) {
        self.pending
            .extend(folders.into_iter().filter(|f| !watches::quiet(f)));
        if self.pending.is_empty() {
            return;
        }
        let since = *self.pending_since.get_or_insert_with(Instant::now);
        if let Some(source) = self.settle.take() {
            source.remove();
        }
        let wait = if since.elapsed() >= MAX_WAIT {
            Duration::ZERO
        } else {
            SETTLE
        };
        self.settle = Some(glib::timeout_add_local_once(wait, || {
            with(|main| main.flush());
        }));
    }

    /// Sends the pending folders for a refresh, except those refreshed less
    /// than `COOLDOWN` ago, which wait for the next round.
    fn flush(&mut self) {
        self.settle = None;
        let now = Instant::now();
        self.refreshed
            .retain(|_, at| now.duration_since(*at) < COOLDOWN);
        let pending: Vec<PathBuf> = self.pending.drain().collect();
        let mut later = Vec::new();
        for dir in pending {
            if self.refreshed.contains_key(&dir) {
                later.push(dir);
            } else {
                self.refreshed.insert(dir.clone(), now);
                self.queue(Work::Refresh(dir));
            }
        }
        if later.is_empty() {
            self.pending_since = None;
        } else {
            self.pending.extend(later);
            self.pending_since = Some(now);
            self.settle = Some(glib::timeout_add_local_once(COOLDOWN, || {
                with(|main| main.flush());
            }));
        }
    }

    fn emit_changed(&self, folders: &[String]) {
        if let Some(connection) = &self.connection {
            let _ = connection.emit_signal(
                None::<&str>,
                OBJECT_PATH,
                "io.github.m_umair_khan_dev.steward.Indexer1",
                "Changed",
                Some(&(folders.to_vec(),).to_variant()),
            );
        }
    }

    /// The search model's state changed (P13-T05): the app's Preferences
    /// line follows it.
    fn emit_meaning(&self) {
        if let Some(connection) = &self.connection {
            let json = self.shared.meaning.status().to_string();
            let _ = connection.emit_signal(
                None::<&str>,
                OBJECT_PATH,
                "io.github.m_umair_khan_dev.steward.Indexer1",
                "MeaningChanged",
                Some(&(json,).to_variant()),
            );
        }
    }

    fn idle(&self) -> bool {
        self.shared.busy.load(Ordering::SeqCst) == 0
            && self.pending.is_empty()
            && self.settle.is_none()
    }

    fn status(&self) -> String {
        let (entries, files) = self.shared.counts.lock().map(|c| *c).unwrap_or((0, 0));
        let state = self.shared.state.lock().map(|s| *s).unwrap_or("idle");
        let (ok, failed, timeout) = self.shared.contents.lock().map(|c| *c).unwrap_or_default();
        serde_json::json!({
            "state": if self.shared.paused.load(Ordering::SeqCst) { "paused" } else { state },
            "paused": self.shared.paused.load(Ordering::SeqCst),
            "idle": self.idle(),
            "complete": self.shared.complete.load(Ordering::SeqCst),
            "entries": entries,
            "files": files,
            "watching": self.watches.count(),
            "waitingToWatch": self.watches.waiting(),
            "polling": self.poll.is_some(),
            "onBattery": self.on_battery,
            "light": self.shared.light.load(Ordering::SeqCst),
            "pid": std::process::id(),
            "version": env!("CARGO_PKG_VERSION"),
            "contents": { "ok": ok, "failed": failed, "timeout": timeout },
            "meaning": self.shared.meaning.status(),
        })
        .to_string()
    }
}

fn register(connection: &gio::DBusConnection) {
    let node = gio::DBusNodeInfo::for_xml(INTERFACE).expect("valid interface XML");
    let interface = node
        .lookup_interface("io.github.m_umair_khan_dev.steward.Indexer1")
        .expect("interface");
    let result = connection
        .register_object(OBJECT_PATH, &interface)
        .method_call(|_, _, _, _, method, params, invocation| match method {
            "Status" => {
                let json = with(|m| m.status()).unwrap_or_default();
                invocation.return_value(Some(&(json,).to_variant()));
            }
            "Pause" | "Resume" => {
                if let Some(settings) = with(|m| m.settings.clone()) {
                    let _ = settings.set_boolean("index-paused", method == "Pause");
                }
                with(|m| m.effective_pause());
                invocation.return_value(None);
            }
            "Rescan" => {
                with(|m| m.queue(Work::Crawl));
                invocation.return_value(None);
            }
            "Notify" => {
                let paths: Vec<String> = params.child_get(0);
                let mut folders = Vec::new();
                for p in paths {
                    let path = PathBuf::from(p);
                    if let Some(parent) = path.parent() {
                        folders.push(parent.to_path_buf());
                    }
                    folders.push(path);
                }
                with(|m| m.touch(folders));
                invocation.return_value(None);
            }
            "RemoveModel" => {
                // Filters only, and the files go (Preferences › Optional).
                with(|m| m.shared.meaning.remove_download(&m.index_path));
                if let Some(settings) = with(|m| m.settings.clone()) {
                    let _ = settings.set_string("smart-search-model", "filters");
                }
                invocation.return_value(None);
            }
            "Meaning" => {
                let query: String = params.child_get(0);
                let limit = params.child_get::<u32>(1) as usize;
                let Some(meaning) = with(|m| m.shared.meaning.clone()) else {
                    invocation.return_value(Some(&("[]".to_string(),).to_variant()));
                    return;
                };
                if meaning.loaded() {
                    let found = meaning.search(&query, limit);
                    let json = with(|m| m.meaning_hits(found)).unwrap_or_default();
                    invocation.return_value(Some(&(json,).to_variant()));
                    return;
                }
                // The model left memory while idle: it loads again on a
                // thread of its own, and the answer follows. The main loop
                // keeps serving the bus and the watches meanwhile.
                let (send, receive) = std::sync::mpsc::channel();
                let spawned = std::thread::Builder::new()
                    .name("steward-meaning-search".into())
                    .spawn(move || {
                        let _ = send.send(meaning.search(&query, limit));
                    });
                if spawned.is_err() {
                    invocation.return_value(Some(&("[]".to_string(),).to_variant()));
                    return;
                }
                glib::timeout_add_local(Duration::from_millis(20), move || {
                    match receive.try_recv() {
                        Ok(found) => {
                            let json = with(|m| m.meaning_hits(found)).unwrap_or_default();
                            invocation.clone().return_value(Some(&(json,).to_variant()));
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            return glib::ControlFlow::Continue;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            invocation
                                .clone()
                                .return_value(Some(&("[]".to_string(),).to_variant()));
                        }
                    }
                    glib::ControlFlow::Break
                });
            }
            "WaitIdle" => {
                let timeout: u32 = params.child_get(0);
                let deadline = Instant::now() + Duration::from_millis(u64::from(timeout));
                glib::timeout_add_local(Duration::from_millis(20), move || {
                    let idle = with(|m| m.idle()).unwrap_or(true);
                    if !idle && Instant::now() < deadline {
                        return glib::ControlFlow::Continue;
                    }
                    invocation.clone().return_value(Some(&(idle,).to_variant()));
                    glib::ControlFlow::Break
                });
            }
            _ => invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method),
        })
        .build();
    if let Err(error) = result {
        steward_core::log_warn!("could not register {OBJECT_PATH}: {error}");
    }
}

/// Follows UPower's OnBattery on the system bus, if there is one.
fn watch_battery() {
    gio::DBusProxy::for_bus(
        gio::BusType::System,
        gio::DBusProxyFlags::NONE,
        None,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
        gio::Cancellable::NONE,
        |result| {
            let Ok(proxy) = result else { return };
            let read = |proxy: &gio::DBusProxy| {
                proxy
                    .cached_property("OnBattery")
                    .and_then(|v| v.get::<bool>())
                    .unwrap_or(false)
            };
            let on_battery = read(&proxy);
            with(|m| {
                m.on_battery = on_battery;
                m.effective_pause();
            });
            proxy.connect_g_properties_changed(move |proxy, _, _| {
                let on_battery = read(proxy);
                with(|m| {
                    m.on_battery = on_battery;
                    m.effective_pause();
                });
            });
        },
    );
}

/// Inside the sandbox: print one file's text. This mode opens nothing but
/// the file it is given (the sandbox has no home), so the fixture guard
/// below does not apply to it.
fn extract_main(file: &Path) -> ExitCode {
    use std::io::Write;
    match extract::text_of(file) {
        Ok(text) => {
            let _ = std::io::stdout().write_all(text.as_bytes());
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}

/// The sandbox for reading documents, or None without `bwrap`.
fn sandbox() -> Option<Sandbox> {
    let me = std::env::current_exe().ok()?;
    let Some(mut sandbox) = Sandbox::new(me) else {
        steward_core::log_warn!("bwrap not found; search inside files is off");
        return None;
    };
    // Tests plant extractors that hang or try the network (E7-09).
    #[cfg(feature = "e2e")]
    {
        if let Ok(ms) = std::env::var("STEWARD_EXTRACT_TIMEOUT_MS")
            && let Ok(ms) = ms.parse()
        {
            sandbox.timeout = Duration::from_millis(ms);
        }
        if let Ok(list) = std::env::var("STEWARD_TEST_EXTRACTORS") {
            sandbox.test_helpers = list
                .split(',')
                .filter_map(|pair| pair.split_once('='))
                .map(|(ext, program)| (ext.to_string(), PathBuf::from(program)))
                .collect();
        }
    }
    let _ = &mut sandbox;
    Some(sandbox)
}

/// The settings that decide what is indexed, as the indexer read them at
/// start. A real change to any of them needs a fresh start.
fn layout(settings: &gio::Settings) -> [Vec<String>; 3] {
    ["index-roots", "index-exclude", "content-folders"].map(|key| {
        settings
            .strv(key)
            .iter()
            .map(|v| v.as_str().to_string())
            .collect()
    })
}

/// Folders whose files' text is read: Home, plus those the user adds.
fn content_folders(settings: &gio::Settings) -> Vec<PathBuf> {
    let mut folders = vec![glib::home_dir()];
    folders.extend(
        settings
            .strv("content-folders")
            .iter()
            .map(|f| PathBuf::from(f.as_str())),
    );
    folders
}

/// Reads the text of files that are new or changed, a batch at a time,
/// until none are left or the user pauses.
fn read_contents(index: &mut Index, sandbox: &Sandbox, folders: &[PathBuf], shared: &Shared) {
    // OneDrive files kept online only are not downloaded just to search them.
    let wanted = |p: &Path| sandbox.reads(p) && !steward_core::ops::sync::online_only(p);
    loop {
        let batch = index.content_pending(folders, &wanted, 50);
        if batch.is_empty() {
            return;
        }
        for pending in &batch {
            if shared.paused.load(Ordering::SeqCst) {
                return;
            }
            let outcome = sandbox.extract(&pending.path);
            if outcome == extract::Outcome::TimedOut {
                steward_core::log_warn!(
                    "reading {} took too long; skipped",
                    pending.path.display()
                );
            }
            if let Err(error) = index.content_store(pending, &outcome) {
                steward_core::log_warn!("could not store text: {error}");
                return;
            }
        }
    }
}

/// glibc's memory settings for the indexer (P14-T92), as `GLIBC_TUNABLES`.
/// The model's threads each got an arena of their own (measured: five of
/// about 64 MB, 318 MB in all, held after the reading was done), and glibc
/// keeps freed memory in them. Two arenas are enough for the indexer's few
/// threads; blocks from 128 KiB up come straight from the kernel and go
/// back to it when freed, and free memory above 128 KiB at the top of an
/// arena is returned.
const MALLOC_TUNABLES: &str = "glibc.malloc.arena_max=2:glibc.malloc.mmap_threshold=131072:glibc.malloc.trim_threshold=131072";

/// glibc reads its settings only when a process starts, so the indexer
/// starts itself again once with them (whoever started it: the app,
/// systemd or D-Bus). Returns only if that failed, or was already done.
fn apply_malloc_tunables() {
    const DONE: &str = "STEWARD_MALLOC_TUNED";
    if std::env::var_os(DONE).is_some() || std::env::var_os("STEWARD_NO_MALLOC_TUNING").is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let tunables = match std::env::var("GLIBC_TUNABLES") {
        Ok(own) if !own.is_empty() => format!("{own}:{MALLOC_TUNABLES}"),
        _ => MALLOC_TUNABLES.to_string(),
    };
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env("GLIBC_TUNABLES", tunables)
        .env(DONE, "1")
        .exec();
    eprintln!("steward-indexer: could not apply the memory settings: {error}");
}

fn main() -> ExitCode {
    apply_malloc_tunables();
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.len() == 3 && args[1] == "extract" {
        return extract_main(Path::new(&args[2]));
    }
    // Same rule as the app (AGENTS.md rule 4): development and test builds
    // only ever run against a fixture home.
    let guard_required =
        steward_core::guard::is_required(cfg!(debug_assertions), cfg!(feature = "e2e"), |name| {
            std::env::var(name).ok()
        });
    if guard_required {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if let Err(error) = steward_core::guard::check(home.as_deref()) {
            eprintln!("steward-indexer: {error}");
            return ExitCode::from(2);
        }
    }
    // The log (P11-T20): ~/.local/state/steward/steward-indexer.log.
    steward_core::log::init("steward-indexer");
    // When the app started us, go when it goes.
    if std::env::var_os("STEWARD_INDEXER_CHILD").is_some() {
        let _ =
            rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::TERM));
    }
    // Idle priority: indexing never competes with what the user is doing.
    let _ = rustix::process::nice(19);

    let path = std::env::var_os("STEWARD_INDEX_DB")
        .map(PathBuf::from)
        .unwrap_or_else(Index::default_path);
    let index = match Index::open(&path) {
        Ok(index) => index,
        Err(error) => {
            // A damaged index is only a cache: start again.
            steward_core::log_warn!("{error}; rebuilding {}", path.display());
            for suffix in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{suffix}", path.display())); // E2-13 allow: the index's own files
            }
            match Index::open(&path) {
                Ok(index) => index,
                Err(error) => {
                    steward_core::log_warn!("cannot open {}: {error}", path.display());
                    return ExitCode::FAILURE;
                }
            }
        }
    };
    let settings = settings();
    // Read before the roots, so a change in between is not missed.
    let in_use = layout(&settings);
    let (roots, rules) = roots_and_rules(&settings);
    let roots_for_watching = roots.clone();
    let sandbox = sandbox();
    let content = content_folders(&settings);
    let shared = Arc::new(Shared {
        state: Mutex::new("starting"),
        counts: Mutex::new(index.counts()),
        contents: Mutex::new(index.content_counts()),
        complete: AtomicBool::new(index.is_complete()),
        paused: AtomicBool::new(false),
        light: AtomicBool::new(false),
        busy: AtomicUsize::new(0),
        crawl_owed: AtomicBool::new(false),
        meaning: Arc::new(meaning::Meaning::new()),
    });
    let (jobs, queue) = channel();
    {
        let shared = shared.clone();
        std::thread::Builder::new()
            .name("steward-index".into())
            .spawn(move || worker(index, queue, shared, roots, rules, sandbox, content))
            .expect("start the worker");
    }

    let main_loop = glib::MainLoop::new(None, false);
    MAIN.with(|cell| {
        *cell.borrow_mut() = Some(Main {
            shared,
            jobs,
            connection: None,
            roots: roots_for_watching,
            watches: Watches::default(),
            poll: None,
            pending: HashSet::new(),
            pending_since: None,
            refreshed: HashMap::new(),
            settle: None,
            settings: settings.clone(),
            on_battery: false,
            reader: None,
            index_path: path.clone(),
        })
    });
    // Settings can change inside one of our own calls (Pause sets one), so
    // the reaction waits for the next main-loop turn.
    settings.connect_changed(None, move |settings, key| match key {
        "index-paused" | "index-pause-on-battery" | "smart-search-paused" => {
            glib::idle_add_local_once(|| {
                with(|m| m.effective_pause());
            });
        }
        // New roots or exclusions: start again with them (the app, or
        // systemd, starts the indexer again when it is needed).
        "smart-search" | "smart-search-model" => {
            glib::idle_add_local_once(|| {
                with(|m| m.switch_meaning());
            });
        }
        // The folders search by meaning leaves out (P14-T90): applied on the
        // worker's next turn.
        "smart-search-exclude" => {
            glib::idle_add_local_once(|| {
                with(|m| {
                    m.read_meaning_exclude();
                    m.queue(Work::Meaning);
                });
            });
        }
        // GSettings also says "changed" when nothing did (dconf starting
        // at the same moment as us, or a write of the same value), so the
        // values are compared with those in use first.
        "index-roots" | "index-exclude" | "content-folders" => {
            if layout(settings) == in_use {
                steward_core::log_debug!("{key} reported changed but is the same; carrying on");
                return;
            }
            steward_core::log_warn!("roots or exclusions changed; restarting");
            std::process::exit(0);
        }
        _ => {}
    });
    with(|m| {
        // "Use It Anyway" (1.11) becomes the choice of the Light model.
        if m.settings.boolean("smart-search-anyway") {
            if m.settings.string("smart-search-model") == "auto" {
                let _ = m.settings.set_string("smart-search-model", "light");
            }
            let _ = m.settings.set_boolean("smart-search-anyway", false);
        }
        m.effective_pause();
        if m.settings.boolean("smart-search") {
            m.switch_meaning();
        }
        // Every start checks the index against the disk (quickly, when it
        // can), and again every half hour for the folders not watched.
        m.queue(Work::Crawl);
    });
    glib::timeout_add_local(QUICK_EVERY, || {
        with(|m| {
            if m.shared.busy.load(Ordering::SeqCst) == 0 {
                m.queue(Work::Crawl);
            }
        });
        glib::ControlFlow::Continue
    });
    // The search model leaves memory when idle (P14-T91).
    glib::timeout_add_local(meaning::idle_check_every(), || {
        with(|m| m.shared.meaning.unload_if_idle());
        glib::ControlFlow::Continue
    });
    watch_battery();
    gio::NetworkMonitor::default().connect_network_metered_notify(|_| {
        with(|m| m.effective_pause());
    });

    let quit = main_loop.clone();
    let _owner = gio::bus_own_name(
        gio::BusType::Session,
        BUS_NAME,
        gio::BusNameOwnerFlags::NONE,
        |connection, _| {
            register(&connection);
            with(|m| m.connection = Some(connection));
        },
        |_, _| {},
        move |_, _| {
            // Another indexer already runs (or the bus went away).
            steward_core::log_warn!("{BUS_NAME} is taken; leaving");
            quit.quit();
        },
    );
    main_loop.run();
    ExitCode::SUCCESS
}
