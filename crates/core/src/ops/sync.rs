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
        if rel
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("not a path inside the sync folder: {relative}"),
            ));
        }
        Ok(self.root.join(rel))
    }

    fn check_inside(&self, path: &Path) -> io::Result<()> {
        let rel = path.strip_prefix(&self.root).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "outside the sync folder")
        })?;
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
            if walk.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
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

    /// Drops an unfinished download.
    pub fn discard(&self, download: Download) {
        let Download { temp, file } = download;
        drop(file);
        let _ = std::fs::remove_file(temp);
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
        sync.finish(d, &target, Some(1_700_000_100), Some(seen)).unwrap();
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
