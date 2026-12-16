// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! On-demand files (Phase 12.6): the OneDrive folder served through FUSE.
//!
//! The engine syncs a private folder in Steward's data (`config::local_dir`).
//! This view shows, at the user's OneDrive folder, everything in that
//! folder plus every item OneDrive has that is not downloaded ("online
//! only", from the state database). Opening an online-only file downloads
//! it first (checked against its hash), then serves it like any file.
//!
//! - Every change an app makes goes to the private folder through
//!   `ops::sync`, and wakes the engine.
//! - Deleting an online-only file marks it removed; the engine deletes it
//!   in OneDrive (its recycle bin keeps it).
//! - `user.steward.cloud` (extended attribute) tells any tool the state:
//!   online, local or pinned.
//! - Mounted without `allow_other`: only the user can enter it. No devices,
//!   no set-uid.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fuser::{
    FileAttr, FileType, Filesystem, MountOption, ReplyAttr, ReplyCreate, ReplyData, ReplyDirectory,
    ReplyEmpty, ReplyEntry, ReplyOpen, ReplyWrite, ReplyXattr, Request, TimeOrNow,
};
use steward_core::ops::sync::{self as ops_sync, SyncRoot};

use crate::client::Client;
use crate::engine;
use crate::quickxor::QuickXor;
use crate::store::{Record, Store};

const TTL: Duration = Duration::from_secs(1);
const ATTR: &[u8] = b"user.steward.cloud";

const ENOENT: i32 = 2;
const EIO: i32 = 5;
const EEXIST: i32 = 17;
const EINVAL: i32 = 22;
const ENOTEMPTY: i32 = 39;
const ENODATA: i32 = 61;
const ERANGE: i32 = 34;

fn errno(e: &std::io::Error) -> i32 {
    e.raw_os_error().unwrap_or(EIO)
}

fn time(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds.max(0) as u64)
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(p, _)| p).unwrap_or("")
}

/// The view of one account.
pub struct View {
    store: Store,
    client: Arc<Client>,
    drive: String,
    backing: SyncRoot,
    wake: Box<dyn Fn() + Send>,
    paths: HashMap<u64, String>,
    inodes: HashMap<String, u64>,
    next_inode: u64,
    handles: HashMap<u64, (File, bool)>,
    next_handle: u64,
    uid: u32,
    gid: u32,
}

impl View {
    pub fn new(
        store: Store,
        client: Arc<Client>,
        drive: String,
        backing: PathBuf,
        wake: Box<dyn Fn() + Send>,
    ) -> Self {
        let mut view = Self {
            store,
            client,
            drive,
            backing: SyncRoot::new(backing),
            wake,
            paths: HashMap::new(),
            inodes: HashMap::new(),
            next_inode: 2,
            handles: HashMap::new(),
            next_handle: 1,
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
        };
        view.paths.insert(1, String::new());
        view.inodes.insert(String::new(), 1);
        view
    }

    fn inode(&mut self, path: &str) -> u64 {
        if let Some(i) = self.inodes.get(path) {
            return *i;
        }
        let i = self.next_inode;
        self.next_inode += 1;
        self.inodes.insert(path.to_string(), i);
        self.paths.insert(i, path.to_string());
        i
    }

    fn path(&self, ino: u64) -> Option<String> {
        self.paths.get(&ino).cloned()
    }

    fn real(&self, path: &str) -> Option<PathBuf> {
        self.backing.resolve(path).ok()
    }

    fn record(&self, path: &str) -> Option<Record> {
        self.store.by_path(path).filter(|r| r.pin != "removed")
    }

    fn attr_of(&mut self, path: &str) -> Option<FileAttr> {
        let ino = self.inode(path);
        let (is_dir, size, mtime) = match self.real(path).and_then(|p| p.symlink_metadata().ok()) {
            Some(m) if m.is_dir() || m.is_file() => (m.is_dir(), m.len(), ops_sync::mtime_of(&m)),
            _ if path.is_empty() => (true, 0, 0),
            _ => {
                let r = self.record(path)?;
                (r.is_dir, r.size, r.cloud_mtime)
            }
        };
        let t = time(mtime);
        Some(FileAttr {
            ino,
            size,
            blocks: size.div_ceil(512),
            atime: t,
            mtime: t,
            ctime: t,
            crtime: t,
            kind: if is_dir {
                FileType::Directory
            } else {
                FileType::RegularFile
            },
            perm: if is_dir { 0o700 } else { 0o600 },
            nlink: if is_dir { 2 } else { 1 },
            uid: self.uid,
            gid: self.gid,
            rdev: 0,
            blksize: 4096,
            flags: 0,
        })
    }

