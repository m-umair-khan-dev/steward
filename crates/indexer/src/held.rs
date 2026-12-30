// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vectors search by meaning compares a query with (P14-T93). The index
//! keeps every vector; search needs them all at hand, and copying them into
//! memory cost 117 MB at a third of the reading on the test laptop (352 MB
//! once done). Instead they are written to a file beside the index and
//! mapped: the kernel keeps the pages it needs, can drop them under memory
//! pressure, and reads them back for the next search. Vectors read since the
//! last snapshot wait in memory until the next one.

#![allow(unsafe_code)] // mapping a file is unsafe in Rust; see `Mapped::open`.

use std::io::Write;
use std::path::{Path, PathBuf};

/// "SVEC", the width (u32) and the count (u64); then the ids (i64), then
/// the vectors (i8), all little-endian.
const MAGIC: &[u8; 4] = b"SVEC";
const HEADER: usize = 16;
/// New vectors kept in memory before a snapshot is written: about 3 MB
/// with the widest model.
pub const SNAPSHOT_AFTER: usize = 4096;

#[derive(Default)]
pub struct Held {
    pub width: usize,
    /// Where the snapshot goes; `None` keeps everything in memory (tests).
    file: Option<PathBuf>,
    mapped: Option<Mapped>,
    ids: Vec<i64>,
    data: Vec<i8>,
}

impl Held {
    pub fn new(width: usize, file: Option<PathBuf>) -> Held {
        Held {
            width,
            file,
            ..Held::default()
        }
    }

    pub fn push(&mut self, id: i64, v: &[i8]) {
        if v.len() == self.width && self.width > 0 {
            self.ids.push(id);
            self.data.extend_from_slice(v);
        }
    }

    /// Vectors in memory, not yet in the snapshot.
    pub fn waiting(&self) -> usize {
        self.ids.len()
    }

    /// Every vector, mapped ones first.
    pub fn each(&self, mut f: impl FnMut(i64, &[i8])) {
        if let Some(mapped) = &self.mapped {
            mapped.each(&mut f);
        }
        if self.width > 0 {
            for (id, v) in self.ids.iter().zip(self.data.chunks_exact(self.width)) {
                f(*id, v);
            }
        }
    }

    /// Writes every vector to the file and maps it; the copies in memory
    /// go. On failure everything stays in memory.
    pub fn snapshot(&mut self) {
        let Some(file) = self.file.clone() else {
            return;
        };
        if self.ids.is_empty() && self.mapped.is_some() {
            return;
        }
        let started = std::time::Instant::now();
        let count = self.mapped.as_ref().map_or(0, |m| m.count) + self.ids.len();
        match self
            .write(&file, count)
            .and_then(|()| Mapped::open(&file, self.width))
        {
            Ok(mapped) => {
                self.mapped = Some(mapped);
                self.ids = Vec::new();
                self.data = Vec::new();
                steward_core::log_debug!(
                    "search vectors: {count} written and mapped in {:?}",
                    started.elapsed()
                );
            }
            Err(error) => {
                steward_core::log_warn!("search vectors stay in memory: {error}");
            }
        }
    }

    fn write(&self, file: &Path, count: usize) -> std::io::Result<()> {
        let part = file.with_extension("part");
        let mut out = std::io::BufWriter::new(std::fs::File::create(&part)?); // E2-13 allow: the index's own files
        out.write_all(MAGIC)?;
        out.write_all(&(self.width as u32).to_le_bytes())?;
        out.write_all(&(count as u64).to_le_bytes())?;
        let mut ids = Vec::with_capacity(count);
        let mut data = Vec::with_capacity(count * self.width);
        self.each(|id, v| {
            ids.push(id);
            data.extend(v.iter().map(|x| *x as u8));
        });
        for id in ids {
            out.write_all(&id.to_le_bytes())?;
        }
        out.write_all(&data)?;
        out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        // A rename replaces the file whole; a mapping of the old one stays
        // valid until it is dropped.
        std::fs::rename(&part, file) // E2-13 allow: the index's own files
    }

