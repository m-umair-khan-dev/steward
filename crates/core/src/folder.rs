// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Listing one folder into a `gio::ListStore` of [`FileEntry`], and keeping it
//! up to date as files change on disk (DESIGN.md P1-T01, P1-T10).
//!
//! The monitor's changes are applied in batches: a lone change at once, a
//! burst (a copy or an extraction into the open folder) at most every
//! [`THROTTLE`]. Applied one by one, each scanned the whole list and made
//! the window sort again: 3,000 new files in a folder of 10,000 kept the
//! window from responding for over 5 s (P14-T66).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gio::prelude::*;

use crate::entry::{ATTRIBUTES, FileEntry};

/// Where a listing is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadState {
    Loading,
    Ready,
    /// The folder exists but cannot be read.
    PermissionDenied,
    /// The folder does not exist (any more).
    NotFound,
    /// Not a folder.
    NotAFolder,
    Failed(String),
}

impl LoadState {
    pub fn id(&self) -> &'static str {
        match self {
            LoadState::Loading => "loading",
            LoadState::Ready => "ready",
            LoadState::PermissionDenied => "permission-denied",
            LoadState::NotFound => "not-found",
            LoadState::NotAFolder => "not-a-folder",
            LoadState::Failed(_) => "failed",
        }
    }

    fn from_error(error: &glib::Error) -> Self {
        if error.matches(gio::IOErrorEnum::PermissionDenied) {
            LoadState::PermissionDenied
        } else if error.matches(gio::IOErrorEnum::NotFound) {
            LoadState::NotFound
        } else if error.matches(gio::IOErrorEnum::NotDirectory) {
            LoadState::NotAFolder
        } else {
            LoadState::Failed(error.message().to_string())
        }
    }
}

type StateCallback = Box<dyn Fn(&LoadState)>;

struct Inner {
    store: gio::ListStore,
    folder: RefCell<Option<gio::File>>,
    state: RefCell<LoadState>,
    generation: Cell<u64>,
    monitor: RefCell<Option<gio::FileMonitor>>,
    cancellable: RefCell<Option<gio::Cancellable>>,
    on_state: RefCell<Vec<StateCallback>>,
    /// The latest change seen for each name, so a lookup that finishes
    /// after a newer change to the same name (a rename, a removal, another
    /// lookup) is dropped instead of bringing back what was there before.
    child_changes: RefCell<HashMap<String, u64>>,
    change_count: Cell<u64>,
    /// Changes waiting for the next batch: per name, the latest change and
    /// its number in `child_changes`.
    pending: RefCell<HashMap<String, (Pending, u64)>>,
    flush_scheduled: Cell<bool>,
    last_flush: Cell<Option<Instant>>,
}

/// The shortest time between two batches of monitor changes.
pub const THROTTLE: Duration = Duration::from_millis(100);

/// What happened to a name since the last batch.
enum Pending {
    /// Created, changed or moved in: look it up again.
    Refresh(gio::File),
    /// Deleted or moved out.
    Remove,
}

/// A folder's contents. Cheap to clone; clones share the same listing.
#[derive(Clone)]
pub struct FolderModel {
    inner: Rc<Inner>,
}

