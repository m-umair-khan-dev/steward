// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Putting a finished output in place. The host decides how: Pivot on its
//! own uses [`LocalPlacer`]; inside Steward this is Steward's journaled,
//! undoable `ops::Place` (architecture.md, "One implementation, two hosts").
//!
//! Whatever the host, nothing is ever overwritten.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rustix::fs::{CWD, RenameFlags};
use rustix::io::Errno;

pub trait Placer: Send + Sync {
    /// Moves `staged` (a complete file or folder) into `folder` under a
    /// free name based on `wanted`. Returns the final path.
    fn place(&self, staged: &Path, folder: &Path, wanted: &str) -> io::Result<PathBuf>;
    /// Sends an original to the Trash ("Replace original"). Never deletes.
    fn trash_original(&self, path: &Path) -> io::Result<()>;
}

/// Pivot's own placer for the standalone app and the CLI.
pub struct LocalPlacer;

impl Placer for LocalPlacer {
    fn place(&self, staged: &Path, folder: &Path, wanted: &str) -> io::Result<PathBuf> {
        // Another program may take the name between choosing it and the
        // rename; the kernel refuses then, and the next free name is tried.
        for _ in 0..100 {
            let target = folder.join(free_name(folder, wanted));
            match rename_noreplace(staged, &target) {
                Ok(()) => return Ok(target),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free name found",
        ))
    }

    fn trash_original(&self, path: &Path) -> io::Result<()> {
        // The desktop's own Trash, through `gio`, so it can be restored
        // from Files or Steward. No GIO linked into pivot-core.
        let gio = crate::engine::find_program("gio").ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                "the Trash is not available (no gio)",
            )
        })?;
        let status = Command::new(gio)
            .arg("trash")
            .arg("--")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("could not move the original to the Trash"))
        }
    }
}

/// Renames without ever replacing `to`.
pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    match rustix::fs::renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        // Filesystems without RENAME_NOREPLACE: check, then rename.
        Err(Errno::INVAL) | Err(Errno::NOSYS) => {
            if to.symlink_metadata().is_ok() {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            std::fs::rename(from, to)
        }
        Err(errno) => Err(io::Error::from(errno)),
    }
}

/// A free name in `dir` starting from `name`: "a.mp3", then "a (2).mp3",
/// "a (3).mp3"… the same pattern as Steward, so both look alike.
pub fn free_name(dir: &Path, name: &str) -> String {
    let taken = |n: &str| dir.join(n).symlink_metadata().is_ok();
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = split_name(name);
    (2..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|candidate| !taken(candidate))
        .expect("some name is free")
}

/// "photo.tar.gz" → ("photo", ".tar.gz"); ".hidden" → (".hidden", "").
pub fn split_name(name: &str) -> (&str, &str) {
    for double in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"] {
        if let Some(stem) = name.strip_suffix(double).filter(|s| !s.is_empty()) {
            return (stem, &name[stem.len()..]);
        }
    }
    match name.rfind('.') {
        Some(0) | None => (name, ""),
        Some(dot) => (&name[..dot], &name[dot..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pivot-place-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn free_names_follow_stewards_pattern() {
        let d = temp("free");
        assert_eq!(free_name(&d, "a.mp3"), "a.mp3");
        std::fs::write(d.join("a.mp3"), "").unwrap();
        assert_eq!(free_name(&d, "a.mp3"), "a (2).mp3");
        std::fs::write(d.join("a (2).mp3"), "").unwrap();
        assert_eq!(free_name(&d, "a.mp3"), "a (3).mp3");
        std::fs::write(d.join("b.tar.gz"), "").unwrap();
        assert_eq!(free_name(&d, "b.tar.gz"), "b (2).tar.gz");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn placing_never_overwrites() {
        let d = temp("place");
        std::fs::write(d.join("song.mp3"), "old").unwrap();
        let staged = d.join(".staged");
        std::fs::write(&staged, "new").unwrap();
        let placed = LocalPlacer.place(&staged, &d, "song.mp3").unwrap();
        assert_eq!(placed, d.join("song (2).mp3"));
        assert_eq!(std::fs::read_to_string(d.join("song.mp3")).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(placed).unwrap(), "new");
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