    fn child(&self, parent: u64, name: &OsStr) -> Result<String, i32> {
        let parent = self.path(parent).ok_or(ENOENT)?;
        let name = name.to_str().ok_or(EINVAL)?;
        if !engine::safe_name(name) {
            return Err(EINVAL);
        }
        Ok(join(&parent, name))
    }

    /// Downloads an online-only file into the private folder.
    fn hydrate(&mut self, path: &str) -> Result<PathBuf, i32> {
        let real = self.real(path).ok_or(EINVAL)?;
        if real.symlink_metadata().is_ok() {
            return Ok(real);
        }
        let r = self.record(path).ok_or(ENOENT)?;
        if r.is_dir {
            self.backing.make_dir(&real).map_err(|e| errno(&e))?;
            return Ok(real);
        }
        let mut part = self.backing.begin(&real).map_err(|e| errno(&e))?;
        let mut hash = QuickXor::new();
        let result = {
            struct Tee<'a>(&'a mut ops_sync::Download, &'a mut QuickXor);
            impl std::io::Write for Tee<'_> {
                fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                    let n = self.0.write(b)?;
                    self.1.update(&b[..n]);
                    Ok(n)
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    self.0.flush()
                }
            }
            let mut tee = Tee(&mut part, &mut hash);
            self.client
                .download(&self.drive, &r.id, None, &mut tee, &|| false)
        };
        if result.is_err() {
            self.backing.discard(part);
            return Err(EIO);
        }
        let got = hash.finish();
        if r.hash.as_ref().is_some_and(|h| h != &got) {
            self.backing.discard(part);
            return Err(EIO);
        }
        self.backing
            .finish(part, &real, Some(r.cloud_mtime), None)
            .map_err(|e| errno(&e))?;
        let meta = real.symlink_metadata().map_err(|e| errno(&e))?;
        let pin = if r.pin == "pinned" {
            "pinned".to_string()
        } else {
            "local".to_string()
        };
        let updated = Record {
            local_size: Some(meta.len()),
            local_mtime: Some(ops_sync::mtime_of(&meta)),
            local_inode: Some(meta.ino()),
            hash: Some(got),
            pin,
            ..r
        };
        let _ = self.store.put(&updated);
        self.store
            .log(ops_sync::now(), "download", path, Some("opened"));
        Ok(real)
    }

    fn changed(&self) {
        (self.wake)();
    }
}

impl Filesystem for View {
    fn lookup(&mut self, _req: &Request<'_>, parent: u64, name: &OsStr, reply: ReplyEntry) {
        match self.child(parent, name) {
            Ok(path) => match self.attr_of(&path) {
                Some(attr) => reply.entry(&TTL, &attr, 0),
                None => reply.error(ENOENT),
            },
            Err(e) => reply.error(e),
        }
    }

    fn getattr(&mut self, _req: &Request<'_>, ino: u64, _fh: Option<u64>, reply: ReplyAttr) {
        match self.path(ino).and_then(|p| self.attr_of(&p)) {
            Some(attr) => reply.attr(&TTL, &attr),
            None => reply.error(ENOENT),
        }
    }

