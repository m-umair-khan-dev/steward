// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sync engine for one account (ADR 0017, Phase 12.2).
//!
//! One pass: fetch OneDrive's changes since the saved position, look at the
//! sync folder, decide per item ([`plan`], pure and tested), then apply the
//! decisions. Every file change goes through `steward_core::ops::sync`.
//!
//! Safety rules, beyond the reconcile table:
//! - Names from OneDrive are checked before they become paths: nothing with
//!   `/`, NUL, `.` or `..` is ever written, and no path leaves the folder.
//! - Downloads land whole (temporary file, then rename) and are checked
//!   against OneDrive's quickXorHash; a damaged download is thrown away.
//! - A local file is replaced only if it is still the version last seen.
//! - Deletions from OneDrive go to the desktop Trash; deletions here go to
//!   OneDrive's recycle bin. Many deletions at once wait for the user.
//! - A missing or emptied sync folder (an unplugged disk, a mistake) is
//!   never taken as "the user deleted everything".

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use steward_core::ops::sync::{self as ops_sync, SyncRoot};

use crate::client::{Client, Error};
use crate::config::{self, Account, ConflictPolicy, Settings};
use crate::graph::{self, DriveItem};
use crate::names;
use crate::quickxor::QuickXor;
use crate::reconcile::{self, Action, Change};
use crate::store::{Record, Store};

/// One item OneDrive reported as changed, with its path worked out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CloudItem {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    /// Relative to the sync folder; None when it cannot be placed (outside
    /// the drive's root, or a name that is not safe to write).
    pub path: Option<String>,
    pub is_dir: bool,
    pub deleted: bool,
    pub etag: Option<String>,
    pub ctag: Option<String>,
    pub size: u64,
    pub mtime: i64,
    pub hash: Option<String>,
    pub web_url: Option<String>,
    /// A shortcut to a folder someone shared (its contents live in their
    /// drive; listed, not synced).
    pub remote: bool,
}

/// One item in the sync folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalItem {
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
    pub inode: u64,
}

/// What to do with one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Sync(Action),
    /// Both sides already agree: record it.
    Adopt,
    /// No longer selected (or now excluded): the local copy goes to the
    /// Trash; OneDrive keeps it.
    Unselect,
    /// On demand: the user freed it; drop the local copy (it is in OneDrive).
    Free,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The OneDrive id, when known.
    pub id: Option<String>,
    /// The path it has now (relative).
    pub path: String,
    pub op: Op,
}

/// Whether a name from OneDrive is safe to use as one path part.
pub fn safe_name(name: &str) -> bool {
    !(name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\0')
        || ops_sync::is_part(name))
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(p, _)| p).unwrap_or("")
}

fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(_, n)| n).unwrap_or(path)
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

fn is_under(path: &str, prefix: &str) -> bool {
    path == prefix || path.starts_with(&format!("{prefix}/"))
}

/// Applies folder moves (old → new, parents first) to a path.
fn shift(path: &str, moves: &[(String, String)]) -> String {
    let mut out = path.to_string();
    for (old, new) in moves {
        if is_under(&out, old) {
            out = format!("{new}{}", &out[old.len()..]);
        }
    }
    out
}

/// Turns Graph items into [`CloudItem`]s with paths, using the records for
/// parents the change list did not repeat. `root_id` is the drive's root.
pub fn resolve(
    items: Vec<DriveItem>,
    records: &[Record],
    root_id: &str,
) -> HashMap<String, CloudItem> {
    // id → (parent, name), records first, then the changes on top.
    let mut tree: HashMap<String, (Option<String>, String)> = records
        .iter()
        .map(|r| {
            (
                r.id.clone(),
                (r.parent_id.clone(), name_of(&r.path).to_string()),
            )
        })
        .collect();
    for item in &items {
        let parent = item.parent_reference.as_ref().and_then(|p| p.id.clone());
        tree.insert(item.id.clone(), (parent, item.name.clone()));
    }
    let path_of = |id: &str| -> Option<String> {
        let mut parts = Vec::new();
        let mut at = id.to_string();
        for _ in 0..256 {
            if at == root_id {
                parts.reverse();
                return Some(parts.join("/"));
            }
            let (parent, name) = tree.get(&at)?;
            if !safe_name(name) {
                return None;
            }
            parts.push(name.clone());
            at = parent.clone()?;
        }
        None
    };
    let mut out = HashMap::new();
    for item in items {
        if item.id == root_id {
            continue;
        }
        let path = if item.is_deleted() {
            None
        } else {
            path_of(&item.id)
        };
        let cloud = CloudItem {
            parent_id: item.parent_reference.as_ref().and_then(|p| p.id.clone()),
            is_dir: item.is_folder() || item.remote_item.is_some(),
            deleted: item.is_deleted(),
            etag: item.etag.clone(),
            ctag: item.ctag.clone(),
            size: item.size.unwrap_or(0),
            mtime: item
                .file_system_mtime()
                .or(item.last_modified_date_time.as_deref())
                .and_then(crate::time::parse)
                .unwrap_or(0),
            hash: item.quick_xor_hash().map(str::to_string),
            web_url: item.web_url.clone(),
            remote: item.remote_item.is_some(),
            path,
            name: item.name,
            id: item.id,
        };
        out.insert(cloud.id.clone(), cloud);
    }
    out
}

