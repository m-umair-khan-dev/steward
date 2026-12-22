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
//! - Each step is recorded as soon as it is made. If the daemon dies between
//!   the two, the next pass finds both sides already changed alike (same
//!   place, same content) and only records it: nothing is made twice.
//! - A document open in an office program is left as it is: a newer version
//!   from OneDrive waits until it is closed, or the program would save its
//!   older one over it.
//! - A missing or emptied sync folder (an unplugged disk, a mistake) is
//!   never taken as "the user deleted everything", and what cannot be read
//!   is never taken as deleted: "not known" is not "not there".

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use steward_core::ops::sync::{self as ops_sync, SyncRoot};

use crate::client::{Client, Error, IN_USE, Target};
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

/// The sync folder as [`scan`] found it.
#[derive(Debug, Clone, Default)]
pub struct Scan {
    pub items: BTreeMap<String, LocalItem>,
    /// Could not be read, and why. What is in there is unknown.
    pub unreadable: Vec<(String, String)>,
    /// Links and devices: never followed or sent. One standing where a
    /// synced item was says nothing about that item.
    pub skipped: Vec<String>,
    /// Documents open in an office program, by the lock files it keeps
    /// beside them.
    pub open: HashSet<String>,
}

impl Scan {
    /// Whether nothing can be said about what is at `path`.
    fn unknown(&self, path: &str) -> bool {
        !self.items.contains_key(path)
            && (self.unreadable.iter().any(|(u, _)| is_under(path, u))
                || self.skipped.iter().any(|u| is_under(path, u)))
    }

    /// Whether it is an open document, or a folder with one in it.
    fn holds_open(&self, path: &str) -> bool {
        self.open.iter().any(|o| is_under(o, path))
    }

    fn holds_unreadable(&self, folder: &str) -> bool {
        self.unreadable.iter().any(|(u, _)| is_under(u, folder))
    }
}

/// What to do with one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Sync(Action),
    /// OneDrive changed something about it, but not its content or place:
    /// keep its new version tag, or our next change would be refused.
    Refresh,
    /// Deleted in OneDrive but changed here: send it again, as a new item.
    Resend,
    /// OneDrive changed it, but this computer's copy cannot be touched or
    /// judged now: the change stays on the list for a later pass.
    Wait,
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

/// Whether OneDrive's item still has the content of the last sync.
fn same_content(c: &CloudItem, r: &Record) -> bool {
    match (&c.hash, &r.hash) {
        (Some(a), Some(b)) => a == b,
        _ => c.ctag.is_none() || c.ctag == r.ctag,
    }
}

fn same_stats(l: &LocalItem, r: &Record) -> bool {
    Some(l.size) == r.local_size && Some(l.mtime) == r.local_mtime
}