    fn readdir(
        &mut self,
        _req: &Request<'_>,
        ino: u64,
        _fh: u64,
        offset: i64,
        mut reply: ReplyDirectory,
    ) {
        let Some(dir) = self.path(ino) else {
            return reply.error(ENOENT);
        };
        let mut names: Vec<(String, bool)> = Vec::new();
        if let Some(real) = self.real(&dir)
            && let Ok(entries) = std::fs::read_dir(real)
        {
            for e in entries.flatten() {
                let Some(name) = e.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if ops_sync::is_part(&name) {
                    continue;
                }
                let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
                names.push((name, is_dir));
            }
        }
        let records = if dir.is_empty() {
            self.store.all()
        } else {
            self.store.under(&dir)
        };
        for r in records {
            if r.pin == "removed" || parent_of(&r.path) != dir {
                continue;
            }
            let name = r.path.rsplit('/').next().unwrap_or_default().to_string();
            if !names.iter().any(|(n, _)| n == &name) {
                names.push((name, r.is_dir));
            }
        }
        names.sort();
        let mut all = vec![
            (ino, FileType::Directory, ".".to_string()),
            (1, FileType::Directory, "..".to_string()),
        ];
        for (name, is_dir) in names {
            let i = self.inode(&join(&dir, &name));
            all.push((
                i,
                if is_dir {
                    FileType::Directory
                } else {
                    FileType::RegularFile
                },
                name,
            ));
        }
        for (n, (i, kind, name)) in all.into_iter().enumerate().skip(offset.max(0) as usize) {
            if reply.add(i, (n + 1) as i64, kind, name) {
                break;
            }
        }
        reply.ok();
    }

    fn open(&mut self, _req: &Request<'_>, ino: u64, flags: i32, reply: ReplyOpen) {
        let Some(path) = self.path(ino) else {
            return reply.error(ENOENT);
        };
        let real = match self.hydrate(&path) {
            Ok(r) => r,
            Err(e) => return reply.error(e),
        };
        let access = flags & libc_access_mask();
        let write = access != 0; // O_WRONLY or O_RDWR
        let truncate = flags & 0o1000 != 0; // O_TRUNC
        match self.backing.open(&real, write, truncate) {
            Ok(file) => {
                let _ = self.store.touch_opened(&path, ops_sync::now());
                let fh = self.next_handle;
                self.next_handle += 1;
                self.handles.insert(fh, (file, false));
                reply.opened(fh, 0);
            }
            Err(e) => reply.error(errno(&e)),
        }
    }

    fn read(
        &mut self,
        _req: &Request<'_>,
        _ino: u64,
        fh: u64,
        offset: i64,
        size: u32,
        _flags: i32,
        _lock: Option<u64>,
        reply: ReplyData,
    ) {
        let Some((file, _)) = self.handles.get(&fh) else {
            return reply.error(EINVAL);
        };
        let mut buf = vec![0u8; size as usize];
        match file.read_at(&mut buf, offset.max(0) as u64) {
            Ok(n) => reply.data(&buf[..n]),
            Err(e) => reply.error(errno(&e)),
        }
    }

    fn write(
        &mut self,
        _req: &Request<'_>,
        _ino: u64,
        fh: u64,
        offset: i64,
        data: &[u8],
        _write_flags: u32,
        _flags: i32,
        _lock: Option<u64>,
        reply: ReplyWrite,
    ) {
        let Some((file, dirty)) = self.handles.get_mut(&fh) else {
            return reply.error(EINVAL);
        };
        match file.write_all_at(data, offset.max(0) as u64) {
            Ok(()) => {
                *dirty = true;
                reply.written(data.len() as u32);
            }
            Err(e) => reply.error(errno(&e)),
        }
    }

    fn release(
        &mut self,
        _req: &Request<'_>,
        _ino: u64,
        fh: u64,
        _flags: i32,
        _lock: Option<u64>,
        _flush: bool,
        reply: ReplyEmpty,
    ) {
        if let Some((file, dirty)) = self.handles.remove(&fh) {
            drop(file);
            if dirty {
                self.changed();
            }
        }
        reply.ok();
    }

    fn create(
        &mut self,
        _req: &Request<'_>,
        parent: u64,
        name: &OsStr,
        _mode: u32,
        _umask: u32,
        _flags: i32,
        reply: ReplyCreate,
    ) {
        let path = match self.child(parent, name) {
            Ok(p) => p,
            Err(e) => return reply.error(e),
        };
        if self.record(&path).is_some() {
            return reply.error(EEXIST);
        }
        let Some(real) = self.real(&path) else {
            return reply.error(EINVAL);
        };
        match self.backing.create(&real) {
            Ok(file) => {
                let fh = self.next_handle;
                self.next_handle += 1;
                self.handles.insert(fh, (file, true));
                match self.attr_of(&path) {
                    Some(attr) => reply.created(&TTL, &attr, 0, fh, 0),
                    None => reply.error(EIO),
                }
            }
            Err(e) => reply.error(errno(&e)),
        }
    }

