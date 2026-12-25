// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which folders the indexer watches, and the watches it holds (P14-T61).
//!
//! Every folder under the roots is indexed, but only the folders a person
//! works in are watched: not hidden folders (browser profiles, toolchains,
//! caches, editor servers) and not build output or dependencies. Those
//! change all the time on their own, and on a real home they are most of
//! the folders, so watching them spent the whole budget and left the rest
//! to a re-crawl every 15 minutes. The half-hourly quick crawl keeps them
//! up to date instead.
//!
//! The budget is half the system's inotify limit, read each time it
//! matters, because the limit can be raised while Steward runs (LXD, VS
//! Code and others raise it). Folders past the budget wait and are tried
//! again on every update, so they get watched as soon as there is room.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Folders of build output and dependencies, which change in bursts of
/// thousands of files that nobody watches by hand (P11-T07).
pub const QUIET_NAMES: &[&str] = &["node_modules", ".git", "__pycache__", ".venv"];

/// Where the system's inotify limit is. Test builds can point it at a file
/// of their own (`STEWARD_WATCH_LIMIT_FILE`), to lower and raise it.
pub fn limit_file() -> PathBuf {
    #[cfg(feature = "e2e")]
    if let Some(path) = std::env::var_os("STEWARD_WATCH_LIMIT_FILE") {
        return PathBuf::from(path);
    }
    PathBuf::from("/proc/sys/fs/inotify/max_user_watches")
}

/// The watches Steward may use: about half the user's inotify limit
/// (`text`, the limit file's contents), leaving the rest to other apps.
pub fn budget(text: Option<&str>) -> usize {
    text.and_then(|s| s.trim().parse::<usize>().ok())
        .map(|n| n / 2)
        .unwrap_or(4096)
        .clamp(256, 200_000)
}

/// Build output and dependency folders: indexed (their sizes count) but
/// not watched. Rust, Python and others mark cache folders with a
/// CACHEDIR.TAG file (the Cache Directory Tagging spec).
pub fn quiet(folder: &Path) -> bool {
    folder
        .components()
        .any(|c| QUIET_NAMES.iter().any(|q| c.as_os_str() == *q))
        || folder.join("CACHEDIR.TAG").exists()
        || folder
            .parent()
            .is_some_and(|p| p.join("CACHEDIR.TAG").exists())
}

/// Whether `folder` is hidden below the root it is under: a name starting
/// with a dot anywhere after the root. A root that is itself hidden (a
/// folder the person added on purpose) counts as visible.
pub fn hidden(folder: &Path, roots: &[PathBuf]) -> bool {
    let Some(inside) = roots
        .iter()
        .filter_map(|root| folder.strip_prefix(root).ok())
        .min_by_key(|inside| inside.components().count())
    else {
        return true; // not under any root: never watched
    };
    inside
        .components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
}

/// Whether the indexer should watch `folder`.
pub fn wanted(folder: &Path, roots: &[PathBuf]) -> bool {
    !hidden(folder, roots) && !quiet(folder)
}

/// A watch that can be stopped (a GIO file monitor, or a stand-in in tests).
pub trait Stop {
    fn stop(&self);
}

/// The watches held, and the folders waiting for room.
pub struct Watches<M: Stop> {
    held: HashMap<PathBuf, M>,
    waiting: HashSet<PathBuf>,
}

impl<M: Stop> Default for Watches<M> {
    fn default() -> Self {
        Self {
            held: HashMap::new(),
            waiting: HashSet::new(),
        }
    }
}

impl<M: Stop> Watches<M> {
    /// How many folders are watched.
    pub fn count(&self) -> usize {
        self.held.len()
    }