/// Whether a file on this computer has other content than at the last sync
/// (read only when its size or time changed).
fn differs(
    l: &LocalItem,
    r: &Record,
    path: &str,
    hash_of: &mut dyn FnMut(&str) -> Option<String>,
) -> bool {
    let synced = r.local_hash.as_ref().or(r.hash.as_ref());
    !same_stats(l, r) && !(synced.is_some() && hash_of(path).as_ref() == synced)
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
/// - `scan`: the sync folder now.
/// - `hash_of`: a local file's quickXorHash (only asked when its size or
///   time changed).
/// - `keep`: whether a path is synced at all (selection, exclusions, size).
pub fn plan(
    records: &[Record],
    changed: &HashMap<String, CloudItem>,
    scan: &Scan,
    hash_of: &mut dyn FnMut(&str) -> Option<String>,
    keep: &dyn Fn(&str, bool, u64) -> bool,
) -> Vec<Step> {
    let local = &scan.items;
    let mut steps = Vec::new();
    let record_paths: HashSet<&str> = records.iter().map(|r| r.path.as_str()).collect();
    let by_id: HashMap<&str, &Record> = records.iter().map(|r| (r.id.as_str(), r)).collect();
    let by_inode: HashMap<u64, &str> = local
        .iter()
        .filter(|(p, _)| !record_paths.contains(p.as_str()))
        .map(|(p, l)| (l.inode, p.as_str()))
        .collect();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut replaced: HashSet<String> = HashSet::new();
    // Folders already moved, by old path: here by the user, in OneDrive by
    // someone else, and here by the steps planned so far.
    let mut local_moves: Vec<(String, String)> = Vec::new();
    let mut cloud_moves: Vec<(String, String)> = Vec::new();
    let mut placed: Vec<(String, String)> = Vec::new();
    // Folders deleted (or unselected) as a whole: skip what is inside.
    let mut gone: Vec<String> = Vec::new();
    // Folders deleted once what moved out of them is out (their steps come
    // last), and those whose contents are looked at one by one.
    let mut emptying: Vec<String> = Vec::new();
    let mut last: Vec<Step> = Vec::new();
    // Where folders go in OneDrive that cannot move here yet.
    let mut later: Vec<String> = Vec::new();
    let mut deleted_there: Vec<String> = Vec::new();
    // Deleted on one side but moved on the other: all of it stays.
    let mut kept: Vec<String> = Vec::new();
    let under = |path: &str, folders: &[String]| folders.iter().any(|f| is_under(path, f));
    // Where an item went on this computer, if it is not at its old place.
    let moved_here = |r: &Record| {
        r.local_inode
            .and_then(|i| by_inode.get(&i))
            .filter(|p| local[**p].is_dir == r.is_dir)
    };

    for r in records {
        if under(&r.path, &gone) {
            continue;
        }
        let local_base = shift(&r.path, &local_moves);
        let cloud_base = shift(&r.path, &cloud_moves);
        let cloud_item = changed.get(&r.id);
        let mut step = |path: &str, op: Op| {
            steps.push(Step {
                id: Some(r.id.clone()),
                path: path.to_string(),
                op,
            })
        };

        if scan.unknown(&local_base) {
            if cloud_item.is_some() {
                step(&local_base, Op::Wait);
            }
            continue;
        }

        // How OneDrive changed it.
        let cloud = match cloud_item {
            None => Change {
                deleted: under(&r.path, &deleted_there),
                ..Change::default()
            },
            // Moved somewhere it cannot be placed: as good as gone here.
            Some(c) if c.deleted || c.path.is_none() => Change {
                deleted: true,
                ..Change::default()
            },
            Some(c) => Change {
                deleted: false,
                moved: c.path.clone().filter(|to| *to != cloud_base),
                edited: !r.is_dir && !same_content(c, r),
            },
        };

        // How it changed here.
        let mut stats_only = false;
        // On demand: a file never downloaded is not missing, it is online.
        let never_local = !r.is_dir && r.local_size.is_none();
        let mut fetch = false;
        let mut edited = |l: &LocalItem, path: &str| {
            if l.is_dir != r.is_dir {
                return true;
            }
            let touched = !r.is_dir && !same_stats(l, r);
            stats_only = touched && !differs(l, r, path, hash_of);
            touched && !stats_only
        };
        let here = match local.get(&local_base) {
            None if r.pin == "removed" => Change {
                deleted: true,
                ..Change::default()
            },
            None if never_local => {
                fetch = r.pin == "pinned";
                Change::default()
            }
            // A file became a folder or the other way round: the old item was
            // deleted, and a new one is there.
            Some(l) if l.is_dir != r.is_dir && !cloud.edited => {
                replaced.insert(local_base.clone());
                Change {
                    deleted: true,
                    ..Change::default()
                }
            }
            Some(l) => {
                claimed.insert(local_base.clone());
                Change {
                    edited: edited(l, &local_base),
                    ..Change::default()
                }
            }
            None => match moved_here(r) {
                Some(p) => {
                    claimed.insert(p.to_string());
                    Change {
                        deleted: false,
                        moved: Some(p.to_string()),
                        edited: edited(&local[*p], p),
                    }
                }
                _ => Change {
                    deleted: true,
                    ..Change::default()
                },
            },
        };

        // No longer selected or now excluded: drop the local copy only.
        if !keep(&cloud_base, r.is_dir, r.size) && !cloud.deleted {
            step(&local_base, Op::Unselect);
            gone.push(r.path.clone());
            continue;
        }

        // In a folder about to go, only what moved out has steps of its own.
        if under(&r.path, &emptying) && cloud.moved.is_none() && here.moved.is_none() {
            continue;
        }

        let mut actions = reconcile::decide(&cloud, &here);
        if under(&r.path, &kept) {
            match actions[..] {
                [Action::TrashLocal] => actions = vec![Action::Upload],
                [Action::DeleteRemote] => actions = vec![Action::Download],
                _ => {}
            }
        }
        if actions == [Action::TrashLocal] && scan.holds_unreadable(&local_base) {
            step(&local_base, Op::Wait);
            gone.push(r.path.clone());
            continue;
        }
        // Anything that would change an open document waits, the folders it
        // is in included.
        let place = here.moved.as_ref().unwrap_or(&local_base);
        let touches = actions.iter().any(|a| {
            matches!(
                a,
                Action::TrashLocal | Action::MoveLocal(_) | Action::Conflict | Action::Download
            )
        });
        if touches && !here.deleted && scan.holds_open(place) {
            step(place, Op::Wait);
            if r.is_dir {
                gone.push(r.path.clone());
                later.extend(cloud.moved.clone());
            }
            continue;
        }
        // A folder is deleted as a whole only when nothing in it changed on
        // the other side. Otherwise it stays with what changed, and the rest
        // of it is deleted item by item.
        if r.is_dir {
            let inside = || {
                let within = |x: &&Record| x.path != r.path && is_under(&x.path, &r.path);
                records.iter().filter(within)
            };
            let below = |path: &str, folder: &str| path != folder && is_under(path, folder);
            match actions[..] {
                [Action::TrashLocal] => {
                    // The paths its known items have on this computer.
                    let known: HashMap<String, &Record> = inside()
                        .map(|x| (format!("{local_base}{}", &x.path[r.path.len()..]), x))
                        .collect();
                    let stays = local.iter().any(|(p, l)| {
                        below(p, &local_base)
                            && known.get(p).is_none_or(|x| {
                                l.is_dir != x.is_dir || !x.is_dir && differs(l, x, p, hash_of)
                            })
                    });
                    let leaves = inside()
                        .any(|x| changed.get(&x.id).and_then(|c| c.path.as_ref()).is_some());
                    if stays {
                        actions = vec![Action::Upload];
                        deleted_there.push(r.path.clone());
                    } else if leaves {
                        emptying.push(r.path.clone());
                    } else {
                        gone.push(r.path.clone());
                    }
                }
                [Action::DeleteRemote] => {
                    let stays = changed.values().any(|c| {
                        c.path.as_ref().is_some_and(|p| below(p, &cloud_base))
                            && by_id.get(c.id.as_str()).is_none_or(|x| {
                                !x.is_dir && !same_content(c, x)
                                    || c.path.as_deref() != Some(&shift(&x.path, &cloud_moves))
                            })
                    });
                    if stays {
                        actions = vec![Action::Download];
                    } else if inside().any(|x| moved_here(x).is_some()) {
                        emptying.push(r.path.clone());
                    } else {
                        gone.push(r.path.clone());
                    }
                }
                [Action::Forget] => gone.push(r.path.clone()),
                // Moved on the side that kept it.
                [Action::Upload] if cloud.deleted => {
                    deleted_there.push(r.path.clone());
                    kept.push(r.path.clone());
                }
                [Action::Download] if here.deleted => {
                    if let Some(to) = &cloud.moved {
                        placed.push((shift(&local_base, &placed), to.clone()));
                    }
                    kept.push(r.path.clone());
                }
                _ => {}
            }
            if emptying.last() == Some(&r.path) {
                last.push(Step {
                    id: Some(r.id.clone()),
                    path: local_base,
                    op: Op::Sync(actions.remove(0)),
                });
                continue;
            }
        }

        // Where it is on this computer by the time its own steps run.
        let mut at = shift(here.moved.as_ref().unwrap_or(&local_base), &placed);
        if here.deleted
            && let Some(to) = &cloud.moved
        {
            at = to.clone();
        }
        if r.is_dir {
            if let Some(to) = &cloud.moved {
                cloud_moves.push((r.path.clone(), to.clone()));
            }
            if let Some(to) = &here.moved {
                local_moves.push((r.path.clone(), to.clone()));
            }
        }

        if let Some(c) = cloud_item
            && !cloud.deleted
            && !cloud.edited
            && c.etag != r.etag
        {
            step(&at, Op::Refresh);
        }
        let mut content = false;
        for action in actions {
            match action {
                Action::Upload if cloud.deleted => {
                    content = true;
                    step(&at, Op::Resend);
                }
                Action::MoveLocal(to) => {
                    if r.is_dir {
                        placed.push((at.clone(), to.clone()));
                    }
                    let from = std::mem::replace(&mut at, to.clone());
                    step(&from, Op::Sync(Action::MoveLocal(to)));
                }
                Action::MoveRemote(to) => step(&r.path, Op::Sync(Action::MoveRemote(to))),
                other => {
                    content = true;
                    step(&at, Op::Sync(other));
                }
            }
        }
        if content {
            continue;
        }
        if fetch {
            step(&at, Op::Sync(Action::Download));
        } else if stats_only {
            step(&at, Op::Adopt);
        } else if r.pin == "online" && !r.is_dir && !never_local {
            step(&at, Op::Free);
        }
    }

    // New in OneDrive.
    let mut fresh: Vec<&CloudItem> = changed
        .values()
        .filter(|c| !c.deleted && !by_id.contains_key(c.id.as_str()))
        .filter(|c| c.path.is_some())
        .collect();
    fresh.sort_by(|a, b| a.path.cmp(&b.path));
    for c in fresh {
        let path = c.path.clone().unwrap_or_default();
        if !keep(&path, c.is_dir, c.size) {
            continue;
        }
        claimed.insert(path.clone());
        // A new item may have the name of one just deleted.
        let op = match local.get(&path).filter(|_| !under(&path, &gone)) {
            None if scan.unknown(&path) || under(&path, &later) => Op::Wait,
            Some(_) if scan.holds_open(&path) => Op::Wait,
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
            || !replaced.iter().any(|r| is_under(path, r))
                && (record_paths.contains(path.as_str()) || under(path, &gone))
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
    // The deepest folder first.
    steps.extend(last.into_iter().rev());
    steps
}

/// When this computer started (seconds since the epoch), if known.
fn started() -> Option<i64> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let line = stat.lines().find_map(|l| l.strip_prefix("btime "))?;
    line.trim().parse().ok()
}

/// Whether `lock` is the lock file an office program keeps beside `name`
/// while it is open: `.~lock.Report.odt#` (LibreOffice, Collabora Office) or
/// `~$Report.docx` (Microsoft Office, which leaves out the first two letters
/// of longer names: `~$port.docx`).
fn locks(lock: &str, name: &str) -> bool {
    if let Some(rest) = lock.strip_prefix(".~lock.") {
        return rest.strip_suffix('#') == Some(name);
    }
    let Some(rest) = lock.strip_prefix("~$") else {
        return false;
    };
    let cut = name.char_indices().nth(2).map(|(i, _)| &name[i..]);
    !rest.is_empty() && (rest == name || Some(rest) == cut)
}

/// The sync folder now: every file and folder, by relative path, without
/// links, the engine's temporary files and excluded names.
pub fn scan(root: &Path, skip: &dyn Fn(&str, bool) -> bool) -> Scan {
    let mut out = Scan::default();
    let started = started().unwrap_or(0);
    let mut found_locks: Vec<(String, String)> = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                out.unreadable.push((rel, err(e)));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    out.unreadable.push((rel.clone(), err(e)));
                    break;
                }
            };
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue; // not UTF-8: OneDrive cannot hold it
            };
            if ops_sync::is_part(&name) {
                continue;
            }
            let path = join(&rel, &name);
            let meta = match entry.path().symlink_metadata() {
                Ok(meta) => meta,
                Err(e) => {
                    out.unreadable.push((path, err(e)));
                    continue;
                }
            };
            // One from before this computer started was left by a crash.
            if (name.starts_with(".~lock.") || name.starts_with("~$"))
                && ops_sync::mtime_of(&meta) >= started
            {
                found_locks.push((rel.clone(), name.clone()));
            }
            if skip(&path, meta.is_dir()) {
                continue;
            }
            if !(meta.is_dir() || meta.is_file()) {
                out.skipped.push(path);
                continue;
            }
            out.items.insert(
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
    for (folder, lock) in found_locks {
        let open = out
            .items
            .iter()
            .filter(|(p, l)| !l.is_dir && parent_of(p) == folder && locks(&lock, name_of(p)))
            .map(|(p, _)| p.clone());
        out.open.extend(open);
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

/// Exactly which version of a file on disk was read: any write changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    size: u64,
    inode: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

impl Stamp {
    fn of(m: &std::fs::Metadata) -> Self {
        Self {
            size: m.len(),
            inode: m.ino(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        }
    }
}

/// An unfinished upload, kept in the state database so that it continues
/// after a restart: only for the same version of the file, onto the same
/// version in OneDrive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Session {
    url: String,
    stamp: Stamp,
    etag: Option<String>,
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
    /// Their paths, at most [`LISTED`].
    pub held_list: Vec<String>,
    /// Open documents a newer version from OneDrive waits for.
    pub waiting: Vec<String>,
    /// Documents someone else is using: what was changed here waits.
    pub in_use: Vec<String>,
    /// Documents open here, locked for everyone else meanwhile.
    pub locked: Vec<String>,
    /// Files both sides changed, whose version from here is an earlier
    /// version of the file now.
    pub clashes: Vec<String>,
    pub quota_used: u64,
    pub quota_total: u64,
}

/// How many waiting deletions are listed by name.
const LISTED: usize = 200;

/// Deletions a pass is about to make, folders with all they hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deletions {
    /// Every item, by its OneDrive id.
    pub ids: HashSet<String>,
    /// The files: how many from OneDrive, how many from here, and which.
    pub from_cloud: u32,
    pub from_here: u32,
    pub paths: Vec<String>,
}

/// The deletions among `steps`: a folder counts as the files in it.
pub fn deletions(steps: &[Step], records: &[Record]) -> Deletions {
    let mut out = Deletions::default();
    for s in steps {
        let from_cloud = match s.op {
            Op::Sync(Action::TrashLocal) => true,
            Op::Sync(Action::DeleteRemote) => false,
            _ => continue,
        };
        let Some(r) = records.iter().find(|r| Some(&r.id) == s.id.as_ref()) else {
            continue;
        };
        let mut paths = Vec::new();
        for x in records.iter().filter(|x| is_under(&x.path, &r.path)) {
            out.ids.insert(x.id.clone());
            if !x.is_dir {
                paths.push(x.path.clone());
            }
        }
        if paths.is_empty() {
            paths.push(r.path.clone()); // an empty folder
        }
        let count = if from_cloud {
            &mut out.from_cloud
        } else {
            &mut out.from_here
        };
        *count += paths.len() as u32;
        out.paths.append(&mut paths);
    }
    out
}

/// Shared between the daemon's main thread and an account's worker.
#[derive(Default)]
pub struct Status {
    pub data: Mutex<StatusData>,
    pub cancel: AtomicBool,
    /// Folders kept in OneDrive only, as in the account's settings. Shared,
    /// not sent: it must hold from the moment they leave the sync folder.
    pub online_only: Mutex<Vec<String>>,
    /// The next pass reads the full listing (folders were chosen again).
    pub relist: AtomicBool,
    /// The deletions the user is being asked about (ids).
    asked: Mutex<HashSet<String>>,
    /// The answer, and the deletions it was given for: it never covers
    /// others that came later.
    answer: Mutex<Option<(bool, HashSet<String>)>>,
}

impl Status {
    /// The user's answer to the held deletions: yes, or no (put them back
    /// where they were deleted).
    pub fn answer_deletions(&self, delete: bool) {
        if let (Ok(asked), Ok(mut answer)) = (self.asked.lock(), self.answer.lock()) {
            *answer = (!asked.is_empty()).then(|| (delete, asked.clone()));
        }
    }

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
    /// Documents open now (as of the scan).
    open: HashSet<String>,
    /// Documents someone else is using, found in this pass.
    in_use: Vec<String>,
    /// Items OneDrive does not lock (asked once each).
    unlockable: HashSet<String>,
}

/// What became of this computer's version of a file both sides changed.
enum Kept {
    /// It is in the file's history (or the next pass tries again).
    InHistory,
    /// OneDrive keeps no history here: it has to stay beside the file.
    /// With the item as it is now.
    Beside(Box<CloudItem>),
}

/// A clash being settled: put away before anything is sent, so that one cut
/// short is taken up again.
#[derive(Debug, Serialize, Deserialize)]
struct Swap {
    /// The version id of OneDrive's side.
    theirs: String,
    /// The content of this computer's side.
    mine: Option<String>,
}

/// Unlocks every document: the account is signed out, or the daemon stops.
pub fn unlock_all(store: &Store, client: &Client, drive: &str) {
    for (id, was) in store.metas("lock:") {
        unlock(store, client, drive, &id, &was);
    }
}

/// Unlocks one: `was` is the content it had when it was locked.
fn unlock(store: &Store, client: &Client, drive: &str, id: &str, was: &str) {
    let now = store.by_id(id).and_then(|r| r.hash).unwrap_or_default();
    let result = if now == was {
        client.discard_check_out(drive, id)
    } else {
        client.check_in(drive, id)
    };
    // Refused: it is not locked (any more), or no longer there.
    if matches!(result, Ok(()) | Err(Error::Status(400..=428, _))) {
        let _ = store.set_meta(&format!("lock:{id}"), None);
    }
}

/// In test builds, dies here when a scenario asks for it (once): between a
/// change and its record.
fn crash_point(at: &str) {
    if cfg!(feature = "e2e")
        && let Some(file) = std::env::var_os("STEWARD_CLOUD_CRASH_FILE")
        && std::fs::read_to_string(&file).is_ok_and(|wanted| wanted.trim() == at)
    {
        let _ = std::fs::remove_file(&file); // E2-13 allow: the test's own request
        std::process::abort();
    }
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
            open: HashSet::new(),
            in_use: Vec::new(),
            unlockable: HashSet::new(),
        }
    }

    /// Locks the documents opened since the last pass.
    fn lock_open(&mut self) {
        self.in_use.clear();
        // Told to stop (sign-out, quit): the locks are being released, and
        // one taken now would be left behind (E15-26).
        if !self.settings.lock_open || self.status.cancel.load(Ordering::SeqCst) {
            return;
        }
        let drive = self.account.drive_id.clone();
        let mut open: Vec<String> = self.open.iter().cloned().collect();
        open.sort();
        for path in open {
            let Some(r) = self.store.by_path(&path) else {
                continue;
            };
            let key = format!("lock:{}", r.id);
            if self.unlockable.contains(&r.id) || self.store.meta(&key).is_some() {
                continue;
            }
            // Noted first: a lock never outlives a crash unnoticed.
            let _ = self
                .store
                .set_meta(&key, Some(r.hash.as_deref().unwrap_or_default()));
            match self.client.check_out(&drive, &r.id) {
                Ok(()) => crash_point("lock"),
                Err(e) => {
                    let _ = self.store.set_meta(&key, None);
                    match e {
                        Error::Status(423, _) => self.in_use.push(path),
                        Error::Status(400..=428, _) => {
                            self.unlockable.insert(r.id);
                        }
                        _ => {} // the next pass asks again
                    }
                }
            }
        }
    }

    /// Unlocks the documents closed since, once what was saved is sent.
    fn unlock_closed(&self) {
        for (id, was) in self.store.metas("lock:") {
            if let Some(r) = self.store.by_id(&id).filter(|_| self.settings.lock_open) {
                let here = self.root.resolve(&r.path).ok();
                let here = here.and_then(|p| p.symlink_metadata().ok());
                let unsent = here.is_some_and(|m| {
                    Some(m.len()) != r.local_size || Some(ops_sync::mtime_of(&m)) != r.local_mtime
                });
                if self.open.contains(&r.path) || unsent && r.problem.is_none() {
                    continue;
                }
            }
            unlock(&self.store, &self.client, &self.account.drive_id, &id, &was);
        }
    }

    /// Paths of the items noted under `prefix`.
    fn noted(&self, prefix: &str) -> Vec<String> {
        let ids = self.store.metas(prefix).into_iter();
        let mut paths: Vec<String> = ids
            .filter_map(|(id, _)| self.store.by_id(&id).map(|r| r.path))
            .collect();
        paths.sort();
        paths
    }

    /// Clashes cut short (see `keep_in_history`): this computer's version is on
    /// top. OneDrive's goes back there, and the pass settles it as usual.
    fn resume_swaps(&self) {
        let drive = &self.account.drive_id;
        for (id, text) in self.store.metas("swap:") {
            let key = format!("swap:{id}");
            let done = match serde_json::from_str::<Swap>(&text) {
                Ok(swap) => match self.client.item_by_id(drive, &id) {
                    Ok(now) if now.quick_xor_hash() == swap.mine.as_deref() => {
                        let back = self.client.restore_version(drive, &id, &swap.theirs);
                        matches!(back, Ok(()) | Err(Error::Status(400..=422, _)))
                    }
                    Ok(_) | Err(Error::Status(404, _)) => true,
                    Err(_) => false,
                },
                Err(_) => true,
            };
            if done {
                let _ = self.store.set_meta(&key, None);
            }
        }
    }

    /// Documents opened read-only while offline can be edited again.
    fn make_writable(&self) {
        for (path, _) in self.store.metas("readonly:") {
            if let Ok(abs) = self.root.resolve(&path) {
                let _ = self.root.set_read_only(&abs, false);
            }
            let _ = self.store.set_meta(&format!("readonly:{path}"), None);
        }
    }

    fn keep(&self, path: &str, is_dir: bool, size: u64) -> bool {
        if config::excluded(&self.settings, &self.account, path) {
            return false;
        }
        let online = self.status.online_only.lock().ok();
        if online.is_some_and(|o| o.iter().any(|f| is_under(path, f))) {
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

        if self.status.relist.swap(false, Ordering::SeqCst) {
            let _ = self.store.set_meta("delta", None);
        }

        // OneDrive's changes. An expired position means a full listing,
        // after which anything not listed was deleted there.
        self.resume_swaps();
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
        self.make_writable();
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
        if let Some((_, why)) = local.unreadable.iter().find(|(p, _)| p.is_empty()) {
            return Err(Error::Network(format!(
                "the sync folder cannot be read ({why}); nothing was changed"
            )));
        }
        // An emptied folder may be a disk that is not there: its deletions
        // wait for a yes, however few they are.
        let emptied = local.items.is_empty() && records.iter().any(|r| r.local_size.is_some());

        let root_abs = self.root.root().to_path_buf();
        let mut hash_of = |p: &str| hash_file(&root_abs.join(p));
        let keep = |p: &str, d: bool, s: u64| self.keep(p, d, s);
        let mut steps = plan(&records, &changed, &local, &mut hash_of, &keep);

        // A folder is about to be deleted in OneDrive with all it holds:
        // look once more, so nothing that arrived there since is lost.
        let whole: Vec<&Record> = steps
            .iter()
            .filter(|s| s.op == Op::Sync(Action::DeleteRemote))
            .filter_map(|s| records.iter().find(|r| Some(&r.id) == s.id.as_ref()))
            .filter(|r| r.is_dir)
            .collect();
        let mut look_again = false;
        if !whole.is_empty() {
            let (since, _) = self.client.delta_all(&drive, Some(&link))?;
            let since = resolve(since, &records, &self.root_id);
            let busy: HashSet<&str> = whole
                .iter()
                .filter(|r| {
                    let inside = |p: &String| p != &r.path && is_under(p, &r.path);
                    since.values().any(|c| c.path.as_ref().is_some_and(inside))
                })
                .map(|r| r.id.as_str())
                .collect();
            look_again = !busy.is_empty();
            steps.retain(|s| {
                s.op != Op::Sync(Action::DeleteRemote)
                    || s.id.as_deref().is_none_or(|id| !busy.contains(id))
            });
        }

        // Large deletions wait for a yes.
        let planned = deletions(&steps, &records);
        let limit = self.settings.large_deletion;
        let many = limit > 0 && (planned.from_cloud > limit || planned.from_here > limit)
            || emptied && planned.from_here > 0;
        let answer = self.status.answer.lock().ok().and_then(|mut a| a.take());
        let answer = answer
            .filter(|(_, asked)| planned.ids.is_subset(asked))
            .map(|(delete, _)| delete);
        let held = many && answer.is_none();
        let rejected = many && answer == Some(false);
        if let Ok(mut asked) = self.status.asked.lock() {
            *asked = if held {
                planned.ids.clone()
            } else {
                HashSet::new()
            };
        }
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
                    }
                    _ => {}
                }
            }
            steps.retain(|s| s.op != Op::Sync(Action::DeleteRemote));
            // Uploads of deleted folders need their contents too: the next
            // pass finds them as new.
            steps.sort_by(|a, b| a.path.cmp(&b.path));
        } else if held {
            steps.retain(|s| !matches!(s.op, Op::Sync(Action::TrashLocal | Action::DeleteRemote)));
        }
        self.status.set(|s| {
            (s.held_deletions, s.held_list) = if held {
                let mut list = planned.paths.clone();
                list.truncate(LISTED);
                ((planned.from_cloud, planned.from_here), list)
            } else {
                Default::default()
            };
            s.state = "syncing".into();
            s.done = 0;
            s.total = steps.len() as u64;
            s.problems.clear();
            s.waiting = steps
                .iter()
                .filter(|s| s.op == Op::Wait && local.holds_open(&s.path))
                .map(|s| s.path.clone())
                .collect();
        });

        let mut summary = Summary {
            again: rejected || look_again,
            ..Summary::default()
        };
        self.open = local.open.clone();
        self.lock_open();
        // What went wrong last time is listed again below if it still does.
        let _ = self.store.clear_problems();
        for (path, why) in &local.unreadable {
            self.problem(path, format!("cannot be read ({why}); left alone"));
        }
        let mut cloud_failed = false;
        // Items (and folders) whose move did not work: what was planned at
        // the new place waits for the next pass.
        let mut stuck_ids: HashSet<String> = HashSet::new();
        let mut stuck_paths: Vec<String> = Vec::new();
        for step in &steps {
            if self.cancelled() {
                cloud_failed = true;
                break;
            }
            // Leaving out a change from OneDrive must not lose it: the
            // position stays, and the same list comes back next time.
            let from_cloud = matches!(
                step.op,
                Op::Wait
                    | Op::Sync(
                        Action::Download
                            | Action::MoveLocal(_)
                            | Action::TrashLocal
                            | Action::Conflict
                    )
            );
            if step.op == Op::Wait {
                cloud_failed = true;
                continue;
            }
            if step.id.as_ref().is_some_and(|id| stuck_ids.contains(id))
                || stuck_paths.iter().any(|p| is_under(&step.path, p))
            {
                cloud_failed |= from_cloud;
                continue;
            }
            self.status.set(|s| s.current = vec![step.path.clone()]);
            let result = self.apply(step, &mut changed, &mut summary);
            if let Err(message) = result {
                summary.failed += 1;
                cloud_failed |= from_cloud;
                if let Op::Sync(Action::MoveLocal(to) | Action::MoveRemote(to)) = &step.op {
                    stuck_ids.extend(step.id.clone());
                    stuck_paths.push(to.clone());
                }
                if message.starts_with("sign-in needed") {
                    return Err(Error::SignIn(message));
                }
                if message == IN_USE {
                    summary.failed -= 1;
                    if !self.in_use.contains(&step.path) {
                        self.in_use.push(step.path.clone());
                    }
                } else {
                    self.problem(&step.path, message);
                }
            }
            self.status.set(|s| s.done += 1);
        }
        self.unlock_closed();
        let (in_use, locked) = (std::mem::take(&mut self.in_use), self.noted("lock:"));
        let clashes = self.noted("clash:");
        self.status.set(|s| {
            s.in_use = in_use;
            s.locked = locked;
            s.clashes = clashes;
        });
        // Keep the new position only when every change from OneDrive was
        // applied (or held): otherwise the same list comes back next time.
        if !cloud_failed && !link.is_empty() && !held && !rejected {
            let _ = self.store.set_meta("delta", Some(&link));
        }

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

    /// A record with what OneDrive says about the item now, for one whose
    /// content did not change.
    fn refreshed(r: Record, c: &CloudItem) -> Record {
        Record {
            parent_id: c.parent_id.clone().or(r.parent_id),
            etag: c.etag.clone(),
            ctag: c.ctag.clone().or(r.ctag),
            web_url: c.web_url.clone().or(r.web_url),
            ..r
        }
    }

    /// Renames something on this computer to a free name beside it, with
    /// the computer's name in it.
    fn step_aside(&self, abs: &Path) -> Result<std::path::PathBuf, String> {
        let dir = abs.parent().ok_or("no folder")?;
        let name = abs.file_name().unwrap_or_default().to_string_lossy();
        let free = reconcile::conflict_name(&name, &self.computer, &|n| {
            dir.join(n).symlink_metadata().is_ok()
        });
        self.root.rename_aside(abs, &free).map_err(err)
    }

    fn cloud_item(item: &DriveItem) -> CloudItem {
        let mut map = resolve(vec![item.clone()], &[], "");
        map.remove(&item.id).unwrap_or_default()
    }

    fn apply(
        &mut self,
        step: &Step,
        changed: &mut HashMap<String, CloudItem>,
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
        // record follows. Transfers and moves name their path themselves.
        let path = match (&step.op, &record) {
            (
                Op::Resend | Op::Sync(Action::Upload | Action::Download | Action::MoveLocal(_)),
                _,
            )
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
                if let Some(old) = record {
                    r.pin = old.pin;
                    if r.hash == old.hash {
                        r.local_hash = old.local_hash;
                    }
                }
                if !r.is_dir && r.hash.is_none() {
                    r.hash = self.root.resolve(&path).ok().and_then(|p| hash_file(&p));
                }
                self.store.put(&r).map_err(err)
            }
            Op::Wait => Ok(()),
            Op::Refresh => {
                let (Some(r), Some(c)) = (record, cloud) else {
                    return Ok(());
                };
                self.store.put(&Self::refreshed(r, &c)).map_err(err)
            }
            Op::Resend => {
                if let Some(r) = &record {
                    self.store.remove(&r.id).map_err(err)?;
                }
                self.upload(&path, None, summary)?;
                summary.uploaded += 1;
                Ok(())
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
            Op::Sync(Action::Forget) => self.store.remove_tree(&path).map_err(err),
            Op::Sync(Action::Download) => {
                let c = cloud.ok_or("nothing to download")?;
                // Looked at now: a step before this one may have moved it.
                let target = self.root.resolve(&path).map_err(err)?;
                let here = target.symlink_metadata().is_ok();
                // On demand: list it, download only what is kept on this device.
                if self.account.mode == config::Mode::OnDemand && !c.is_dir && !here {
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
                    .filter(|_| here);
                self.download(&c, &path, expected)?;
                summary.downloaded += 1;
                Ok(())
            }
            Op::Sync(Action::Upload) => {
                self.upload(&path, record.as_ref(), summary)?;
                summary.uploaded += 1;
                Ok(())
            }
            Op::Sync(Action::TrashLocal) => {
                let abs = self.root.resolve(&path).map_err(err)?;
                if abs.symlink_metadata().is_ok() {
                    self.root.trash_item(&abs).map_err(err)?;
                }
                crash_point("trash");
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
                let drive = self.account.drive_id.clone();
                let deleted = self.client.delete(&drive, &r.id, if_match); // E2-13 allow: OneDrive item, not a file
                match deleted {
                    Ok(()) => {}
                    Err(Error::Status(412, _)) => {
                        let now = self.client.item_by_id(&drive, &r.id).map_err(err)?;
                        let now = Self::cloud_item(&now);
                        if !same_content(&now, &r) {
                            // Edited in OneDrive meanwhile: it comes back.
                            return self.download(&now, &path, None);
                        }
                        self.client
                            .delete(&drive, &r.id, now.etag.as_deref()) // E2-13 allow: OneDrive item, not a file
                            .map_err(err)?;
                    }
                    Err(e) => return Err(err(e)),
                }
                crash_point("delete");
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
                if &path != to {
                    let from = self.root.resolve(&path).map_err(err)?;
                    let dest = self.root.resolve(to).map_err(err)?;
                    if from.symlink_metadata().is_ok() {
                        // Something not synced yet has the name: it steps
                        // aside, and is sent on the next pass.
                        if dest.symlink_metadata().is_ok() && self.store.by_path(to).is_none() {
                            self.step_aside(&dest)?;
                            summary.again = true;
                        }
                        self.root.move_item(&from, &dest).map_err(err)?;
                        crash_point("move-here");
                    }
                }
                if &r.path != to {
                    self.store.move_tree(&r.path, to).map_err(err)?;
                    self.store.log(ops_sync::now(), "move", to, Some(&r.path));
                }
                // The local size and time stay those of the last sync: if
                // the file was edited too, that is still to be sent.
                let mut moved = Record {
                    path: to.clone(),
                    ..r
                };
                if let Some(c) = &cloud {
                    moved.parent_id = c.parent_id.clone();
                    if same_content(c, &moved) {
                        moved = Self::refreshed(moved, c);
                    }
                }
                self.store.put(&moved).map_err(err)
            }
            Op::Sync(Action::MoveRemote(to)) => {
                let r = record.ok_or("no record")?;
                if let Some(problem) = names::check_path(to) {
                    return Err(format!("OneDrive does not allow this name: {problem:?}"));
                }
                let parent = self.parent_cloud_id(to)?;
                // Only the version this decision was made on is moved: the
                // one just listed, or the one last synced.
                let seen = cloud.as_ref().and_then(|c| c.etag.clone());
                let if_match = seen.filter(|_| !r.is_dir);
                let send = |tag: Option<&str>| {
                    let drive = &self.account.drive_id;
                    let name = Some(name_of(to));
                    self.client
                        .move_item(drive, &r.id, Some(&parent), name, tag)
                };
                let item = match send(if_match.as_deref()) {
                    Err(Error::Status(412, _)) => {
                        summary.again = true;
                        let now = self.client.item_by_id(&self.account.drive_id, &r.id);
                        let now = Self::cloud_item(&now.map_err(err)?);
                        let before = cloud.as_ref().map(|c| Self::record_of(c, to));
                        if !before.is_some_and(|b| same_content(&now, &b)) {
                            return Err(
                                "changed in OneDrive just now; it will be looked at again".into()
                            );
                        }
                        send(now.etag.as_deref()).map_err(err)?
                    }
                    other => other.map_err(err)?,
                };
                crash_point("move-there");
                self.store.move_tree(&r.path, to).map_err(err)?;
                self.store.log(ops_sync::now(), "move", to, Some(&r.path));
                // The local size and time, as for a local move, stay those
                // of the last sync. The new version tag is ours only while
                // the content is what was last synced.
                let known = changed.get(&r.id).is_none_or(|c| same_content(c, &r));
                let mut moved = Record {
                    path: to.clone(),
                    parent_id: Some(parent.clone()),
                    ..r
                };
                if known {
                    moved.etag = item.etag.clone();
                    moved.ctag = item.ctag.clone().or(moved.ctag);
                }
                if let Some(c) = changed.get_mut(&moved.id) {
                    c.etag = item.etag.clone();
                    c.ctag = item.ctag.clone().or(c.ctag.take());
                    c.parent_id = Some(parent);
                    c.path = Some(to.clone());
                }
                self.store.put(&moved).map_err(err)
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
        let (part, got) = self.fetch(c, &target)?;
        self.root
            .finish(part, &target, Some(c.mtime), expected)
            .map_err(|e| format!("not replaced: {e}"))?;
        crash_point("download");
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

    /// A file's content from OneDrive, whole and checked, beside its place;
    /// and its hash.
    fn fetch(&self, c: &CloudItem, target: &Path) -> Result<(ops_sync::Download, String), String> {
        let mut part = self.root.begin(target).map_err(err)?;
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
        Ok((part, got))
    }

    /// Sends a file's content: small ones at once, larger ones in pieces.
    fn send_file(
        &self,
        path: &str,
        file: &std::fs::File,
        stamp: Stamp,
        target: &Target,
        unchanged: &dyn Fn() -> bool,
    ) -> Result<DriveItem, Error> {
        let drive = &self.account.drive_id;
        let failed = |e: std::io::Error| Error::Network(e.to_string());
        if stamp.size <= graph::SIMPLE_UPLOAD_MAX {
            let mut bytes = vec![0u8; stamp.size as usize];
            file.read_exact_at(&mut bytes, 0).map_err(failed)?;
            if !unchanged() {
                return Err(Error::Changed);
            }
            return self.client.upload_small(drive, target, &bytes);
        }
        let etag = match target {
            Target::Item { etag, .. } => etag.clone(),
            Target::New { .. } => None,
        };
        let key = format!("upload:{path}");
        let saved = self.store.meta(&key);
        let session = saved.and_then(|text| serde_json::from_str::<Session>(&text).ok());
        let session = match session {
            Some(s) if s.stamp == stamp && s.etag == etag => s,
            old => {
                if let Some(old) = old {
                    self.client.cancel_session(&old.url);
                }
                let new = Session {
                    url: self.client.upload_session(drive, target)?,
                    stamp,
                    etag,
                };
                let _ = self
                    .store
                    .set_meta(&key, serde_json::to_string(&new).ok().as_deref());
                new
            }
        };
        let result = self.client.upload_large(
            &session.url,
            stamp.size,
            &mut |offset, buf| file.read_exact_at(buf, offset),
            unchanged,
            &|| self.cancelled(),
        );
        match &result {
            // Interrupted: it can go on from there.
            Err(Error::Cancelled | Error::Network(_) | Error::SignIn(_)) => {}
            Err(Error::Status(429 | 500.., _)) => {}
            Err(Error::Changed) => {
                self.client.cancel_session(&session.url);
                let _ = self.store.set_meta(&key, None);
            }
            _ => {
                let _ = self.store.set_meta(&key, None);
            }
        }
        result
    }

    fn upload(
        &mut self,
        path: &str,
        record: Option<&Record>,
        summary: &mut Summary,
    ) -> Result<(), String> {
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
            crash_point("folder");
            let c = Self::cloud_item(&item);
            let r = self.local_record(Self::record_of(&c, path), path);
            return self.store.put(&r).map_err(err);
        }

        let mtime = ops_sync::mtime_of(&meta);
        let stamp = Stamp::of(&meta);
        // Whether it is still the version that is being sent.
        let unchanged = || {
            abs.symlink_metadata()
                .is_ok_and(|now| Stamp::of(&now) == stamp)
        };
        let mut target = match record {
            Some(r) => Target::Item {
                id: r.id.clone(),
                etag: r.etag.clone(),
            },
            None => Target::New {
                parent: parent_id.clone(),
                name: name.clone(),
            },
        };
        let file = std::fs::File::open(&abs).map_err(err)?;
        let mut sent = self.send_file(path, &file, stamp, &target, &unchanged);
        if let (Err(Error::Status(412, _)), Some(r)) = (&sent, record) {
            // Someone changed the item. If its content is still what was
            // last synced, only its details changed: send to that version.
            let now = self.client.item_by_id(&drive, &r.id).map_err(err)?;
            let now = Self::cloud_item(&now);
            if !now.deleted && same_content(&now, r) {
                target = Target::Item {
                    id: now.id,
                    etag: now.etag,
                };
                sent = self.send_file(path, &file, stamp, &target, &unchanged);
            }
        }
        let item = match sent {
            Ok(item) => item,
            // The next pass sends the new version.
            Err(Error::Changed) => {
                summary.again = true;
                return Ok(());
            }
            // The name was taken, or the item edited, a moment ago. Or it
            // was this very upload, and only its answer was lost: a
            // conflict between equal contents is none.
            // Not while the document is open; the change is on the next list.
            Err(Error::Status(412, _)) if self.open.contains(path) => return Ok(()),
            Err(Error::Status(409 | 412, _)) => {
                let there = match record {
                    Some(r) => self.client.item_by_id(&drive, &r.id).map(Some),
                    None => self.client.item_by_name(&drive, &parent_id, &name),
                };
                let there = there.map_err(err)?;
                let there = there.ok_or("OneDrive refused the name; it will be tried again")?;
                return self.conflict(&Self::cloud_item(&there), path, record, summary);
            }
            Err(e) => return Err(err(e)),
        };
        crash_point("upload");
        let here = hash_file(&abs).filter(|_| unchanged());
        let there = item.quick_xor_hash().map(str::to_string);
        // OneDrive for Business and SharePoint write their own details into
        // Office files as they arrive. The two then differ and are in step
        // all the same. With any other file, or a personal account, it is
        // damage: sent again, unless the very same thing came back twice.
        let altered = here.is_some() && there.is_some() && here != there;
        let accepted = self.account.kind != config::Kind::Personal && names::is_office(&name)
            || record.is_some_and(|r| r.hash == there);
        if altered && !accepted {
            let mut r = Self::record_of(&Self::cloud_item(&item), path);
            r.local_hash = Some(String::new()); // no content matches: still to be sent
            self.store.put(&r).map_err(err)?;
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
        r.hash = there.or_else(|| here.clone());
        r.local_hash = here.filter(|_| altered);
        // Changed while it was being sent: leave the local stats unset so
        // the next pass sends it again.
        let now = self.local_record(r.clone(), path);
        if unchanged() {
            r = now;
        }
        self.store.put(&r).map_err(err)?;
        self.store.log(ops_sync::now(), "upload", path, None);
        Ok(())
    }

    /// Both sides changed a file they share: OneDrive's version stays, and
    /// this computer's becomes an earlier version of the same file. It is
    /// sent, then OneDrive's goes back on top, each only if nobody else
    /// changed the file in between.
    fn keep_in_history(
        &mut self,
        c: &CloudItem,
        path: &str,
        summary: &mut Summary,
    ) -> Result<Kept, String> {
        let drive = self.account.drive_id.clone();
        // A file that was changed since it was shared and has one version
        // only: no history is kept here.
        let before = self.client.version_ids(&drive, &c.id).map_err(err)?;
        if before.len() < 2 {
            return Ok(Kept::Beside(Box::new(c.clone())));
        }
        let abs = self.root.resolve(path).map_err(err)?;
        let meta = abs.symlink_metadata().map_err(err)?;
        let stamp = Stamp::of(&meta);
        let unchanged = || {
            abs.symlink_metadata()
                .is_ok_and(|now| Stamp::of(&now) == stamp)
        };
        let file = std::fs::File::open(&abs).map_err(err)?;
        let swap = Swap {
            theirs: before[0].clone(),
            mine: hash_file(&abs),
        };
        let (part, theirs) = self.fetch(c, &abs)?;
        let key = format!("swap:{}", c.id);
        let _ = self
            .store
            .set_meta(&key, serde_json::to_string(&swap).ok().as_deref());

        let to = |etag: Option<String>| Target::Item {
            id: c.id.clone(),
            etag,
        };
        let mine = match self.send_file(path, &file, stamp, &to(c.etag.clone()), &unchanged) {
            Ok(item) => item,
            Err(e) => {
                self.root.discard(part);
                return match e {
                    // Refused: nothing was sent.
                    Error::Status(..) | Error::Changed => {
                        let _ = self.store.set_meta(&key, None);
                        if matches!(e, Error::Changed | Error::Status(409 | 412, _)) {
                            // Changed again meanwhile: the next pass looks anew.
                            summary.again = true;
                            return Ok(Kept::InHistory);
                        }
                        Err(err(e))
                    }
                    // Perhaps it was: `resume_swaps` finds out.
                    e => Err(err(e)),
                };
            }
        };
        crash_point("history");
        let ids = self.client.version_ids(&drive, &c.id).unwrap_or_default();
        let version = ids.first().cloned();

        let back = part.content().map_err(err).and_then(|content| {
            let stamp = Stamp::of(&content.metadata().map_err(err)?);
            let send = |etag| self.send_file(path, &content, stamp, &to(etag), &|| true);
            let sent = send(mine.etag.clone());
            if let Err(Error::Status(412, _)) = &sent {
                // SharePoint may touch a file just after it arrived.
                let now = self.client.item_by_id(&drive, &c.id).map_err(err)?;
                if now.quick_xor_hash() == mine.quick_xor_hash() {
                    return Ok(send(now.etag));
                }
            }
            Ok(sent)
        });
        let item = match back {
            Ok(Ok(item)) => item,
            Ok(Err(Error::Status(412, _))) => {
                // Someone went on from this computer's version. Theirs is
                // current then, and both of these are in the history.
                self.root.discard(part);
                let _ = self.store.set_meta(&key, None);
                let mut r = Self::record_of(&Self::cloud_item(&mine), path);
                r.local_hash = swap.mine.filter(|h| Some(h) != r.hash.as_ref());
                let seen = self.local_record(r.clone(), path);
                if unchanged() {
                    r = seen;
                }
                self.store.put(&r).map_err(err)?;
                let _ = self.store.set_meta("delta", None);
                summary.again = true;
                return Ok(Kept::InHistory);
            }
            Ok(Err(e)) => {
                self.root.discard(part);
                return Err(err(e));
            }
            Err(e) => {
                self.root.discard(part);
                return Err(e);
            }
        };
        let _ = self.store.set_meta(&key, None);
        let item = self
            .client
            .set_mtime(&drive, &item.id, c.mtime)
            .unwrap_or(item);
        let now = Self::cloud_item(&item);
        let ids = self.client.version_ids(&drive, &c.id).unwrap_or_default();
        let Some(version) = version.filter(|v| ids.contains(v)) else {
            self.root.discard(part);
            return Ok(Kept::Beside(Box::new(now)));
        };
        let expected = (stamp.size, ops_sync::mtime_of(&meta));
        if self
            .root
            .finish(part, &abs, Some(c.mtime), Some(expected))
            .is_err()
        {
            // Saved once more meanwhile: that version is next.
            summary.again = true;
            return Ok(Kept::InHistory);
        }
        let mut r = self.local_record(Self::record_of(&now, path), path);
        r.local_hash = Some(theirs).filter(|h| Some(h) != r.hash.as_ref());
        if let Some(old) = self.store.by_id(&c.id).filter(|old| old.pin == "pinned") {
            r.pin = old.pin;
        }
        self.store.put(&r).map_err(err)?;
        let _ = self
            .store
            .set_meta(&format!("clash:{}", c.id), Some(&version));
        self.store.log(
            ops_sync::now(),
            "conflict",
            path,
            Some("both changed; this computer's version is in the version history"),
        );
        Ok(Kept::InHistory)
    }

    fn conflict(
        &mut self,
        c: &CloudItem,
        path: &str,
        record: Option<&Record>,
        summary: &mut Summary,
    ) -> Result<(), String> {
        let abs = self.root.resolve(path).map_err(err)?;
        // The same content on both sides needs no second copy.
        if !c.is_dir && c.hash.is_some() && hash_file(&abs) == c.hash {
            let mut same = self.local_record(Self::record_of(c, path), path);
            if let Some(r) = record {
                same.pin = r.pin.clone();
            }
            return self.store.put(&same).map_err(err);
        }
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
            self.upload(path, Some(&base), summary)?;
            self.store.log(
                ops_sync::now(),
                "conflict",
                path,
                Some("kept this computer's newer copy"),
            );
            return Ok(());
        }
        let mut now = c.clone();
        if policy == ConflictPolicy::OneFile && !c.is_dir && record.is_some_and(|r| !r.is_dir) {
            match self.keep_in_history(c, path, summary)? {
                Kept::InHistory => return Ok(()),
                Kept::Beside(item) => now = *item,
            }
        }
        let c = &now;
        // The record lets go of the file first. Otherwise, after a crash here,
        // the set-aside copy would pass for the user's own rename.
        if let Some(r) = record.and_then(|r| self.store.by_id(&r.id)) {
            let r = Record {
                local_inode: None,
                ..r
            };
            self.store.put(&r).map_err(err)?;
        }
        let aside = self.step_aside(&abs)?;
        crash_point("aside");
        let aside_name = aside.file_name().unwrap_or_default().to_string_lossy();
        let keep_both =
            matches!(policy, ConflictPolicy::OneFile | ConflictPolicy::BothFiles) || c.is_dir;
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

    fn by_id(items: Vec<CloudItem>) -> HashMap<String, CloudItem> {
        items.into_iter().map(|c| (c.id.clone(), c)).collect()
    }

    fn run(
        records: &[Record],
        changed: Vec<CloudItem>,
        local: Vec<(&str, LocalItem)>,
    ) -> Vec<(String, Op)> {
        let changed = by_id(changed);
        let scan = Scan {
            items: local.into_iter().map(|(p, l)| (p.to_string(), l)).collect(),
            ..Scan::default()
        };
        plan_for(records, &changed, &scan)
    }

    fn plan_for(
        records: &[Record],
        changed: &HashMap<String, CloudItem>,
        scan: &Scan,
    ) -> Vec<(String, Op)> {
        let mut hash_of = |_: &str| Some("local-hash".to_string());
        plan(records, changed, scan, &mut hash_of, &|p, _, _| {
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
        assert_eq!(steps[0], ("Docs".into(), Op::Resend));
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

    /// Every way one file can move and be edited, on each side at once.
    #[test]
    fn a_file_moved_and_edited_keeps_both_changes() {
        let mv = |to: &str| Op::Sync(Action::MoveLocal(to.into()));
        let send = |to: &str| Op::Sync(Action::MoveRemote(to.into()));
        let run_one = |cloud_path: &str, cloud_hash: &str, path: &str, size: u64| {
            let mut l = here(false, 2);
            l.size = size;
            run(
                &[rec("f", "a.txt", false, 2)],
                vec![cloud("f", Some(cloud_path), Some(cloud_hash))],
                vec![(path, l)],
            )
        };
        // Renamed there, edited here.
        assert_eq!(
            run_one("b.txt", "h-f", "a.txt", 9),
            vec![
                ("a.txt".into(), mv("b.txt")),
                ("b.txt".into(), Op::Sync(Action::Upload))
            ]
        );
        // Renamed and edited there, edited here.
        assert_eq!(
            run_one("b.txt", "new", "a.txt", 9),
            vec![
                ("a.txt".into(), mv("b.txt")),
                ("b.txt".into(), Op::Sync(Action::Conflict))
            ]
        );
        // Edited there, renamed and edited here.
        assert_eq!(
            run_one("a.txt", "new", "c.txt", 9),
            vec![
                ("a.txt".into(), send("c.txt")),
                ("c.txt".into(), Op::Sync(Action::Conflict))
            ]
        );
        // Edited there, renamed here.
        assert_eq!(
            run_one("a.txt", "new", "c.txt", 5),
            vec![
                ("a.txt".into(), send("c.txt")),
                ("c.txt".into(), Op::Sync(Action::Download))
            ]
        );
        // Renamed to different names, edited here: moved from where it is.
        assert_eq!(
            run_one("b.txt", "h-f", "c.txt", 9),
            vec![
                ("c.txt".into(), mv("b.txt")),
                ("b.txt".into(), Op::Sync(Action::Upload))
            ]
        );
    }

    #[test]
    fn an_edit_in_a_folder_renamed_in_onedrive_is_sent_from_its_new_place() {
        let records = vec![rec("d", "Docs", true, 1), rec("f", "Docs/a.txt", false, 2)];
        let mut edited = here(false, 2);
        edited.size = 9;
        let steps = run(
            &records,
            vec![cloud("d", Some("Papers"), None)],
            vec![("Docs", here(true, 1)), ("Docs/a.txt", edited)],
        );
        assert_eq!(
            steps,
            vec![
                ("Docs".into(), Op::Sync(Action::MoveLocal("Papers".into()))),
                ("Papers/a.txt".into(), Op::Sync(Action::Upload)),
            ]
        );
    }

    #[test]
    fn a_file_replaced_by_a_folder_is_deleted_and_sent_as_new() {
        let steps = run(
            &[rec("f", "a", false, 2)],
            vec![],
            vec![("a", here(true, 8)), ("a/b.txt", here(false, 9))],
        );
        assert_eq!(
            steps,
            vec![
                ("a".into(), Op::Sync(Action::DeleteRemote)),
                ("a".into(), Op::Sync(Action::Upload)),
                ("a/b.txt".into(), Op::Sync(Action::Upload)),
            ]
        );
    }

    #[test]
    fn what_cannot_be_read_is_not_deleted() {
        let records = vec![
            rec("d", "Docs", true, 1),
            rec("f", "Docs/a.txt", false, 2),
            rec("l", "Pics", true, 3),
            rec("p", "Pics/b.jpg", false, 4),
        ];
        let scan = Scan {
            items: [("Docs".to_string(), here(true, 1))].into(),
            unreadable: vec![("Docs".into(), "denied".into())],
            // A link to another disk put in the folder's place.
            skipped: vec!["Pics".into()],
            ..Scan::default()
        };
        assert_eq!(plan_for(&records, &HashMap::new(), &scan), vec![]);
        // What OneDrive changed in there waits, and so does the whole
        // folder when it was deleted there.
        let mut gone = cloud("d", None, None);
        gone.deleted = true;
        let changed = by_id(vec![
            gone,
            cloud("p", Some("Pics/b.jpg"), Some("new")),
            cloud("n", Some("Pics/new.jpg"), Some("h")),
        ]);
        assert_eq!(
            plan_for(&records, &changed, &scan),
            vec![
                ("Docs".into(), Op::Wait),
                ("Pics/b.jpg".into(), Op::Wait),
                ("Pics/new.jpg".into(), Op::Wait),
            ]
        );
    }

    fn docs() -> Vec<Record> {
        vec![
            rec("d", "Docs", true, 1),
            rec("f", "Docs/a.txt", false, 2),
            rec("g", "Docs/b.txt", false, 3),
        ]
    }

    fn deleted(id: &str) -> CloudItem {
        CloudItem {
            deleted: true,
            ..cloud(id, None, None)
        }
    }

    #[test]
    fn a_folder_deleted_in_onedrive_keeps_what_was_edited_here() {
        let mut edited = here(false, 2);
        edited.size = 9;
        // Graph may list the folder alone, or each item in it.
        for listed in [
            vec![deleted("d")],
            vec![deleted("d"), deleted("f"), deleted("g")],
        ] {
            let steps = run(
                &docs(),
                listed,
                vec![
                    ("Docs", here(true, 1)),
                    ("Docs/a.txt", edited),
                    ("Docs/b.txt", here(false, 3)),
                ],
            );
            assert_eq!(
                steps,
                vec![
                    ("Docs".into(), Op::Resend),
                    ("Docs/a.txt".into(), Op::Resend),
                    ("Docs/b.txt".into(), Op::Sync(Action::TrashLocal)),
                ]
            );
        }
    }

    #[test]
    fn a_folder_deleted_here_keeps_what_was_changed_in_onedrive() {
        let steps = run(
            &docs(),
            vec![
                cloud("d", Some("Docs"), None),
                cloud("f", Some("Docs/a.txt"), Some("new")),
                cloud("n", Some("Docs/new.txt"), Some("h")),
            ],
            vec![],
        );
        assert_eq!(
            steps,
            vec![
                ("Docs".into(), Op::Sync(Action::Download)),
                ("Docs/a.txt".into(), Op::Sync(Action::Download)),
                ("Docs/b.txt".into(), Op::Sync(Action::DeleteRemote)),
                ("Docs/new.txt".into(), Op::Sync(Action::Download)),
            ]
        );
    }

    #[test]
    fn what_moved_out_of_a_deleted_folder_moves_first() {
        let steps = run(
            &docs(),
            vec![deleted("d"), cloud("f", Some("a.txt"), Some("h-f"))],
            vec![
                ("Docs", here(true, 1)),
                ("Docs/a.txt", here(false, 2)),
                ("Docs/b.txt", here(false, 3)),
            ],
        );
        assert_eq!(
            steps,
            vec![
                (
                    "Docs/a.txt".into(),
                    Op::Sync(Action::MoveLocal("a.txt".into()))
                ),
                ("Docs".into(), Op::Sync(Action::TrashLocal)),
            ]
        );
        let steps = run(&docs(), vec![], vec![("a.txt", here(false, 2))]);
        assert_eq!(
            steps,
            vec![
                (
                    "Docs/a.txt".into(),
                    Op::Sync(Action::MoveRemote("a.txt".into()))
                ),
                ("Docs".into(), Op::Sync(Action::DeleteRemote)),
            ]
        );
    }

    #[test]
    fn a_folder_moved_on_one_side_and_deleted_on_the_other_stays_whole() {
        let steps = run(&docs(), vec![cloud("d", Some("Papers"), None)], vec![]);
        assert_eq!(
            steps,
            vec![
                ("Papers".into(), Op::Sync(Action::Download)),
                ("Papers/a.txt".into(), Op::Sync(Action::Download)),
                ("Papers/b.txt".into(), Op::Sync(Action::Download)),
            ]
        );
        let steps = run(
            &docs(),
            vec![deleted("d")],
            vec![
                ("Papers", here(true, 1)),
                ("Papers/a.txt", here(false, 2)),
                ("Papers/b.txt", here(false, 3)),
            ],
        );
        assert_eq!(
            steps,
            vec![
                ("Papers".into(), Op::Resend),
                ("Papers/a.txt".into(), Op::Resend),
                ("Papers/b.txt".into(), Op::Resend),
            ]
        );
    }

    #[test]
    fn a_folder_deleted_and_made_again_in_onedrive_is_downloaded() {
        let steps = run(
            &docs()[..1],
            vec![deleted("d"), cloud("e", Some("Docs"), None)],
            vec![("Docs", here(true, 1))],
        );
        assert_eq!(
            steps,
            vec![
                ("Docs".into(), Op::Sync(Action::TrashLocal)),
                ("Docs".into(), Op::Sync(Action::Download)),
            ]
        );
    }

    #[test]
    fn a_folder_counts_as_the_files_in_it() {
        let mut records = docs();
        records.push(rec("e", "Empty", true, 9));
        let step = |id: &str, op| Step {
            id: Some(id.into()),
            path: String::new(),
            op: Op::Sync(op),
        };
        let steps = [
            step("d", Action::DeleteRemote),
            step("e", Action::TrashLocal),
        ];
        let found = deletions(&steps, &records);
        assert_eq!((found.from_cloud, found.from_here), (1, 2));
        assert_eq!(found.paths, ["Docs/a.txt", "Docs/b.txt", "Empty"]);
        assert_eq!(found.ids.len(), 4);
    }

    #[test]
    fn a_file_onedrive_altered_on_arrival_is_in_step() {
        let mut r = rec("f", "a.docx", false, 2);
        r.local_hash = Some("local-hash".into());
        let mut touched = here(false, 2);
        touched.mtime = 200;
        assert_eq!(
            run(&[r.clone()], vec![], vec![("a.docx", touched)]),
            vec![("a.docx".into(), Op::Adopt)],
            "the content sent last time"
        );
        r.local_hash = Some("other".into());
        assert_eq!(
            run(&[r], vec![], vec![("a.docx", touched)]),
            vec![("a.docx".into(), Op::Sync(Action::Upload))]
        );
    }

    #[test]
    fn lock_files_name_the_open_document() {
        assert!(locks(".~lock.Report.odt#", "Report.odt"));
        assert!(!locks(".~lock.Report.odt#", "Report 2.odt"));
        assert!(locks("~$a.docx", "a.docx"));
        assert!(locks("~$port.docx", "Report.docx"));
        assert!(!locks("~$port.docx", "Airport.docx"));
        assert!(!locks("Report.odt", "Report.odt"));
    }

    #[test]
    fn an_open_document_waits_for_its_newer_version() {
        let mut scan = Scan {
            items: [
                ("Docs".to_string(), here(true, 1)),
                ("Docs/a.txt".to_string(), here(false, 2)),
                ("Docs/b.txt".to_string(), here(false, 3)),
            ]
            .into(),
            open: ["Docs/a.txt".to_string()].into(),
            ..Scan::default()
        };
        let wait = |path: &str| (path.to_string(), Op::Wait);
        let newer = by_id(vec![
            cloud("f", Some("Docs/a.txt"), Some("new")),
            cloud("g", Some("Docs/b.txt"), Some("new")),
        ]);
        assert_eq!(
            plan_for(&docs(), &newer, &scan),
            vec![
                wait("Docs/a.txt"),
                ("Docs/b.txt".into(), Op::Sync(Action::Download)),
            ]
        );
        assert_eq!(
            plan_for(&docs(), &by_id(vec![deleted("d")]), &scan),
            vec![wait("Docs")]
        );
        let moved = by_id(vec![
            cloud("d", Some("Papers"), None),
            cloud("n", Some("Papers/new.txt"), Some("h")),
        ]);
        assert_eq!(
            plan_for(&docs(), &moved, &scan),
            vec![wait("Docs"), wait("Papers/new.txt")]
        );
        // Saved here while nothing changed there: sent as usual.
        scan.items.get_mut("Docs/a.txt").unwrap().size = 9;
        assert_eq!(
            plan_for(&docs(), &HashMap::new(), &scan),
            vec![("Docs/a.txt".into(), Op::Sync(Action::Upload))]
        );
    }

    #[test]
    fn a_new_version_tag_alone_is_only_noted() {
        let mut c = cloud("f", Some("a.txt"), Some("h-f"));
        c.etag = Some("e2".into());
        let steps = run(
            &[rec("f", "a.txt", false, 2)],
            vec![c],
            vec![("a.txt", here(false, 2))],
        );
        assert_eq!(steps, vec![("a.txt".into(), Op::Refresh)]);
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