    fn mkdir(
        &mut self,
        _req: &Request<'_>,
        parent: u64,
        name: &OsStr,
        _mode: u32,
        _umask: u32,
        reply: ReplyEntry,
    ) {
        let path = match self.child(parent, name) {
            Ok(p) => p,
            Err(e) => return reply.error(e),
        };
        let Some(real) = self.real(&path) else {
            return reply.error(EINVAL);
        };
        if real.symlink_metadata().is_ok() || self.record(&path).is_some() {
            return reply.error(EEXIST);
        }
        match self.backing.make_dir(&real) {
            Ok(()) => {
                self.changed();
                match self.attr_of(&path) {
                    Some(attr) => reply.entry(&TTL, &attr, 0),
                    None => reply.error(EIO),
                }
            }
            Err(e) => reply.error(errno(&e)),
        }
    }

    fn unlink(&mut self, _req: &Request<'_>, parent: u64, name: &OsStr, reply: ReplyEmpty) {
        let path = match self.child(parent, name) {
            Ok(p) => p,
            Err(e) => return reply.error(e),
        };
        let real = self.real(&path);
        match real.as_ref().filter(|r| r.symlink_metadata().is_ok()) {
            Some(r) => {
                if let Err(e) = self.backing.remove(r) {
                    return reply.error(errno(&e));
                }
            }
            None => {
                if self.record(&path).is_none() {
                    return reply.error(ENOENT);
                }
                let _ = self.store.set_pin(&path, "removed");
            }
        }
        self.changed();
        reply.ok();
    }

    fn rmdir(&mut self, _req: &Request<'_>, parent: u64, name: &OsStr, reply: ReplyEmpty) {
        let path = match self.child(parent, name) {
            Ok(p) => p,
            Err(e) => return reply.error(e),
        };
        if self
            .store
            .under(&path)
            .iter()
            .any(|r| r.pin != "removed" && r.local_size.is_none() && !r.is_dir)
        {
            return reply.error(ENOTEMPTY);
        }
        match self.real(&path) {
            Some(r) if r.symlink_metadata().is_ok() => {
                if let Err(e) = self.backing.remove_dir(&r) {
                    return reply.error(errno(&e));
                }
            }
            _ => {
                if self.record(&path).is_none() {
                    return reply.error(ENOENT);
                }
                let _ = self.store.set_pin(&path, "removed");
            }
        }
        self.changed();
        reply.ok();
    }

    fn rename(
        &mut self,
        _req: &Request<'_>,
        parent: u64,
        name: &OsStr,
        newparent: u64,
        newname: &OsStr,
        _flags: u32,
        reply: ReplyEmpty,
    ) {
        let (from, to) = match (self.child(parent, name), self.child(newparent, newname)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => return reply.error(e),
        };
        // An online-only file is fetched first, then renamed.
        let real_from = match self.hydrate(&from) {
            Ok(r) => r,
            Err(e) => return reply.error(e),
        };
        let Some(real_to) = self.real(&to) else {
            return reply.error(EINVAL);
        };
        if let Err(e) = self.backing.replace(&real_from, &real_to) {
            return reply.error(errno(&e));
        }
        if let Some(i) = self.inodes.remove(&from) {
            self.inodes.insert(to.clone(), i);
            self.paths.insert(i, to);
        }
        self.changed();
        reply.ok();
    }