    /// The feature is off, or its download removed.
    pub fn remove_file(file: &Path) {
        let _ = std::fs::remove_file(file); // E2-13 allow: the index's own files
    }
}

/// A snapshot file mapped read-only.
struct Mapped {
    ptr: *mut std::ffi::c_void,
    len: usize,
    count: usize,
    width: usize,
}

// The mapping is read-only and owned by `Mapped`: it can move between the
// indexer's threads (the vectors sit behind a Mutex).
unsafe impl Send for Mapped {}

impl Mapped {
    fn open(file: &Path, width: usize) -> std::io::Result<Mapped> {
        let fd = std::fs::File::open(file)?;
        let len = fd.metadata()?.len() as usize;
        if len < HEADER {
            return Err(std::io::Error::other("the vector file is too short"));
        }
        // SAFETY: a read-only, private mapping of a file this process just
        // wrote and replaces only by rename (which leaves this mapping on
        // the old inode). It lives in Steward's own cache folder; were
        // another program to shorten it, reading would fault, as with any
        // mapped file.
        let ptr = unsafe {
            rustix::mm::mmap(
                std::ptr::null_mut(),
                len,
                rustix::mm::ProtFlags::READ,
                rustix::mm::MapFlags::PRIVATE,
                &fd,
                0,
            )
        }?;
        let mut mapped = Mapped {
            ptr,
            len,
            count: 0,
            width,
        };
        let bytes = mapped.bytes();
        let stored_width = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or_default()) as usize;
        let count = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or_default()) as usize;
        if &bytes[..4] != MAGIC
            || stored_width != width
            || len != HEADER + count * 8 + count * width
        {
            return Err(std::io::Error::other("the vector file does not match"));
        }
        // Set in place: a copy would leave this one to unmap on drop.
        mapped.count = count;
        Ok(mapped)
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: `ptr` maps `len` readable bytes for as long as `self`.
        unsafe { std::slice::from_raw_parts(self.ptr as *const u8, self.len) }
    }

    fn each(&self, f: &mut impl FnMut(i64, &[i8])) {
        let bytes = self.bytes();
        let ids = &bytes[HEADER..HEADER + self.count * 8];
        let data = &bytes[HEADER + self.count * 8..];
        let mut v = vec![0i8; self.width];
        for (id, row) in ids
            .as_chunks::<8>()
            .0
            .iter()
            .zip(data.chunks_exact(self.width.max(1)))
        {
            for (to, from) in v.iter_mut().zip(row) {
                *to = *from as i8;
            }
            f(i64::from_le_bytes(*id), &v);
        }
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `open`, unmapped once.
        let _ = unsafe { rustix::mm::munmap(self.ptr, self.len) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(held: &Held) -> Vec<(i64, Vec<i8>)> {
        let mut out = Vec::new();
        held.each(|id, v| out.push((id, v.to_vec())));
        out
    }

    #[test]
    fn vectors_survive_snapshots_and_new_ones_join_them() {
        let dir = std::env::temp_dir().join(format!("steward-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("meaning-vectors.bin");
        let mut held = Held::new(3, Some(file.clone()));
        held.push(1, &[1, -2, 3]);
        held.push(2, &[-127, 0, 127]);
        held.push(9, &[1, 2]); // the wrong width is ignored
        held.snapshot();
        assert_eq!(held.waiting(), 0, "written out");
        assert!(file.is_file());
        held.push(3, &[4, 5, -6]);
        assert_eq!(
            all(&held),
            vec![
                (1, vec![1, -2, 3]),
                (2, vec![-127, 0, 127]),
                (3, vec![4, 5, -6])
            ]
        );
        held.snapshot();
        assert_eq!(held.waiting(), 0);
        assert_eq!(all(&held).len(), 3, "the second snapshot holds all three");

        // A file from another model's width is not used.
        assert!(Mapped::open(&file, 4).is_err());
        Held::remove_file(&file);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