/// The sync decisions for one pass.
///
/// - `records`: the last agreed state, sorted by path.
/// - `changed`: what OneDrive reported, by id (after [`resolve`]).
/// - `local`: the sync folder now, by relative path.
/// - `hash_of`: a local file's quickXorHash (only asked when its size or
///   time changed).
/// - `keep`: whether a path is synced at all (selection, exclusions, size).
pub fn plan(
    records: &[Record],
    changed: &HashMap<String, CloudItem>,
    local: &BTreeMap<String, LocalItem>,
    hash_of: &mut dyn FnMut(&str) -> Option<String>,
    keep: &dyn Fn(&str, bool, u64) -> bool,
) -> Vec<Step> {
    let mut steps = Vec::new();
    let record_paths: HashSet<&str> = records.iter().map(|r| r.path.as_str()).collect();
    let record_ids: HashSet<&str> = records.iter().map(|r| r.id.as_str()).collect();
    let by_inode: HashMap<u64, &str> = local
        .iter()
        .filter(|(p, _)| !record_paths.contains(p.as_str()))
        .map(|(p, l)| (l.inode, p.as_str()))
        .collect();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut local_moves: Vec<(String, String)> = Vec::new();
    let mut cloud_moves: Vec<(String, String)> = Vec::new();
    // Folders deleted (or unselected) as a whole: skip what is inside.
    let mut gone: Vec<String> = Vec::new();

    for r in records {
        if gone.iter().any(|g| is_under(&r.path, g)) {
            continue;
        }
        let local_base = shift(&r.path, &local_moves);
        let cloud_base = shift(&r.path, &cloud_moves);
        let cloud_item = changed.get(&r.id);

        // How OneDrive changed it.
        let mut cloud_edit = false;
        let cloud_change = match cloud_item {
            None => Change::Unchanged,
            Some(c) if c.deleted => Change::Deleted,
            // Moved somewhere it cannot be placed: as good as gone here.
            Some(c) if c.path.is_none() => Change::Deleted,
            Some(c) => {
                let to = c.path.clone().unwrap_or_default();
                cloud_edit = !r.is_dir
                    && match (&c.hash, &r.hash) {
                        (Some(a), Some(b)) => a != b,
                        _ => c.ctag.is_some() && c.ctag != r.ctag,
                    };
                if to != cloud_base {
                    Change::Moved(to)
                } else if cloud_edit {
                    Change::Modified
                } else {
                    Change::Unchanged
                }
            }
        };

        // How it changed here.
        let mut local_edit = false;
        let mut stats_only = false;
        // On demand: a file never downloaded is not missing, it is online.
        let never_local = !r.is_dir && r.local_size.is_none();
        let mut fetch = false;
        let local_change = match local.get(&local_base) {
            None if r.pin == "removed" => Change::Deleted,
            None if never_local => {
                fetch = r.pin == "pinned";
                Change::Unchanged
            }
            Some(l) if l.is_dir == r.is_dir => {
                claimed.insert(local_base.clone());
                if r.is_dir || (Some(l.size) == r.local_size && Some(l.mtime) == r.local_mtime) {
                    Change::Unchanged
                } else if r.hash.is_some() && hash_of(&local_base) == r.hash {
                    stats_only = true;
                    Change::Unchanged
                } else {
                    local_edit = true;
                    Change::Modified
                }
            }
            // A file became a folder or the other way round.
            Some(_) => {
                claimed.insert(local_base.clone());
                local_edit = true;
                Change::Modified
            }
            None => match r.local_inode.and_then(|i| by_inode.get(&i)) {
                Some(p) if local.get(*p).is_some_and(|l| l.is_dir == r.is_dir) => {
                    let p = p.to_string();
                    claimed.insert(p.clone());
                    let l = local[&p];
                    local_edit = !r.is_dir
                        && !(Some(l.size) == r.local_size && Some(l.mtime) == r.local_mtime)
                        && hash_of(&p) != r.hash;
                    Change::Moved(p)
                }
                _ => Change::Deleted,
            },
        };

        // No longer selected or now excluded: drop the local copy only.
        if !keep(&cloud_base, r.is_dir, r.size) && cloud_change != Change::Deleted {
            steps.push(Step {
                id: Some(r.id.clone()),
                path: local_base.clone(),
                op: Op::Unselect,
            });
            gone.push(r.path.clone());
            continue;
        }

        let mut action = reconcile::decide(&cloud_change, &local_change);
        // A folder deleted in OneDrive that holds new files from here: keep
        // it (sent again) rather than trash what was never uploaded.
        if action == Action::TrashLocal && r.is_dir {
            let holds_new = local.keys().any(|p| {
                is_under(p, &local_base) && p != &local_base && !record_paths.contains(p.as_str())
            });
            if holds_new {
                action = Action::Upload;
            }
        }
        match &action {
            Action::TrashLocal | Action::DeleteRemote | Action::Forget => gone.push(r.path.clone()),
            Action::MoveLocal(to) if r.is_dir => cloud_moves.push((r.path.clone(), to.clone())),
            Action::MoveRemote(to) if r.is_dir => local_moves.push((r.path.clone(), to.clone())),
            _ => {}
        }
        if let Change::Moved(to) = &local_change
            && r.is_dir
            && !matches!(action, Action::MoveRemote(_))
        {
            local_moves.push((r.path.clone(), to.clone()));
        }
        if let Change::Moved(to) = &cloud_change
            && r.is_dir
            && !matches!(action, Action::MoveLocal(_))
        {
            cloud_moves.push((r.path.clone(), to.clone()));
        }
        let at = match &local_change {
            Change::Moved(p) => p.clone(),
            _ => local_base.clone(),
        };
        match action {
            Action::Nothing if fetch => steps.push(Step {
                id: Some(r.id.clone()),
                path: at,
                op: Op::Sync(Action::Download),
            }),
            Action::Nothing
                if r.pin == "online" && !r.is_dir && local.contains_key(&at) && !stats_only =>
            {
                steps.push(Step {
                    id: Some(r.id.clone()),
                    path: at,
                    op: Op::Free,
                })
            }
            Action::Nothing if stats_only => steps.push(Step {
                id: Some(r.id.clone()),
                path: at,
                op: Op::Adopt,
            }),
            Action::Nothing => {}
            Action::MoveLocal(to) => {
                steps.push(Step {
                    id: Some(r.id.clone()),
                    path: at,
                    op: Op::Sync(Action::MoveLocal(to.clone())),
                });
                // Moved and edited in OneDrive: fetch the new content too.
                if cloud_edit {
                    steps.push(Step {
                        id: Some(r.id.clone()),
                        path: to,
                        op: Op::Sync(Action::Download),
                    });
                }
            }
            Action::MoveRemote(to) => {
                steps.push(Step {
                    id: Some(r.id.clone()),
                    path: r.path.clone(),
                    op: Op::Sync(Action::MoveRemote(to.clone())),
                });
                if local_edit {
                    steps.push(Step {
                        id: Some(r.id.clone()),
                        path: to,
                        op: Op::Sync(Action::Upload),
                    });
                }
            }
            other => steps.push(Step {
                id: Some(r.id.clone()),
                path: at,
                op: Op::Sync(other),
            }),
        }
    }

    // New in OneDrive.
    let mut fresh: Vec<&CloudItem> = changed
        .values()
        .filter(|c| !c.deleted && !record_ids.contains(c.id.as_str()))
        .filter(|c| c.path.is_some())
        .collect();
    fresh.sort_by(|a, b| a.path.cmp(&b.path));
    for c in fresh {
        let path = c.path.clone().unwrap_or_default();
        if gone.iter().any(|g| is_under(&path, g)) || !keep(&path, c.is_dir, c.size) {
            continue;
        }
        claimed.insert(path.clone());
        let op = match local.get(&path) {
            None => Op::Sync(Action::Download),
            Some(l) if l.is_dir && c.is_dir => Op::Adopt,
            Some(l) if !l.is_dir && !c.is_dir && c.hash.is_some() && hash_of(&path) == c.hash => {
                Op::Adopt
            }
            Some(_) => Op::Sync(Action::Conflict),
        };
        steps.push(Step {
            id: Some(c.id.clone()),
            path,
            op,
        });
    }

    // New here.
    for (path, l) in local {
        if claimed.contains(path)
            || record_paths.contains(path.as_str())
            || gone.iter().any(|g| is_under(path, g))
            || !keep(path, l.is_dir, l.size)
        {
            continue;
        }
        steps.push(Step {
            id: None,
            path: path.clone(),
            op: Op::Sync(Action::Upload),
        });
    }
    steps
}