impl Default for FolderModel {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderModel {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(Inner {
                store: gio::ListStore::new::<FileEntry>(),
                folder: RefCell::new(None),
                state: RefCell::new(LoadState::Ready),
                generation: Cell::new(0),
                monitor: RefCell::new(None),
                cancellable: RefCell::new(None),
                on_state: RefCell::new(Vec::new()),
                child_changes: RefCell::new(HashMap::new()),
                change_count: Cell::new(0),
                pending: RefCell::new(HashMap::new()),
                flush_scheduled: Cell::new(false),
                last_flush: Cell::new(None),
            }),
        }
    }

    /// The listing. Its items are [`FileEntry`] objects, unsorted.
    pub fn store(&self) -> &gio::ListStore {
        &self.inner.store
    }

    pub fn folder(&self) -> Option<gio::File> {
        self.inner.folder.borrow().clone()
    }

    pub fn state(&self) -> LoadState {
        self.inner.state.borrow().clone()
    }

    /// Calls `callback` whenever the load state changes.
    pub fn connect_state_changed(&self, callback: impl Fn(&LoadState) + 'static) {
        self.inner.on_state.borrow_mut().push(Box::new(callback));
    }

    fn set_state(&self, state: LoadState) {
        *self.inner.state.borrow_mut() = state.clone();
        for callback in self.inner.on_state.borrow().iter() {
            callback(&state);
        }
    }

    /// Starts listing `folder`, replacing whatever was listed before. Earlier
    /// loads that are still running are cancelled and their results dropped.
    pub fn load(&self, folder: &gio::File) {
        if let Some(previous) = self.inner.cancellable.borrow_mut().take() {
            previous.cancel();
        }
        self.inner.monitor.borrow_mut().take();
        let generation = self.inner.generation.get() + 1;
        self.inner.generation.set(generation);
        *self.inner.folder.borrow_mut() = Some(folder.clone());
        self.inner.store.remove_all();
        self.inner.child_changes.borrow_mut().clear();
        self.inner.pending.borrow_mut().clear();
        self.set_state(LoadState::Loading);

        let cancellable = gio::Cancellable::new();
        *self.inner.cancellable.borrow_mut() = Some(cancellable.clone());
        let this = self.clone();
        let folder = folder.clone();
        glib::spawn_future_local(async move {
            let result = list(&folder, &cancellable).await;
            if this.inner.generation.get() != generation {
                return; // superseded by a newer load
            }
            match result {
                Ok(entries) => {
                    this.inner.store.splice(0, 0, &entries);
                    this.watch(&folder, generation);
                    this.set_state(LoadState::Ready);
                }
                Err(error) => this.set_state(LoadState::from_error(&error)),
            }
        });
    }

    /// Lists the folder again.
    pub fn reload(&self) {
        if let Some(folder) = self.folder() {
            self.load(&folder);
        }
    }

    fn watch(&self, folder: &gio::File, generation: u64) {
        let Ok(monitor) =
            folder.monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
        else {
            return;
        };
        let this = self.clone();
        let parent = folder.clone();
        monitor.connect_changed(move |_, file, other, event| {
            if this.inner.generation.get() != generation {
                return;
            }
            use gio::FileMonitorEvent as E;
            match event {
                E::Created | E::MovedIn | E::ChangesDoneHint | E::AttributeChanged => {
                    this.queue_refresh(&parent, file);
                }
                E::Deleted | E::MovedOut => this.queue_remove(file),
                E::Renamed => {
                    this.queue_remove(file);
                    if let Some(other) = other {
                        this.queue_refresh(&parent, other);
                    }
                }
                E::Unmounted => this.set_state(LoadState::NotFound),
                _ => {}
            }
            if event == E::Deleted && file.equal(&parent) {
                this.set_state(LoadState::NotFound);
            }
        });
        *self.inner.monitor.borrow_mut() = Some(monitor);
    }

    /// Records a change to `name` and returns its number.
    fn note_change(&self, name: &str) -> u64 {
        let change = self.inner.change_count.get() + 1;
        self.inner.change_count.set(change);
        self.inner
            .child_changes
            .borrow_mut()
            .insert(name.to_owned(), change);
        change
    }

    /// True if `change` is still the latest one seen for `name`.
    fn is_latest(&self, name: &str, change: u64) -> bool {
        self.inner.child_changes.borrow().get(name) == Some(&change)
    }

    /// Forgets `name`'s change number once that change is applied, so the
    /// map holds only changes still in flight (it used to keep every name
    /// ever changed until the folder was listed again).
    fn forget(&self, name: &str, change: u64) {
        let mut changes = self.inner.child_changes.borrow_mut();
        if changes.get(name) == Some(&change) {
            changes.remove(name);
        }
    }

    fn queue_remove(&self, file: &gio::File) {
        let Some(name) = file.basename() else {
            return;
        };
        self.queue(name.to_string_lossy().into_owned(), Pending::Remove);
    }

    fn queue_refresh(&self, parent: &gio::File, file: &gio::File) {
        if !file.parent().is_some_and(|p| p.equal(parent)) {
            return;
        }
        let Some(name) = file.basename() else {
            return;
        };
        self.queue(
            name.to_string_lossy().into_owned(),
            Pending::Refresh(file.clone()),
        );
    }

    /// Adds a change to the next batch and schedules the batch: at once if
    /// none ran in the last [`THROTTLE`], else when that much has passed.
    fn queue(&self, name: String, what: Pending) {
        let change = self.note_change(&name);
        self.inner.pending.borrow_mut().insert(name, (what, change));
        if self.inner.flush_scheduled.replace(true) {
            return;
        }
        let wait = self
            .inner
            .last_flush
            .get()
            .map_or(Duration::ZERO, |at| THROTTLE.saturating_sub(at.elapsed()));
        let generation = self.inner.generation.get();
        let this = self.clone();
        glib::spawn_future_local(async move {
            if !wait.is_zero() {
                glib::timeout_future(wait).await;
            }
            this.flush(generation).await;
        });
    }

    /// Applies the waiting changes: removals at once, then the lookups of
    /// the rest, put in place together. Each is one pass over the list.
    async fn flush(&self, generation: u64) {
        self.inner.flush_scheduled.set(false);
        self.inner.last_flush.set(Some(Instant::now()));
        let batch: Vec<(String, (Pending, u64))> =
            self.inner.pending.borrow_mut().drain().collect();
        if self.inner.generation.get() != generation {
            return;
        }
        let Some(parent) = self.folder() else {
            return;
        };
        let mut gone: HashSet<String> = HashSet::new();
        let mut lookups: Vec<(String, gio::File, u64)> = Vec::new();
        for (name, (what, change)) in batch {
            match what {
                Pending::Remove => {
                    self.forget(&name, change);
                    gone.insert(name);
                }
                Pending::Refresh(file) => lookups.push((name, file, change)),
            }
        }
        self.remove_names(&gone);

        // All lookups start at once (each spawned task starts its own) and
        // run in GIO's thread pool side by side; awaited one after another,
        // 1,000 of them took six times as long as applying them singly.
        let running: Vec<_> = lookups
            .into_iter()
            .map(|(name, file, change)| {
                glib::spawn_future_local(async move {
                    let info = file
                        .query_info_future(
                            ATTRIBUTES,
                            gio::FileQueryInfoFlags::NONE,
                            glib::Priority::DEFAULT,
                        )
                        .await;
                    (name, change, info)
                })
            })
            .collect();
        let mut found: Vec<(String, u64, FileEntry)> = Vec::with_capacity(running.len());
        for lookup in running {
            let Ok((name, change, info)) = lookup.await else {
                continue;
            };
            if self.inner.generation.get() != generation {
                return;
            }
            match info {
                Ok(info) => found.push((name, change, FileEntry::from_info(&parent, &info))),
                // Gone again before the lookup (a temporary file): its
                // removal is in the batch that follows.
                Err(_) => self.forget(&name, change),
            }
        }
        // Something newer happened to a name while the lookups ran (a
        // rename, a removal, another change): that change wins, as before.
        found.retain(|(name, change, _)| self.is_latest(name, *change));
        self.upsert(found);
    }

    /// Removes the entries named in `names`, in one pass over the list.
    fn remove_names(&self, names: &HashSet<String>) {
        if names.is_empty() {
            return;
        }
        let store = &self.inner.store;
        let at: Vec<u32> = (0..store.n_items())
            .filter(|&i| {
                store
                    .item(i)
                    .and_downcast::<FileEntry>()
                    .is_some_and(|e| names.contains(e.name()))
            })
            .collect();
        // From the end, so the earlier positions stay right.
        for i in at.into_iter().rev() {
            store.remove(i);
        }
    }

    /// Puts each entry in place of the one with its name, or adds it at the
    /// end (the list is unsorted; the window sorts it).
    fn upsert(&self, entries: Vec<(String, u64, FileEntry)>) {
        if entries.is_empty() {
            return;
        }
        let store = &self.inner.store;
        let mut position: HashMap<String, u32> = HashMap::new();
        for i in 0..store.n_items() {
            if let Some(e) = store.item(i).and_downcast::<FileEntry>() {
                position.insert(e.name().to_owned(), i);
            }
        }
        let mut added: Vec<FileEntry> = Vec::new();
        for (name, change, entry) in entries {
            match position.get(&name) {
                Some(&i) => store.splice(i, 1, &[entry]),
                None => {
                    // A name twice in one batch cannot happen (the batch is
                    // keyed by name), so `added` holds each name once.
                    added.push(entry);
                }
            }
            self.forget(&name, change);
        }
        if !added.is_empty() {
            store.splice(store.n_items(), 0, &added);
        }
    }
}

async fn list(
    folder: &gio::File,
    cancellable: &gio::Cancellable,
) -> Result<Vec<FileEntry>, glib::Error> {
    let enumerator = folder
        .enumerate_children_future(
            ATTRIBUTES,
            gio::FileQueryInfoFlags::NONE,
            glib::Priority::DEFAULT,
        )
        .await?;
    let mut entries = Vec::new();
    loop {
        if cancellable.is_cancelled() {
            return Err(glib::Error::new(gio::IOErrorEnum::Cancelled, "cancelled"));
        }
        let infos = enumerator
            .next_files_future(500, glib::Priority::DEFAULT)
            .await?;
        if infos.is_empty() {
            break;
        }
        entries.extend(infos.iter().map(|info| FileEntry::from_info(folder, info)));
    }
    Ok(entries)
}