    #[allow(clippy::too_many_arguments)]
    fn setattr(
        &mut self,
        _req: &Request<'_>,
        ino: u64,
        _mode: Option<u32>,
        _uid: Option<u32>,
        _gid: Option<u32>,
        size: Option<u64>,
        _atime: Option<TimeOrNow>,
        mtime: Option<TimeOrNow>,
        _ctime: Option<SystemTime>,
        fh: Option<u64>,
        _crtime: Option<SystemTime>,
        _chgtime: Option<SystemTime>,
        _bkuptime: Option<SystemTime>,
        _flags: Option<u32>,
        reply: ReplyAttr,
    ) {
        let Some(path) = self.path(ino) else {
            return reply.error(ENOENT);
        };
        if size.is_some() || mtime.is_some() {
            let real = match self.hydrate(&path) {
                Ok(r) => r,
                Err(e) => return reply.error(e),
            };
            let opened;
            let file = match fh.and_then(|h| self.handles.get(&h)) {
                Some((f, _)) => f,
                None => match self.backing.open(&real, true, false) {
                    Ok(f) => {
                        opened = f;
                        &opened
                    }
                    Err(e) => return reply.error(errno(&e)),
                },
            };
            if let Some(len) = size
                && let Err(e) = file.set_len(len)
            {
                return reply.error(errno(&e));
            }
            if let Some(t) = mtime {
                let at = match t {
                    TimeOrNow::SpecificTime(t) => t,
                    TimeOrNow::Now => SystemTime::now(),
                };
                let _ = file.set_modified(at);
            }
            self.changed();
        }
        match self.attr_of(&path) {
            Some(attr) => reply.attr(&TTL, &attr),
            None => reply.error(ENOENT),
        }
    }

    fn getxattr(
        &mut self,
        _req: &Request<'_>,
        ino: u64,
        name: &OsStr,
        size: u32,
        reply: ReplyXattr,
    ) {
        if name.as_encoded_bytes() != ATTR {
            return reply.error(ENODATA);
        }
        let Some(path) = self.path(ino) else {
            return reply.error(ENOENT);
        };
        let value = match self.record(&path) {
            Some(r) if r.pin == "pinned" => "pinned",
            Some(r) if r.local_size.is_none() && !r.is_dir => "online",
            _ => "local",
        };
        if size == 0 {
            reply.size(value.len() as u32);
        } else if (size as usize) < value.len() {
            reply.error(ERANGE);
        } else {
            reply.data(value.as_bytes());
        }
    }

    fn listxattr(&mut self, _req: &Request<'_>, _ino: u64, size: u32, reply: ReplyXattr) {
        let mut list = ATTR.to_vec();
        list.push(0);
        if size == 0 {
            reply.size(list.len() as u32);
        } else if (size as usize) < list.len() {
            reply.error(ERANGE);
        } else {
            reply.data(&list);
        }
    }
}

/// O_ACCMODE.
const fn libc_access_mask() -> i32 {
    0o3
}

/// Mounts the view at the account's folder. The folder must be empty (or
/// a stale mount from a crash, which is cleared first). Dropping the
/// session unmounts it.
pub fn mount(view: View, at: &Path) -> std::io::Result<fuser::BackgroundSession> {
    // "Transport endpoint is not connected": left from a crash.
    if let Err(e) = at.symlink_metadata()
        && e.raw_os_error() == Some(107)
    {
        let _ = std::process::Command::new("fusermount3")
            .arg("-uz")
            .arg(at)
            .status();
    }
    SyncRoot::new(at.to_path_buf()).ensure_root()?;
    if std::fs::read_dir(at)?.next().is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::DirectoryNotEmpty,
            "the OneDrive folder must be empty for on-demand files",
        ));
    }
    let options = [
        MountOption::FSName("steward-onedrive".into()),
        MountOption::Subtype("steward".into()),
        MountOption::NoDev,
        MountOption::NoSuid,
        MountOption::DefaultPermissions,
    ];
    fuser::spawn_mount2(view, at, &options)
}

/// Whether FUSE can be used here (the .deb; not inside Flatpak).
pub fn available() -> bool {
    Path::new("/dev/fuse").exists()
        && std::env::var_os("FLATPAK_ID").is_none()
        && ["/usr/bin/fusermount3", "/bin/fusermount3"]
            .iter()
            .any(|p| Path::new(p).exists())
}

#[cfg(test)]
mod tests {
    #[test]
    fn hash_of_nothing_is_stable() {
        // The view relies on the engine's hash for hydration checks.
        let dir = std::env::temp_dir().join(format!("steward-od-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("empty");
        std::fs::write(&f, b"").unwrap();
        assert_eq!(
            crate::engine::hash_file(&f),
            Some(crate::quickxor::hash(b""))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