    /// How many wanted folders wait for room.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Brings the watches up to date and says whether some wanted folder
    /// still waits for room.
    ///
    /// First forgets folders that are gone or no longer `keep` (always,
    /// so a full budget never keeps dead watches), then watches the
    /// waiting folders and `folders`, shallowest first, while `budget`
    /// allows. `open` makes a watch; a folder it cannot watch is skipped.
    pub fn update(
        &mut self,
        folders: &[PathBuf],
        budget: usize,
        keep: impl Fn(&Path) -> bool,
        mut open: impl FnMut(&Path) -> Option<M>,
    ) -> bool {
        self.held.retain(|path, watch| {
            let stay = keep(path);
            if !stay {
                watch.stop();
            }
            stay
        });
        let mut todo: Vec<PathBuf> = self
            .waiting
            .drain()
            .chain(folders.iter().cloned())
            .filter(|f| !self.held.contains_key(f))
            .collect();
        todo.sort_by(|a, b| {
            (a.components().count(), a.as_path()).cmp(&(b.components().count(), b.as_path()))
        });
        todo.dedup();
        for folder in todo {
            if !keep(&folder) {
                continue;
            }
            if self.held.len() >= budget {
                self.waiting.insert(folder);
                continue;
            }
            if let Some(watch) = open(&folder) {
                self.held.insert(folder, watch);
            }
        }
        !self.waiting.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct Fake(Rc<Cell<usize>>);
    impl Stop for Fake {
        fn stop(&self) {
            self.0.set(self.0.get() + 1);
        }
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn the_budget_is_half_the_limit_within_bounds() {
        assert_eq!(budget(Some("65536\n")), 32_768);
        assert_eq!(budget(Some("1048576")), 200_000);
        assert_eq!(budget(Some("100")), 256);
        assert_eq!(budget(Some("nonsense")), 4096);
        assert_eq!(budget(None), 4096);
    }

    #[test]
    fn hidden_folders_below_a_root_are_not_wanted() {
        let roots = paths(&["/home/a", "/home/a/.config/notes"]);
        assert!(!hidden(Path::new("/home/a/Documents/Work"), &roots));
        assert!(hidden(Path::new("/home/a/.mozilla/profile"), &roots));
        assert!(hidden(
            Path::new("/home/a/Documents/.hidden/inside"),
            &roots
        ));
        // A hidden root added on purpose is watched, and so are its folders.
        assert!(!hidden(Path::new("/home/a/.config/notes/2026"), &roots));
        // Outside every root.
        assert!(hidden(Path::new("/srv/data"), &roots));
    }

    #[test]
    fn dependency_folders_are_not_wanted() {
        let roots = paths(&["/home/a"]);
        assert!(!wanted(Path::new("/home/a/src/app/node_modules/x"), &roots));
        assert!(wanted(Path::new("/home/a/src/app"), &roots));
    }

    #[test]
    fn past_the_budget_folders_wait_and_get_watched_when_there_is_room() {
        let stops = Rc::new(Cell::new(0));
        let mut w: Watches<Fake> = Watches::default();
        let all = paths(&["/h/a/b/c", "/h/a", "/h/a/b", "/h/d"]);
        let open = |_: &Path| Some(Fake(stops.clone()));
        assert!(w.update(&all, 2, |_| true, open));
        assert_eq!((w.count(), w.waiting()), (2, 2));
        // The shallowest are watched first.
        assert!(w.held.contains_key(Path::new("/h/a")) && w.held.contains_key(Path::new("/h/d")));
        // The limit goes up: the waiting folders are watched on the next
        // update, even one that names none of them.
        let open = |_: &Path| Some(Fake(stops.clone()));
        assert!(!w.update(&[], 100, |_| true, open));
        assert_eq!((w.count(), w.waiting()), (4, 0));
        assert_eq!(stops.get(), 0);
    }

    #[test]
    fn gone_folders_are_forgotten_even_when_the_budget_is_full() {
        let stops = Rc::new(Cell::new(0));
        let mut w: Watches<Fake> = Watches::default();
        let open = |_: &Path| Some(Fake(stops.clone()));
        w.update(&paths(&["/h/a", "/h/b", "/h/c"]), 2, |_| true, open);
        assert_eq!((w.count(), w.waiting()), (2, 1));
        // "/h/a" is deleted: its watch stops and "/h/c" takes its place.
        let open = |_: &Path| Some(Fake(stops.clone()));
        let waiting = w.update(&[], 2, |p| p != Path::new("/h/a"), open);
        assert!(!waiting);
        assert_eq!(stops.get(), 1);
        assert!(w.held.contains_key(Path::new("/h/c")));
        // A waiting folder that is deleted stops waiting.
        let open = |_: &Path| Some(Fake(stops.clone()));
        w.update(&paths(&["/h/e"]), 2, |p| p != Path::new("/h/a"), open);
        assert_eq!(w.waiting(), 1);
        let open = |_: &Path| Some(Fake(stops.clone()));
        assert!(!w.update(
            &[],
            2,
            |p| p != Path::new("/h/e") && p != Path::new("/h/a"),
            open
        ));
    }

    #[test]
    fn folders_no_longer_wanted_are_let_go() {
        let stops = Rc::new(Cell::new(0));
        let mut w: Watches<Fake> = Watches::default();
        let open = |_: &Path| Some(Fake(stops.clone()));
        w.update(&paths(&["/h/a", "/h/.b"]), 10, |_| true, open);
        let open = |_: &Path| Some(Fake(stops.clone()));
        w.update(&[], 10, |p| !p.to_string_lossy().contains("/."), open);
        assert_eq!((w.count(), stops.get()), (1, 1));
    }
}