/// The sync folder now: every file and folder, by relative path, without
/// links, the engine's temporary files and excluded names.
pub fn scan(root: &Path, skip: &dyn Fn(&str, bool) -> bool) -> BTreeMap<String, LocalItem> {
    let mut out = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue; // not UTF-8: OneDrive cannot hold it
            };
            if ops_sync::is_part(&name) {
                continue;
            }
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.file_type().is_symlink() || !(meta.is_dir() || meta.is_file()) {
                continue; // links, sockets, devices: never followed or sent
            }
            let path = join(&rel, &name);
            if skip(&path, meta.is_dir()) {
                continue;
            }
            out.insert(
                path.clone(),
                LocalItem {
                    is_dir: meta.is_dir(),
                    size: if meta.is_dir() { 0 } else { meta.len() },
                    mtime: ops_sync::mtime_of(&meta),
                    inode: meta.ino(),
                },
            );
            if meta.is_dir() {
                stack.push((entry.path(), path));
            }
        }
    }
    out
}

/// A local file's quickXorHash.
pub fn hash_file(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut q = QuickXor::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut offset = 0u64;
    loop {
        let n = file.read_at(&mut buf, offset).ok()?;
        if n == 0 {
            return Some(q.finish());
        }
        q.update(&buf[..n]);
        offset += n as u64;
    }
}

/// What the daemon shows for an account (sent over D-Bus as JSON).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusData {
    /// idle | syncing | paused | offline | signin | error | confirm
    pub state: String,
    pub message: String,
    pub done: u64,
    pub total: u64,
    pub current: Vec<String>,
    pub last_sync: i64,
    /// (path, what is wrong)
    pub problems: Vec<(String, String)>,
    /// Deletions waiting for the user's yes: (from OneDrive, from here).
    pub held_deletions: (u32, u32),
    pub quota_used: u64,
    pub quota_total: u64,
}

/// Shared between the daemon's main thread and an account's worker.
#[derive(Default)]
pub struct Status {
    pub data: Mutex<StatusData>,
    pub cancel: AtomicBool,
    /// The user said yes to the held deletions.
    pub approve_deletions: AtomicBool,
    /// The user said no: put the deleted items back where they were
    /// deleted (sent to OneDrive again, or downloaded again).
    pub reject_deletions: AtomicBool,
}

impl Status {
    pub fn set(&self, f: impl FnOnce(&mut StatusData)) {
        if let Ok(mut d) = self.data.lock() {
            f(&mut d);
        }
    }

    pub fn snapshot(&self) -> StatusData {
        self.data.lock().map(|d| d.clone()).unwrap_or_default()
    }
}

/// Writes a download and hashes it on the way.
struct Hashing<'a> {
    out: &'a mut ops_sync::Download,
    hash: QuickXor,
}

