// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! File changes made by the OneDrive sync engine (ADR 0017, decision 4).
//!
//! The engine changes files only inside its own sync folder, and only
//! through here: the same safety rules as the rest of `ops` (no file is
//! replaced unless the caller says the old one is the version it last saw,
//! deletions go to the Trash), but these changes are not part of the
//! user's Undo history. Every path is checked to be inside the root.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::fsx;
use super::trash::Trash;

/// Temporary names start with this; the engine and the indexer ignore them.
pub const PART_PREFIX: &str = ".~steward-";
pub const PART_SUFFIX: &str = ".part";

/// One sync folder.
#[derive(Debug, Clone)]
pub struct SyncRoot {
    root: PathBuf,
    trash: Trash,
}

/// A download in progress: written to a temporary file beside the target,
/// moved into place by [`SyncRoot::finish`].
pub struct Download {
    pub temp: PathBuf,
    file: File,
}

impl Download {
    /// The content so far, to read.
    pub fn content(&self) -> io::Result<File> {
        File::open(&self.temp)
    }

    pub fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)
    }
}

impl Write for Download {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Whether a name is one of the engine's temporary files.
pub fn is_part(name: &str) -> bool {
    name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX)
}

impl SyncRoot {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            trash: Trash::new(Trash::default_home()),
        }
    }

    /// With a given Trash (tests).
    pub fn with_trash(root: PathBuf, trash: Trash) -> Self {
        Self { root, trash }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The absolute path for a path relative to the root, refusing anything
    /// that could leave it (`..`, absolute parts).
    pub fn resolve(&self, relative: &str) -> io::Result<PathBuf> {
        let rel = Path::new(relative.trim_start_matches('/'));
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("not a path inside the sync folder: {relative}"),
            ));
        }
        Ok(self.root.join(rel))
    }

    fn check_inside(&self, path: &Path) -> io::Result<()> {
        let rel = path
            .strip_prefix(&self.root)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "outside the sync folder"))?;
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "outside the sync folder",
            ));
        }
        // A link inside the root must not lead the change elsewhere.
        let mut walk = self.root.clone();
        for part in rel.parent().into_iter().flat_map(Path::components) {
            walk.push(part);
            if walk
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink())
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "a link inside the sync folder",
                ));
            }
        }
        Ok(())
    }

    /// Creates the sync folder itself if it is missing.
    pub fn ensure_root(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.root)
    }

    /// Starts a download for `target` (absolute, inside the root).
    pub fn begin(&self, target: &Path) -> io::Result<Download> {
        self.check_inside(target)?;
        let dir = target
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        std::fs::create_dir_all(dir)?;
        let temp = dir.join(format!(
            "{PART_PREFIX}{}{PART_SUFFIX}",
            fsx::file_name(target)
        ));
        let file = File::create(&temp)?;
        Ok(Download { temp, file })
    }

    /// Moves a finished download into place with the cloud's modification
    /// time. `expected` is the local file's (size, mtime) the engine last
    /// saw: the file is replaced only if it still matches; if it changed
    /// meanwhile, nothing is replaced and the caller treats it as a conflict.
    pub fn finish(
        &self,
        download: Download,
        target: &Path,
        mtime: Option<i64>,
        expected: Option<(u64, i64)>,
    ) -> io::Result<()> {
        self.check_inside(target)?;
        let Download { temp, file } = download;
        if let Some(seconds) = mtime {
            let at = UNIX_EPOCH + Duration::from_secs(seconds.max(0) as u64);
            file.set_modified(at)?;
        }
        file.sync_all()?;
        drop(file);
        let result = match (expected, target.symlink_metadata()) {
            (_, Err(_)) => fsx::rename_noreplace(&temp, target),
            (Some((size, seen)), Ok(meta)) if meta.len() == size && mtime_of(&meta) == seen => {
                std::fs::rename(&temp, target)
            }
            (_, Ok(_)) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "changed on this computer meanwhile",
            )),
        };
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }

    /// Makes a file read-only, or writable again by its owner.
    pub fn set_read_only(&self, path: &Path, on: bool) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        self.check_inside(path)?;
        let meta = path.symlink_metadata()?;
        if !meta.is_file() {
            return Err(io::Error::other("not a file"));
        }
        let mode = meta.permissions().mode();
        let mode = if on { mode & !0o222 } else { mode | 0o200 };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }

    /// Drops an unfinished download.
    pub fn discard(&self, download: Download) {
        let Download { temp, file } = download;
        drop(file);
        let _ = std::fs::remove_file(temp);
    }

    /// On demand ("Free up space"): removes the local copy of a file whose
    /// content is safely in OneDrive. `expected` is the (size, mtime) of the
    /// version known to be uploaded; a file changed since is kept.
    pub fn free(&self, path: &Path, expected: (u64, i64)) -> io::Result<()> {
        self.check_inside(path)?;
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.len() != expected.0 || mtime_of(&meta) != expected.1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "changed since it was uploaded; kept",
            ));
        }
        std::fs::remove_file(path)
    }

    // --- On demand: what apps do through the OneDrive folder's FUSE view.
    // These are the user's own changes made through the view; the engine
    // then sends them to OneDrive (which keeps deleted items in its
    // recycle bin).

    /// Opens a file for an app (read, or read and write).
    pub fn open(&self, path: &Path, write: bool, truncate: bool) -> io::Result<File> {
        self.check_inside(path)?;
        std::fs::OpenOptions::new()
            .read(true)
            .write(write)
            .truncate(write && truncate)
            .open(path)
    }

    /// Creates a new file for an app, never over an existing one.
    pub fn create(&self, path: &Path) -> io::Result<File> {
        self.check_inside(path)?;
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
    }

    /// An app deleted a file.
    pub fn remove(&self, path: &Path) -> io::Result<()> {
        self.check_inside(path)?;
        std::fs::remove_file(path)
    }

    /// An app deleted an empty folder.
    pub fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.check_inside(path)?;
        std::fs::remove_dir(path)
    }

    /// An app renamed, possibly over an existing file (editors save that
    /// way: write a new file, rename it over the old one).
    pub fn replace(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.check_inside(from)?;
        self.check_inside(to)?;
        std::fs::rename(from, to)
    }

    pub fn make_dir(&self, path: &Path) -> io::Result<()> {
        self.check_inside(path)?;
        std::fs::create_dir_all(path)
    }

    /// Moves or renames, never over an existing item.
    pub fn move_item(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.check_inside(from)?;
        self.check_inside(to)?;
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        fsx::rename_noreplace(from, to)
    }

    /// Renames this computer's copy in a conflict (to a free name chosen by
    /// the caller) and returns its new path.
    pub fn rename_aside(&self, path: &Path, new_name: &str) -> io::Result<PathBuf> {
        self.check_inside(path)?;
        let dir = path
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let to = fsx::child(dir, new_name)?;
        fsx::rename_noreplace(path, &to)?;
        Ok(to)
    }

    /// Something deleted in OneDrive: the local copy goes to the desktop
    /// Trash, never away for good.
    pub fn trash_item(&self, path: &Path) -> io::Result<PathBuf> {
        self.check_inside(path)?;
        self.trash.trash(path)
    }

    /// Folder backup: moves one of the user's usual folders (Desktop,
    /// Documents, Pictures) into the sync folder as `name`, and leaves a
    /// link at the old place so every app still finds it there. Refused if
    /// the folder is a link already, lies on another disk (a move would be
    /// a copy), or `name` is taken in the sync folder.
    pub fn back_up_folder(&self, folder: &Path, name: &str) -> io::Result<PathBuf> {
        let meta = folder.symlink_metadata()?;
        if !meta.is_dir() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a folder"));
        }
        if self.root.starts_with(folder) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the sync folder is inside it",
            ));
        }
        let into = fsx::child(&self.root, name)?;
        self.check_inside(&into)?;
        if fsx::exists(&into) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{name} already exists in the sync folder"),
            ));
        }
        if !fsx::same_device(folder, &self.root) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "it is on another disk than the sync folder",
            ));
        }
        fsx::rename_noreplace(folder, &into)?;
        if let Err(error) = std::os::unix::fs::symlink(&into, folder) {
            // Put it back: never leave the folder missing from its place.
            let _ = fsx::rename_noreplace(&into, folder);
            return Err(error);
        }
        Ok(into)
    }

    /// Undoes [`back_up_folder`](Self::back_up_folder): the link at
    /// `folder` is replaced by the folder itself, moved back out of the
    /// sync folder. Only a link that points at `name` in this sync folder
    /// is ever removed.
    pub fn stop_backing_up(&self, folder: &Path, name: &str) -> io::Result<()> {
        let inside = fsx::child(&self.root, name)?;
        self.check_inside(&inside)?;
        let target = std::fs::read_link(folder)?;
        if target != inside {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the link does not lead to this sync folder",
            ));
        }
        std::fs::remove_file(folder)?;
        if let Err(error) = fsx::rename_noreplace(&inside, folder) {
            let _ = std::os::unix::fs::symlink(&inside, folder);
            return Err(error);
        }
        Ok(())
    }

    /// Removes leftover temporary files (after a crash) under the root.
    pub fn clean_parts(&self) {
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                match entry.file_type() {
                    Ok(t) if t.is_dir() => stack.push(path),
                    Ok(_) if is_part(&name) => {
                        let _ = std::fs::remove_file(path);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Whether a file is a OneDrive file kept online only (on-demand mode):
/// reading it would download it, so thumbnails, Peek and search inside
/// files leave it alone. The OneDrive folder's FUSE view says so in the
/// `user.steward.cloud` attribute; anything else is a normal file.
pub fn online_only(path: &Path) -> bool {
    let mut value = [0u8; 16];
    matches!(
        rustix::fs::getxattr(path, "user.steward.cloud", &mut value[..]),
        Ok(n) if &value[..n] == b"online"
    )
}

/// A file's modification time in seconds.
pub fn mtime_of(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Now, in seconds since the epoch.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> (PathBuf, SyncRoot) {
        let base = std::env::temp_dir().join(format!("steward-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("OneDrive");
        std::fs::create_dir_all(&root).unwrap();
        let sync = SyncRoot::with_trash(root.clone(), Trash::new(base.join("Trash")));
        (base, sync)
    }

    #[test]
    fn paths_cannot_leave_the_root() {
        let (base, sync) = temp_root("paths");
        assert!(sync.resolve("Documents/a.txt").is_ok());
        assert!(sync.resolve("../escape").is_err());
        assert!(sync.resolve("a/../../b").is_err());
        assert!(sync.begin(&base.join("outside.txt")).is_err());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn downloads_land_whole_and_never_over_a_changed_file() {
        let (base, sync) = temp_root("download");
        let target = sync.resolve("Docs/report.txt").unwrap();
        let mut d = sync.begin(&target).unwrap();
        d.write_all(b"hello").unwrap();
        sync.finish(d, &target, Some(1_700_000_000), None).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"hello");
        let meta = target.metadata().unwrap();
        assert_eq!(mtime_of(&meta), 1_700_000_000);

        // A newer cloud version replaces it only if it is as last seen.
        let seen = (meta.len(), mtime_of(&meta));
        let mut d = sync.begin(&target).unwrap();
        d.write_all(b"cloud v2").unwrap();
        sync.finish(d, &target, Some(1_700_000_100), Some(seen))
            .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"cloud v2");

        // Edited here meanwhile: refused, and no temporary file left.
        std::fs::write(&target, b"local edit!").unwrap();
        let mut d = sync.begin(&target).unwrap();
        d.write_all(b"cloud v3").unwrap();
        let stale = (8, 1_700_000_100);
        assert!(sync.finish(d, &target, None, Some(stale)).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"local edit!");
        let leftovers: Vec<_> = std::fs::read_dir(target.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| is_part(&e.file_name().to_string_lossy()))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn backed_up_folders_move_in_and_come_back() {
        let (base, sync) = temp_root("backup");
        let docs = base.join("Documents");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("cv.txt"), b"me").unwrap();
        let moved = sync.back_up_folder(&docs, "Documents").unwrap();
        assert_eq!(std::fs::read(moved.join("cv.txt")).unwrap(), b"me");
        assert!(docs.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(
            std::fs::read(docs.join("cv.txt")).unwrap(),
            b"me",
            "still found at the old place"
        );
        assert!(
            sync.back_up_folder(&docs, "Documents").is_err(),
            "a link is not backed up again"
        );
        sync.stop_backing_up(&docs, "Documents").unwrap();
        assert!(docs.symlink_metadata().unwrap().is_dir());
        assert!(!moved.exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn deletions_go_to_the_trash_and_conflicts_step_aside() {
        let (base, sync) = temp_root("trash");
        let file = sync.resolve("a.txt").unwrap();
        std::fs::write(&file, b"x").unwrap();
        let aside = sync.rename_aside(&file, "a (laptop).txt").unwrap();
        assert!(aside.exists() && !file.exists());
        let trashed = sync.trash_item(&aside).unwrap();
        assert!(trashed.exists() && !aside.exists());
        let _ = std::fs::remove_dir_all(base);
    }
}