impl Write for Hashing<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.out.write(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

/// The outcome of one pass.
#[derive(Debug, Default)]
pub struct Summary {
    pub downloaded: u32,
    pub uploaded: u32,
    pub failed: u32,
    /// Something changed that the next pass should look at at once
    /// (a conflict copy to upload, for example).
    pub again: bool,
}

pub struct Engine {
    pub account: Account,
    pub settings: Settings,
    pub client: Arc<Client>,
    pub store: Store,
    pub root: SyncRoot,
    pub computer: String,
    pub status: Arc<Status>,
    root_id: String,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Engine {
    pub fn new(
        account: Account,
        settings: Settings,
        client: Arc<Client>,
        store: Store,
        status: Arc<Status>,
    ) -> Self {
        let root = SyncRoot::new(config::local_dir(&account));
        let computer = glib::host_name().to_string();
        let root_id = store.meta("root_id").unwrap_or_default();
        Self {
            account,
            settings,
            client,
            store,
            root,
            computer,
            status,
            root_id,
        }
    }

    fn keep(&self, path: &str, is_dir: bool, size: u64) -> bool {
        if config::excluded(&self.settings, &self.account, path) {
            return false;
        }
        is_dir || self.settings.max_file_mb == 0 || size <= self.settings.max_file_mb * 1024 * 1024
    }

    fn problem(&self, path: &str, what: impl Into<String>) {
        let what = what.into();
        self.store.log(ops_sync::now(), "error", path, Some(&what));
        let _ = self.store.set_problem(path, Some(&what));
        self.status.set(|s| {
            s.problems.retain(|(p, _)| p != path);
            s.problems.push((path.to_string(), what));
        });
    }

    fn cancelled(&self) -> bool {
        self.status.cancel.load(Ordering::SeqCst)
    }

    /// One pass. Errors that stop the whole pass (signed out, offline, the
    /// folder missing) come back as `Err`; per-item failures are counted
    /// and listed as problems.
    pub fn run_once(&mut self) -> Result<Summary, Error> {
        let drive = self.account.drive_id.clone();
        if self.root_id.is_empty() {
            let root = self.client.get(&format!("/drives/{drive}/root"))?;
            self.root_id = root["id"].as_str().unwrap_or_default().to_string();
            let _ = self.store.set_meta("root_id", Some(&self.root_id));
        }

        // On demand: files not opened for the chosen number of days become
        // online-only again (pinned files stay).
        if self.account.mode == config::Mode::OnDemand && self.settings.free_after_days > 0 {
            let before = ops_sync::now() - i64::from(self.settings.free_after_days) * 86_400;
            for r in self.store.unused_local(before) {
                let _ = self.store.set_pin(&r.path, "online");
            }
        }

        // The folder must be there before anything is decided: a missing
        // folder (unplugged disk, renamed by mistake) is not a deletion.
        let records = self.store.all();
        let root_path = config::local_dir(&self.account);
        let root_present = root_path.is_dir();
        if !root_present && !records.is_empty() {
            return Err(Error::Network(format!(
                "the sync folder {} is missing; nothing was changed",
                root_path.display()
            )));
        }
        if !root_present {
            self.root
                .ensure_root()
                .map_err(|e| Error::Network(err(e)))?;
        }
        self.root.clean_parts();

        // OneDrive's changes. An expired position means a full listing,
        // after which anything not listed was deleted there.
        let saved = self.store.meta("delta");
        let (items, link, full) = match self.client.delta_all(&drive, saved.as_deref()) {
            Ok((items, link)) => (items, link, saved.is_none()),
            Err(Error::Status(410, _)) => {
                let _ = self.store.set_meta("delta", None);
                let (items, link) = self.client.delta_all(&drive, None)?;
                (items, link, true)
            }
            Err(e) => return Err(e),
        };
        let mut changed = resolve(items, &records, &self.root_id);
        if full {
            for r in &records {
                changed.entry(r.id.clone()).or_insert_with(|| CloudItem {
                    id: r.id.clone(),
                    deleted: true,
                    ..CloudItem::default()
                });
            }
        }

        let local = scan(self.root.root(), &|p, is_dir| {
            config::excluded(&self.settings, &self.account, p) && !is_dir
                || self
                    .settings
                    .exclude
                    .iter()
                    .any(|pat| config::matches(pat, name_of(p)))
        });
        // An emptied folder with many synced items is treated like a missing one.
        let were_local = records.iter().filter(|r| r.local_size.is_some()).count();
        if local.is_empty() && were_local > 10 {
            return Err(Error::Network(
                "the sync folder is empty although files were synced; nothing was changed".into(),
            ));
        }

        let root_abs = self.root.root().to_path_buf();
        let mut hash_of = |p: &str| hash_file(&root_abs.join(p));
        let keep = |p: &str, d: bool, s: u64| self.keep(p, d, s);
        let mut steps = plan(&records, &changed, &local, &mut hash_of, &keep);

        // Large deletions wait for a yes.
        let from_cloud = steps
            .iter()
            .filter(|s| s.op == Op::Sync(Action::TrashLocal))
            .count() as u32;
        let from_here = steps
            .iter()
            .filter(|s| s.op == Op::Sync(Action::DeleteRemote))
            .count() as u32;
        let limit = self.settings.large_deletion;
        let held = limit > 0
            && (from_cloud > limit || from_here > limit)
            && !self.status.approve_deletions.swap(false, Ordering::SeqCst);
        let rejected = limit > 0
            && (from_cloud > limit || from_here > limit)
            && self.status.reject_deletions.swap(false, Ordering::SeqCst);
        let held = held && !rejected;
        if rejected {
            for s in &mut steps {
                match s.op {
                    // Deleted in OneDrive: send this computer's copy again.
                    Op::Sync(Action::TrashLocal) => {
                        if s.id.take().is_some() {
                            let _ = self.store.remove_tree(&s.path);
                        }
                        s.op = Op::Sync(Action::Upload);
                    }
                    // Deleted here: forget them; the full listing that
                    // follows finds them as new in OneDrive and downloads
                    // them, folders with everything inside.
                    Op::Sync(Action::DeleteRemote) => {
                        let _ = self.store.remove_tree(&s.path);
                        let _ = self.store.set_meta("delta", None);
                        s.op = Op::Sync(Action::Nothing);
                    }
                    _ => {}
                }
            }
            // Uploads of deleted folders need their contents too: the next
            // pass finds them as new.
            steps.sort_by(|a, b| a.path.cmp(&b.path));
        } else if held {
            steps.retain(|s| !matches!(s.op, Op::Sync(Action::TrashLocal | Action::DeleteRemote)));
        }
        self.status.set(|s| {
            s.held_deletions = if held {
                (from_cloud, from_here)
            } else {
                (0, 0)
            };
            s.state = "syncing".into();
            s.done = 0;
            s.total = steps.len() as u64;
            s.problems.clear();
        });

        let mut summary = Summary {
            again: rejected,
            ..Summary::default()
        };
        let mut cloud_failed = false;
        self.store.begin();
        for step in &steps {
            if self.cancelled() {
                cloud_failed = true;
                break;
            }
            self.status.set(|s| s.current = vec![step.path.clone()]);
            let result = self.apply(step, &changed, &local, &mut summary);
            if let Err(message) = result {
                summary.failed += 1;
                if matches!(
                    step.op,
                    Op::Sync(
                        Action::Download
                            | Action::MoveLocal(_)
                            | Action::TrashLocal
                            | Action::Conflict
                    )
                ) {
                    cloud_failed = true;
                }
                if message.starts_with("sign-in needed") {
                    self.store.commit();
                    return Err(Error::SignIn(message));
                }
                self.problem(&step.path, message);
            }
            self.status.set(|s| s.done += 1);
        }
        // Keep the new position only when every change from OneDrive was
        // applied (or held): otherwise the same list comes back next time.
        if !cloud_failed && !link.is_empty() && !held && !rejected {
            let _ = self.store.set_meta("delta", Some(&link));
        }
        self.store.commit();

        if let Ok(d) = self.client.drive(&drive) {
            self.status.set(|s| {
                s.quota_used = d["quota"]["used"].as_u64().unwrap_or(0);
                s.quota_total = d["quota"]["total"].as_u64().unwrap_or(0);
            });
        }
        let now = ops_sync::now();
        self.status.set(|s| {
            s.state = if held {
                "confirm".into()
            } else {
                "idle".into()
            };
            if rejected {
                s.held_deletions = (0, 0);
            }
            s.current.clear();
            s.last_sync = now;
        });
        Ok(summary)
    }

    fn parent_cloud_id(&self, path: &str) -> Result<String, String> {
        let parent = parent_of(path);
        if parent.is_empty() {
            return Ok(self.root_id.clone());
        }
        self.store
            .by_path(parent)
            .map(|r| r.id)
            .ok_or_else(|| format!("its folder {parent} is not in OneDrive yet"))
    }

    fn local_record(&self, base: Record, path: &str) -> Record {
        let meta = self
            .root
            .resolve(path)
            .ok()
            .and_then(|p| p.symlink_metadata().ok());
        Record {
            path: path.to_string(),
            local_size: meta.as_ref().map(|m| if m.is_dir() { 0 } else { m.len() }),
            local_mtime: meta.as_ref().map(ops_sync::mtime_of),
            local_inode: meta.as_ref().map(MetadataExt::ino),
            ..base
        }
    }

    fn record_of(c: &CloudItem, path: &str) -> Record {
        Record {
            id: c.id.clone(),
            parent_id: c.parent_id.clone(),
            path: path.to_string(),
            is_dir: c.is_dir,
            etag: c.etag.clone(),
            ctag: c.ctag.clone(),
            size: c.size,
            cloud_mtime: c.mtime,
            hash: c.hash.clone(),
            pin: "local".into(),
            state: "ok".into(),
            shared: c.remote,
            web_url: c.web_url.clone(),
            ..Record::default()
        }
    }

    fn cloud_item(item: &DriveItem) -> CloudItem {
        let mut map = resolve(vec![item.clone()], &[], "");
        map.remove(&item.id).unwrap_or_default()
    }

    fn apply(
        &mut self,
        step: &Step,
        changed: &HashMap<String, CloudItem>,
        local: &BTreeMap<String, LocalItem>,
        summary: &mut Summary,
    ) -> Result<(), String> {
        let record = step.id.as_deref().and_then(|id| self.store.by_id(id));
        let cloud = step
            .id
            .as_deref()
            .and_then(|id| changed.get(id))
            .cloned()
            .or_else(|| {
                record.as_ref().map(|r| CloudItem {
                    id: r.id.clone(),
                    parent_id: r.parent_id.clone(),
                    name: name_of(&r.path).to_string(),
                    path: Some(r.path.clone()),
                    is_dir: r.is_dir,
                    etag: r.etag.clone(),
                    ctag: r.ctag.clone(),
                    size: r.size,
                    mtime: r.cloud_mtime,
                    hash: r.hash.clone(),
                    web_url: r.web_url.clone(),
                    ..CloudItem::default()
                })
            });
        // Where it is now: earlier steps may have moved a parent, which the
        // record follows. Uploads, downloads and remote moves name their
        // path themselves.
        let path = match (&step.op, &record) {
            (Op::Sync(Action::Upload | Action::Download | Action::MoveRemote(_)), _)
            | (_, None) => step.path.clone(),
            (_, Some(r)) => r.path.clone(),
        };

        match &step.op {
            Op::Adopt => {
                let base = match (&cloud, record.clone()) {
                    (Some(c), _) => Self::record_of(c, &path),
                    (None, Some(r)) => r,
                    (None, None) => return Ok(()),
                };
                let mut r = self.local_record(base, &path);
                if !r.is_dir && r.hash.is_none() {
                    r.hash = self.root.resolve(&path).ok().and_then(|p| hash_file(&p));
                }
                self.store.put(&r).map_err(err)
            }
            Op::Unselect => {
                let abs = self.root.resolve(&path).map_err(err)?;
                if abs.symlink_metadata().is_ok() {
                    self.root.trash_item(&abs).map_err(err)?;
                }
                self.store.remove_tree(&path).map_err(err)
            }
            Op::Free => {
                let r = record.ok_or("no record")?;
                let abs = self.root.resolve(&path).map_err(err)?;
                if let (Some(size), Some(mtime)) = (r.local_size, r.local_mtime) {
                    self.root.free(&abs, (size, mtime)).map_err(err)?;
                }
                let freed = Record {
                    local_size: None,
                    local_mtime: None,
                    local_inode: None,
                    ..r
                };
                self.store.put(&freed).map_err(err)
            }
            Op::Sync(Action::Nothing) => Ok(()),
            Op::Sync(Action::Forget) => self.store.remove_tree(&path).map_err(err),
            Op::Sync(Action::Download) => {
                let c = cloud.ok_or("nothing to download")?;
                // On demand: list it, download only what is kept on this device.
                if self.account.mode == config::Mode::OnDemand
                    && !c.is_dir
                    && !local.contains_key(&path)
                {
                    let pin = record
                        .as_ref()
                        .map(|r| r.pin.clone())
                        .filter(|p| p == "pinned")
                        .or_else(|| {
                            self.store
                                .by_path(parent_of(&path))
                                .map(|p| p.pin)
                                .filter(|p| p == "pinned")
                        });
                    if pin.is_none() {
                        let r = Record {
                            pin: "online".into(),
                            ..Self::record_of(&c, &path)
                        };
                        return self.store.put(&r).map_err(err);
                    }
                    self.download(&c, &path, None)?;
                    let _ = self.store.set_pin(&path, "pinned");
                    summary.downloaded += 1;
                    return Ok(());
                }
                let expected = record
                    .as_ref()
                    .and_then(|r| Some((r.local_size?, r.local_mtime?)))
                    .filter(|_| local.contains_key(&path));
                self.download(&c, &path, expected)?;
                summary.downloaded += 1;
                Ok(())
            }
            Op::Sync(Action::Upload) => {
                self.upload(&path, record.as_ref())?;
                summary.uploaded += 1;
                Ok(())
            }
            Op::Sync(Action::TrashLocal) => {
                let abs = self.root.resolve(&path).map_err(err)?;
                if abs.symlink_metadata().is_ok() {
                    self.root.trash_item(&abs).map_err(err)?;
                }
                self.store.log(
                    ops_sync::now(),
                    "delete",
                    &path,
                    Some("deleted in OneDrive; moved to the Trash"),
                );
                self.store.remove_tree(&path).map_err(err)
            }
            Op::Sync(Action::DeleteRemote) => {
                let r = record.ok_or("no record")?;
                let if_match = if r.is_dir { None } else { r.etag.as_deref() };
                let drive = &self.account.drive_id;
                let deleted = self.client.delete(drive, &r.id, if_match); // E2-13 allow: OneDrive item, not a file
                match deleted {
                    Ok(()) => {}
                    // Changed in OneDrive meanwhile: download it again instead.
                    Err(Error::Status(412, _)) => {
                        self.store.remove_tree(&path).map_err(err)?;
                        let _ = self.store.set_meta("delta", None);
                        summary.again = true;
                        return Ok(());
                    }
                    Err(e) => return Err(err(e)),
                }
                self.store.log(
                    ops_sync::now(),
                    "delete",
                    &path,
                    Some("deleted here; in OneDrive's recycle bin"),
                );
                self.store.remove_tree(&path).map_err(err)
            }
            Op::Sync(Action::MoveLocal(to)) => {
                let r = record.ok_or("no record")?;
                let current = r.path.clone();
                if &current != to {
                    let from = self.root.resolve(&current).map_err(err)?;
                    let dest = self.root.resolve(to).map_err(err)?;
                    if from.symlink_metadata().is_ok() {
                        self.root.move_item(&from, &dest).map_err(err)?;
                    }
                    self.store.move_tree(&current, to).map_err(err)?;
                    self.store.log(ops_sync::now(), "move", to, Some(&current));
                }
                let mut moved = self.store.by_id(&r.id).unwrap_or(r);
                if let Some(c) = &cloud {
                    moved.parent_id = c.parent_id.clone();
                    moved.etag = c.etag.clone();
                }
                let moved = self.local_record(moved, to);
                self.store.put(&moved).map_err(err)
            }
            Op::Sync(Action::MoveRemote(to)) => {
                let r = record.ok_or("no record")?;
                if let Some(problem) = names::check_path(to) {
                    return Err(format!("OneDrive does not allow this name: {problem:?}"));
                }
                let parent = self.parent_cloud_id(to)?;
                let item = self
                    .client
                    .move_item(
                        &self.account.drive_id,
                        &r.id,
                        Some(&parent),
                        Some(name_of(to)),
                        None,
                    )
                    .map_err(err)?;
                self.store.move_tree(&r.path, to).map_err(err)?;
                let mut moved = self.store.by_id(&r.id).unwrap_or(r.clone());
                moved.parent_id = Some(parent);
                moved.etag = item.etag.clone();
                let moved = self.local_record(moved, to);
                self.store.put(&moved).map_err(err)?;
                self.store.log(ops_sync::now(), "move", to, Some(&r.path));
                Ok(())
            }
            Op::Sync(Action::Conflict) => {
                let c = cloud.ok_or("no cloud item")?;
                self.conflict(&c, &path, record.as_ref(), summary)
            }
        }
    }

    fn download(
        &mut self,
        c: &CloudItem,
        path: &str,
        expected: Option<(u64, i64)>,
    ) -> Result<(), String> {
        let target = self.root.resolve(path).map_err(err)?;
        if c.is_dir {
            self.root.make_dir(&target).map_err(err)?;
            let r = self.local_record(Self::record_of(c, path), path);
            return self.store.put(&r).map_err(err);
        }
        let mut part = self.root.begin(&target).map_err(err)?;
        let status = self.status.clone();
        let result = {
            let mut writer = Hashing {
                out: &mut part,
                hash: QuickXor::new(),
            };
            self.client
                .download(&self.account.drive_id, &c.id, None, &mut writer, &|| {
                    status.cancel.load(Ordering::SeqCst)
                })
                .map(|_| writer.hash.finish())
        };
        let got = match result {
            Ok(h) => h,
            Err(e) => {
                self.root.discard(part);
                return Err(err(e));
            }
        };
        if let Some(want) = &c.hash
            && want != &got
        {
            self.root.discard(part);
            return Err(
                "the download arrived damaged (its checksum did not match); it will be tried again"
                    .into(),
            );
        }
        self.root
            .finish(part, &target, Some(c.mtime), expected)
            .map_err(|e| format!("not replaced: {e}"))?;
        let mut r = self.local_record(Self::record_of(c, path), path);
        r.hash = Some(got);
        // Keep "always keep on this device"; a fetched online file is now local.
        r.pin = match self.store.by_id(&c.id).map(|old| old.pin) {
            Some(p) if p == "pinned" => p,
            _ => "local".into(),
        };
        self.store.put(&r).map_err(err)?;
        self.store.log(ops_sync::now(), "download", path, None);
        Ok(())
    }

    fn upload(&mut self, path: &str, record: Option<&Record>) -> Result<(), String> {
        if let Some(problem) = names::check_path(path) {
            return Err(format!(
                "OneDrive does not allow this name ({problem:?}); try “{}”",
                names::suggest(name_of(path))
            ));
        }
        // Two names that differ only in case cannot live in one OneDrive folder.
        let parent = parent_of(path);
        let siblings: Vec<String> = self
            .store
            .all()
            .into_iter()
            .filter(|r| parent_of(&r.path) == parent && r.path != path)
            .map(|r| name_of(&r.path).to_string())
            .collect();
        if siblings
            .iter()
            .any(|s| s.to_lowercase() == name_of(path).to_lowercase())
        {
            return Err("another item in this folder has the same name in different case".into());
        }
        let abs = self.root.resolve(path).map_err(err)?;
        let meta = abs.symlink_metadata().map_err(err)?;
        let drive = self.account.drive_id.clone();
        let parent_id = self.parent_cloud_id(path)?;
        let name = name_of(path).to_string();

        if meta.is_dir() {
            let item = match self.client.create_folder(&drive, &parent_id, &name) {
                Ok(item) => item,
                Err(Error::Status(409, _)) => self
                    .client
                    .children(&drive, &parent_id)
                    .map_err(err)?
                    .into_iter()
                    .find(|i| i.name == name)
                    .ok_or("the folder exists in OneDrive but could not be found")?,
                Err(e) => return Err(err(e)),
            };
            let c = Self::cloud_item(&item);
            let r = self.local_record(Self::record_of(&c, path), path);
            return self.store.put(&r).map_err(err);
        }

        let size = meta.len();
        let mtime = ops_sync::mtime_of(&meta);
        let if_match = record.and_then(|r| r.etag.clone());
        let file = std::fs::File::open(&abs).map_err(err)?;
        let (item, local_hash) = if size <= graph::SIMPLE_UPLOAD_MAX {
            let mut bytes = vec![0u8; size as usize];
            file.read_exact_at(&mut bytes, 0).map_err(err)?;
            let mut hash = QuickXor::new();
            hash.update(&bytes);
            let item = self
                .client
                .upload_small(&drive, &parent_id, &name, &bytes, if_match.as_deref())
                .map_err(err)?;
            (item, hash.finish())
        } else {
            let key = format!("upload:{path}");
            let session = self.store.meta(&key);
            let status = self.status.clone();
            let store = &self.store;
            let mut read_at = |offset: u64, buf: &mut [u8]| file.read_exact_at(buf, offset);
            let result = self.client.upload_large(
                &drive,
                &parent_id,
                &name,
                size,
                if_match.as_deref(),
                session,
                &mut read_at,
                &|url| {
                    let _ = store.set_meta(&key, Some(url));
                },
                &|| status.cancel.load(Ordering::SeqCst),
            );
            if matches!(result, Err(Error::Status(404, _))) {
                let _ = self.store.set_meta(&key, None);
            }
            let item = result.map_err(err)?;
            let _ = self.store.set_meta(&key, None);
            // Hashed from disk: a resumed upload sent only the later pieces.
            let local_hash = hash_file(&abs).ok_or("the file could not be read again")?;
            (item, local_hash)
        };
        if let Some(remote) = item.quick_xor_hash()
            && remote != local_hash
        {
            return Err(
                "OneDrive received a different file than was sent; it will be sent again".into(),
            );
        }
        // Keep the file's own time in OneDrive too.
        let item = self
            .client
            .set_mtime(&drive, &item.id, mtime)
            .unwrap_or(item);
        let c = Self::cloud_item(&item);
        let mut r = Self::record_of(&c, path);
        r.hash = Some(local_hash);
        // Changed while it was being sent: leave the local stats unset so
        // the next pass sends it again.
        let after = abs.symlink_metadata().map_err(err)?;
        if after.len() == size && ops_sync::mtime_of(&after) == mtime {
            r = self.local_record(r, path);
        }
        self.store.put(&r).map_err(err)?;
        self.store.log(ops_sync::now(), "upload", path, None);
        Ok(())
    }

    fn conflict(
        &mut self,
        c: &CloudItem,
        path: &str,
        record: Option<&Record>,
        summary: &mut Summary,
    ) -> Result<(), String> {
        let abs = self.root.resolve(path).map_err(err)?;
        let local_mtime = abs
            .symlink_metadata()
            .ok()
            .map(|m| ops_sync::mtime_of(&m))
            .unwrap_or(0);
        let policy = self.settings.conflicts;
        if policy == ConflictPolicy::PreferNewer && local_mtime > c.mtime && !c.is_dir {
            // This computer's copy is newer: it replaces OneDrive's (which
            // keeps the old one in its version history).
            let base = record.cloned().unwrap_or_else(|| Self::record_of(c, path));
            let base = Record { etag: None, ..base };
            self.store.put(&base).map_err(err)?;
            self.upload(path, Some(&base))?;
            self.store.log(
                ops_sync::now(),
                "conflict",
                path,
                Some("kept this computer's newer copy"),
            );
            return Ok(());
        }
        let dir = abs.parent().ok_or("no folder")?.to_path_buf();
        let aside_name = reconcile::conflict_name(name_of(path), &self.computer, &|n| {
            dir.join(n).symlink_metadata().is_ok()
        });
        let aside = self.root.rename_aside(&abs, &aside_name).map_err(err)?;
        let keep_both = policy == ConflictPolicy::KeepBoth || c.is_dir;
        if !keep_both {
            self.root.trash_item(&aside).map_err(err)?;
        }
        self.download(c, path, None)?;
        summary.again = true;
        let detail = if keep_both {
            format!("both changed; this computer's copy is now “{aside_name}”")
        } else {
            "both changed; OneDrive's copy kept, this computer's moved to the Trash".to_string()
        };
        self.store
            .log(ops_sync::now(), "conflict", path, Some(&detail));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, path: &str, is_dir: bool, inode: u64) -> Record {
        Record {
            id: id.into(),
            parent_id: Some("root".into()),
            path: path.into(),
            is_dir,
            hash: if is_dir {
                None
            } else {
                Some(format!("h-{id}"))
            },
            local_size: Some(if is_dir { 0 } else { 5 }),
            local_mtime: Some(100),
            local_inode: Some(inode),
            ..Record::default()
        }
    }

    fn here(is_dir: bool, inode: u64) -> LocalItem {
        LocalItem {
            is_dir,
            size: if is_dir { 0 } else { 5 },
            mtime: 100,
            inode,
        }
    }

    fn cloud(id: &str, path: Option<&str>, hash: Option<&str>) -> CloudItem {
        CloudItem {
            id: id.into(),
            path: path.map(str::to_string),
            hash: hash.map(str::to_string),
            ..CloudItem::default()
        }
    }

    fn run(
        records: &[Record],
        changed: Vec<CloudItem>,
        local: Vec<(&str, LocalItem)>,
    ) -> Vec<(String, Op)> {
        let changed = changed.into_iter().map(|c| (c.id.clone(), c)).collect();
        let local: BTreeMap<String, LocalItem> =
            local.into_iter().map(|(p, l)| (p.to_string(), l)).collect();
        let mut hash_of = |_: &str| Some("local-hash".to_string());
        plan(records, &changed, &local, &mut hash_of, &|p, _, _| {
            !p.contains("node_modules")
        })
        .into_iter()
        .map(|s| (s.path, s.op))
        .collect()
    }

    #[test]
    fn unsafe_names_from_onedrive_are_never_placed() {
        for bad in ["", ".", "..", "a/b", "a\0b", ".~steward-x.part"] {
            assert!(!safe_name(bad), "{bad:?}");
        }
        let item: DriveItem = serde_json::from_value(serde_json::json!({
            "id": "x", "name": "..", "parentReference": {"id": "root"}, "file": {}
        }))
        .unwrap();
        let map = resolve(vec![item], &[], "root");
        assert_eq!(map["x"].path, None);
    }

    #[test]
    fn paths_come_from_parents_already_known() {
        let records = vec![rec("d", "Docs", true, 1)];
        let item: DriveItem = serde_json::from_value(serde_json::json!({
            "id": "f", "name": "a.txt", "parentReference": {"id": "d"}, "file": {},
            "lastModifiedDateTime": "2023-11-14T22:13:20Z"
        }))
        .unwrap();
        let map = resolve(vec![item], &records, "root");
        assert_eq!(map["f"].path.as_deref(), Some("Docs/a.txt"));
        assert_eq!(map["f"].mtime, 1_700_000_000);
    }

    #[test]
    fn new_items_on_each_side_are_copied_across() {
        let steps = run(
            &[],
            vec![cloud("c", Some("from-cloud.txt"), Some("h"))],
            vec![
                ("from-here.txt", here(false, 9)),
                ("node_modules", here(true, 8)),
            ],
        );
        assert_eq!(
            steps,
            vec![
                ("from-cloud.txt".into(), Op::Sync(Action::Download)),
                ("from-here.txt".into(), Op::Sync(Action::Upload)),
            ]
        );
    }

    #[test]
    fn a_local_rename_is_a_move_not_a_delete_and_upload() {
        let records = vec![rec("d", "Docs", true, 1), rec("f", "Docs/a.txt", false, 2)];
        let steps = run(
            &records,
            vec![],
            vec![("Papers", here(true, 1)), ("Papers/a.txt", here(false, 2))],
        );
        assert_eq!(
            steps,
            vec![("Docs".into(), Op::Sync(Action::MoveRemote("Papers".into())))]
        );
    }

    #[test]
    fn deletions_follow_and_folders_go_whole() {
        let records = vec![
            rec("d", "Docs", true, 1),
            rec("f", "Docs/a.txt", false, 2),
            rec("g", "b.txt", false, 3),
        ];
        let mut gone = cloud("d", None, None);
        gone.deleted = true;
        let steps = run(
            &records,
            vec![gone],
            vec![("Docs", here(true, 1)), ("Docs/a.txt", here(false, 2))],
        );
        assert_eq!(
            steps,
            vec![
                ("Docs".into(), Op::Sync(Action::TrashLocal)),
                ("b.txt".into(), Op::Sync(Action::DeleteRemote)),
            ]
        );
    }

    #[test]
    fn a_folder_deleted_in_onedrive_keeps_new_local_files() {
        let records = vec![rec("d", "Docs", true, 1)];
        let mut gone = cloud("d", None, None);
        gone.deleted = true;
        let steps = run(
            &records,
            vec![gone],
            vec![("Docs", here(true, 1)), ("Docs/new.txt", here(false, 5))],
        );
        assert_eq!(steps[0], ("Docs".into(), Op::Sync(Action::Upload)));
        assert!(steps.contains(&("Docs/new.txt".into(), Op::Sync(Action::Upload))));
    }

    #[test]
    fn edits_on_both_sides_are_a_conflict_and_same_content_is_adopted() {
        let records = vec![rec("f", "a.txt", false, 2)];
        let mut edited = here(false, 2);
        edited.size = 9;
        let steps = run(
            &records,
            vec![cloud("f", Some("a.txt"), Some("new-cloud"))],
            vec![("a.txt", edited)],
        );
        assert_eq!(steps, vec![("a.txt".into(), Op::Sync(Action::Conflict))]);

        let steps = run(
            &[],
            vec![cloud("n", Some("same.txt"), Some("local-hash"))],
            vec![("same.txt", here(false, 4))],
        );
        assert_eq!(steps, vec![("same.txt".into(), Op::Adopt)]);
    }

    #[test]
    fn unselected_folders_leave_this_computer_only() {
        let records = vec![
            rec("n", "node_modules", true, 1),
            rec("m", "node_modules/x.js", false, 2),
        ];
        let steps = run(
            &records,
            vec![],
            vec![
                ("node_modules", here(true, 1)),
                ("node_modules/x.js", here(false, 2)),
            ],
        );
        assert_eq!(steps, vec![("node_modules".into(), Op::Unselect)]);
    }
}
