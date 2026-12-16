// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Previous versions (P13-T02, ADR 0019): earlier copies of a file or
//! folder found in the snapshots the system already keeps.
//!
//! Steward only reads snapshots. It never makes, changes or deletes one;
//! bringing a copy back is `ops::Request::RestoreVersion`.
//!
//! Where snapshots are looked for:
//! - ZFS: `<mount>/.zfs/snapshot/<name>/<path inside the mount>`
//! - btrfs with Snapper: `<mount>/.snapshots/<n>/snapshot/<path>`, the time
//!   from `<mount>/.snapshots/<n>/info.xml`. Snapper's folder is readable
//!   by root only until the config allows the user (ADR 0021); then
//!   `Found::locked` holds the command that does it.
//! - Timeshift, rsync mode: `<root>/snapshots/<date>/localhost/<full path>`,
//!   where root is `timeshift/` on any mounted local disk: `/timeshift` when
//!   Timeshift saves to the system disk, `/run/timeshift/<pid>/backup/…`
//!   while Timeshift runs, or a backup disk the user has opened
//! - Timeshift, btrfs mode: `<root>/snapshots/<date>/@/<path>` and `@home`,
//!   where root is `timeshift-btrfs/` on a mounted disk (only while
//!   Timeshift has the top of the volume mounted)
//!
//! For tests, `STEWARD_SNAPSHOTS` replaces the system's list:
//! `zfs:<mount>;snapper:<mount>;timeshift:<root>`.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Where a copy came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Zfs,
    Snapper,
    Timeshift,
}

impl Source {
    pub fn id(self) -> &'static str {
        match self {
            Source::Zfs => "zfs",
            Source::Snapper => "snapper",
            Source::Timeshift => "timeshift",
        }
    }
}

/// One earlier copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The copy inside the snapshot (read-only).
    pub path: PathBuf,
    /// When the snapshot was taken (Unix seconds), if known.
    pub taken: Option<i64>,
    /// The copy's own modification time (Unix seconds).
    pub modified: i64,
    /// Bytes for a file; 0 for a folder.
    pub size: u64,
    pub is_dir: bool,
    pub source: Source,
    /// The snapshot's name, as the system calls it.
    pub snapshot: String,
}

/// What was found for one item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// Earlier copies that differ from the current item, newest first.
    pub versions: Vec<Version>,
    /// True if the item's disk keeps snapshots at all (even if none of them
    /// holds a different copy). False means: explain how to turn them on.
    pub kept: bool,
    /// The filesystem type the item is on ("ext4", "btrfs", "zfs"…).
    pub filesystem: String,
    /// Snapper keeps snapshots here but only root can read them: the
    /// command that lets this user read them (ADR 0021).
    pub locked: Option<String>,
}

/// A place that holds snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Store {
    source: Source,
    /// ZFS and Snapper: the mount point. Timeshift: the folder holding
    /// `snapshots/`.
    root: PathBuf,
}

/// Earlier copies of `path`. Reads only; never fails (an unreadable
/// snapshot is skipped).
pub fn find(path: &Path) -> Found {
    let mounts = mounts();
    let filesystem = mount_of(&mounts, path)
        .map(|m| m.fstype.clone())
        .unwrap_or_default();
    let stores = match std::env::var("STEWARD_SNAPSHOTS") {
        Ok(spec) if !spec.trim().is_empty() => parse_spec(&spec),
        _ => system_stores(&mounts, path),
    };
    find_in_stores(path, &stores, filesystem)
}

fn find_in_stores(path: &Path, stores: &[Store], filesystem: String) -> Found {
    if in_snapshot(path, stores) {
        return Found {
            filesystem,
            ..Found::default()
        };
    }
    let mut kept = false;
    let mut locked = None;
    let mut versions = Vec::new();
    for store in stores {
        if !path.starts_with(store_scope(store)) {
            continue;
        }
        let candidates = candidates(store, path);
        if candidates.is_some() {
            kept = true;
        } else if store.source == Source::Snapper && locked_out(&store.root.join(".snapshots")) {
            kept = true;
            locked = Some(snapper_grant(
                Path::new("/etc/snapper/configs"),
                &store.root,
            ));
        }
        versions.extend(candidates.unwrap_or_default());
    }
    Found {
        versions: tidy(path, versions),
        kept,
        filesystem,
        locked,
    }
}

/// True if `dir` exists but this user may not list it.
fn locked_out(dir: &Path) -> bool {
    matches!(std::fs::read_dir(dir), Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied)
}

/// The command that lets this user read Snapper's snapshots of `mount`:
/// Snapper's own ALLOW_USERS, with SYNC_ACL so the folder's ACL follows.
fn snapper_grant(configs: &Path, mount: &Path) -> String {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty() && u.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)))
        .unwrap_or_else(|| "$USER".to_string());
    format!(
        "sudo snapper -c {} set-config ALLOW_USERS={user} SYNC_ACL=yes",
        snapper_config(configs, mount)
    )
}

/// The name of the Snapper config whose SUBVOLUME is `mount` (the files in
/// /etc/snapper/configs); "root" for / and "home" for /home if unreadable.
fn snapper_config(configs: &Path, mount: &Path) -> String {
    if let Ok(entries) = std::fs::read_dir(configs) {
        for entry in entries.flatten() {
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let subvolume = text.lines().find_map(|line| {
                let value = line.trim().strip_prefix("SUBVOLUME=")?;
                Some(value.trim_matches(['"', '\'']).to_string())
            });
            if subvolume.is_some_and(|v| Path::new(&v) == mount) {
                return entry.file_name().to_string_lossy().into_owned();
            }
        }
    }
    if mount == Path::new("/") {
        "root".to_string()
    } else {
        mount
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "root".to_string())
    }
}

/// True if `path` is itself inside a snapshot (no versions of versions).
fn in_snapshot(path: &Path, stores: &[Store]) -> bool {
    stores.iter().any(|s| match s.source {
        Source::Zfs => path.starts_with(s.root.join(".zfs")),
        Source::Snapper => path.starts_with(s.root.join(".snapshots")),
        Source::Timeshift => path.starts_with(&s.root),
    })
}

/// The part of the tree a store covers: its own mount, or everything for
/// Timeshift (which copies whole systems).
fn store_scope(store: &Store) -> PathBuf {
    match store.source {
        Source::Timeshift => PathBuf::from("/"),
        _ => store.root.clone(),
    }
}

/// The copies of `path` in one store, or None if the store holds no
/// snapshots at all.
fn candidates(store: &Store, path: &Path) -> Option<Vec<Version>> {
    match store.source {
        Source::Zfs => {
            let rel = path.strip_prefix(&store.root).ok()?;
            let dir = store.root.join(".zfs/snapshot");
            let names = list_dir(&dir)?;
            Some(
                names
                    .into_iter()
                    .filter_map(|name| {
                        let snap = dir.join(&name);
                        let taken = date_in_name(&name).or_else(|| mtime(&snap));
                        version(&snap.join(rel), Source::Zfs, &name, taken)
                    })
                    .collect(),
            )
        }
        Source::Snapper => {
            let rel = path.strip_prefix(&store.root).ok()?;
            let dir = store.root.join(".snapshots");
            let names = list_dir(&dir)?;
            Some(
                names
                    .into_iter()
                    .filter(|n| n.chars().all(|c| c.is_ascii_digit()))
                    .filter_map(|name| {
                        let snap = dir.join(&name);
                        let taken = snapper_date(&snap.join("info.xml"))
                            .or_else(|| mtime(&snap.join("snapshot")));
                        version(
                            &snap.join("snapshot").join(rel),
                            Source::Snapper,
                            &name,
                            taken,
                        )
                    })
                    .collect(),
            )
        }
        Source::Timeshift => {
            let dir = store.root.join("snapshots");
            let names = list_dir(&dir)?;
            let full = path.strip_prefix("/").ok()?;
            let home = path.strip_prefix("/home").ok();
            Some(
                names
                    .into_iter()
                    .filter_map(|name| {
                        let snap = dir.join(&name);
                        let taken = date_in_name(&name);
                        let places = [
                            Some(snap.join("localhost").join(full)),
                            Some(snap.join("@").join(full)),
                            home.map(|h| snap.join("@home").join(h)),
                        ];
                        places
                            .into_iter()
                            .flatten()
                            .find_map(|p| version(&p, Source::Timeshift, &name, taken))
                    })
                    .collect(),
            )
        }
    }
}

fn version(path: &Path, source: Source, snapshot: &str, taken: Option<i64>) -> Option<Version> {
    let meta = path.symlink_metadata().ok()?;
    Some(Version {
        path: path.to_path_buf(),
        taken,
        modified: meta.mtime(),
        size: if meta.is_dir() { 0 } else { meta.len() },
        is_dir: meta.is_dir(),
        source,
        snapshot: snapshot.to_string(),
    })
}

/// Newest first; one entry per distinct copy (many snapshots hold the same
/// unchanged file); copies identical to the current item left out.
fn tidy(path: &Path, mut versions: Vec<Version>) -> Vec<Version> {
    let current = path
        .symlink_metadata()
        .ok()
        .map(|m| (m.mtime(), if m.is_dir() { 0 } else { m.len() }));
    // Keep the earliest snapshot that holds each copy.
    versions.sort_by(|a, b| {
        b.modified.cmp(&a.modified).then(
            a.taken
                .unwrap_or(i64::MAX)
                .cmp(&b.taken.unwrap_or(i64::MAX)),
        )
    });
    versions.dedup_by(|b, a| a.modified == b.modified && a.size == b.size);
    versions.retain(|v| Some((v.modified, v.size)) != current);
    versions
}

fn list_dir(dir: &Path) -> Option<Vec<String>> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort();
    Some(names)
}

fn mtime(path: &Path) -> Option<i64> {
    path.metadata().ok().map(|m| m.mtime())
}

/// Parses `zfs:/a;snapper:/b;timeshift:/c`.
fn parse_spec(spec: &str) -> Vec<Store> {
    spec.split(';')
        .filter_map(|part| {
            let (kind, root) = part.trim().split_once(':')?;
            let source = match kind {
                "zfs" => Source::Zfs,
                "snapper" => Source::Snapper,
                "timeshift" => Source::Timeshift,
                _ => return None,
            };
            Some(Store {
                source,
                root: PathBuf::from(root),
            })
        })
        .collect()
}

/// The stores the system has for `path`.
fn system_stores(mounts: &[Mount], path: &Path) -> Vec<Store> {
    let mut stores = Vec::new();
    if let Some(m) = mount_of(mounts, path) {
        if m.fstype == "zfs" && m.point.join(".zfs/snapshot").is_dir() {
            stores.push(Store {
                source: Source::Zfs,
                root: m.point.clone(),
            });
        }
        if m.fstype == "btrfs" && m.point.join(".snapshots").is_dir() {
            stores.push(Store {
                source: Source::Snapper,
                root: m.point.clone(),
            });
        }
    }
    stores.extend(timeshift_stores(mounts));
    stores
}

/// Local filesystems Timeshift can save to. Network and automounted ones
/// are never looked into: looking would wake them.
const LOCAL_FILESYSTEMS: &[&str] = &["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "jfs"];

/// Timeshift's folders on every mounted local disk (ADR 0021): the system
/// disk, Timeshift's own mount while it runs, or a backup disk the user has
/// opened.
fn timeshift_stores(mounts: &[Mount]) -> Vec<Store> {
    let mut stores: Vec<Store> = Vec::new();
    for m in mounts
        .iter()
        .filter(|m| LOCAL_FILESYSTEMS.contains(&m.fstype.as_str()))
    {
        for name in ["timeshift", "timeshift-btrfs"] {
            let root = m.point.join(name);
            if !stores.iter().any(|s| s.root == root) && root.join("snapshots").is_dir() {
                stores.push(Store {
                    source: Source::Timeshift,
                    root,
                });
            }
        }
    }
    stores
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Mount {
    point: PathBuf,
    fstype: String,
}

fn mounts() -> Vec<Mount> {
    std::fs::read_to_string("/proc/self/mountinfo")
        .map(|text| parse_mountinfo(&text))
        .unwrap_or_default()
}

fn parse_mountinfo(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(' ').collect();
            let point = fields.get(4)?;
            let dash = fields.iter().position(|f| *f == "-")?;
            Some(Mount {
                point: PathBuf::from(unescape(point)),
                fstype: fields.get(dash + 1)?.to_string(),
            })
        })
        .collect()
}

/// mountinfo writes space, tab, newline and backslash as octal escapes.
fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && bytes[i + 1..i + 4]
                .iter()
                .all(|b| (b'0'..=b'7').contains(b))
        {
            let digit = |k: usize| u32::from(bytes[i + k] - b'0');
            out.push((digit(1) * 64 + digit(2) * 8 + digit(3)) as u8);
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mount_of<'a>(mounts: &'a [Mount], path: &Path) -> Option<&'a Mount> {
    mounts
        .iter()
        .filter(|m| path.starts_with(&m.point))
        .max_by_key(|m| m.point.as_os_str().len())
}

/// Snapper's `<date>2026-12-01 10:00:00</date>`, in UTC.
fn snapper_date(info: &Path) -> Option<i64> {
    let text = std::fs::read_to_string(info).ok()?;
    let start = text.find("<date>")? + "<date>".len();
    let end = start + text[start..].find("</date>")?;
    let n = numbers(&text[start..end]);
    if n.len() < 6 {
        return None;
    }
    utc(n[0], n[1], n[2], n[3], n[4], n[5])
}

/// A date and time in a snapshot's name, read as local time:
/// `2026-12-01_10-00-01` (Timeshift), `zfs-auto-snap_daily-2026-12-01-1017`,
/// `autosnap_2026-12-01_10:17:00_daily` (sanoid).
fn date_in_name(name: &str) -> Option<i64> {
    let groups = digit_groups(name);
    let i = groups
        .iter()
        .position(|g| g.len() == 4 && (1970..2200).contains(&g.parse::<i64>().unwrap_or(0)))?;
    let num = |k: usize| groups.get(i + k).and_then(|g| g.parse::<i64>().ok());
    let two = |k: usize| groups.get(i + k).is_some_and(|g| g.len() == 2);
    if !(two(1) && two(2)) {
        return None;
    }
    let (year, month, day) = (num(0)?, num(1)?, num(2)?);
    let (hour, minute, second) = match groups.get(i + 3) {
        Some(g) if g.len() == 4 => (num(3)? / 100, num(3)? % 100, 0),
        Some(g) if g.len() == 2 => (num(3)?, num(4).unwrap_or(0), num(5).unwrap_or(0)),
        _ => (0, 0, 0),
    };
    local(year, month, day, hour, minute, second)
}

fn digit_groups(text: &str) -> Vec<String> {
    let mut groups = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            current.push(c);
        } else if !current.is_empty() {
            groups.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }
    groups
}

fn numbers(text: &str) -> Vec<i64> {
    digit_groups(text)
        .iter()
        .filter_map(|g| g.parse().ok())
        .collect()
}

fn utc(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> Option<i64> {
    glib::DateTime::from_utc(y as i32, mo as i32, d as i32, h as i32, mi as i32, s as f64)
        .ok()
        .map(|t| t.to_unix())
}

fn local(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> Option<i64> {
    glib::DateTime::from_local(y as i32, mo as i32, d as i32, h as i32, mi as i32, s as f64)
        .ok()
        .map(|t| t.to_unix())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, SystemTime};

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("steward-versions-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_at(path: &Path, text: &str, secs: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

    fn zfs(mount: &Path) -> Vec<Store> {
        vec![Store {
            source: Source::Zfs,
            root: mount.to_path_buf(),
        }]
    }

    fn find_in(stores: &[Store], path: &Path) -> Vec<Version> {
        let mut all = Vec::new();
        for s in stores {
            all.extend(candidates(s, path).unwrap_or_default());
        }
        tidy(path, all)
    }

    #[test]
    fn zfs_copies_newest_first_without_repeats_or_the_current_one() {
        let m = temp_dir("zfs");
        let file = m.join("Documents/report.txt");
        write_at(&file, "now", 4_000);
        let snap = m.join(".zfs/snapshot");
        write_at(&snap.join("a/Documents/report.txt"), "one", 1_000);
        write_at(&snap.join("b/Documents/report.txt"), "one", 1_000);
        write_at(&snap.join("c/Documents/report.txt"), "two!", 2_000);
        write_at(&snap.join("d/Documents/report.txt"), "now", 4_000);
        fs::create_dir_all(snap.join("e/Documents")).unwrap();
        let v = find_in(&zfs(&m), &file);
        let names: Vec<&str> = v.iter().map(|v| v.snapshot.as_str()).collect();
        assert_eq!(names, ["c", "a"]);
        assert_eq!(v[0].path, snap.join("c/Documents/report.txt"));
        assert_eq!(v[0].size, 4);
        assert!(!v[0].is_dir);
    }

    #[test]
    fn a_disk_without_snapshots_says_so() {
        let m = temp_dir("none");
        let file = m.join("x.txt");
        write_at(&file, "x", 10);
        assert_eq!(candidates(&zfs(&m)[0], &file), None);
        fs::create_dir_all(m.join(".zfs/snapshot")).unwrap();
        assert_eq!(candidates(&zfs(&m)[0], &file), Some(Vec::new()));
    }

    #[test]
    fn snapper_reads_the_time_from_info_xml() {
        let m = temp_dir("snapper");
        let file = m.join("notes.md");
        write_at(&file, "new", 9_000);
        write_at(&m.join(".snapshots/12/snapshot/notes.md"), "old", 5_000);
        fs::write(
            m.join(".snapshots/12/info.xml"),
            "<snapshot><num>12</num><date>2026-12-01 10:00:00</date></snapshot>",
        )
        .unwrap();
        let store = Store {
            source: Source::Snapper,
            root: m.clone(),
        };
        let v = find_in(&[store], &file);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].taken, utc(2026, 12, 1, 10, 0, 0));
        assert_eq!(v[0].source, Source::Snapper);
    }

    #[test]
    fn timeshift_maps_the_full_path() {
        let root = temp_dir("timeshift");
        let file = root.join("live/a.txt");
        write_at(&file, "new", 9_000);
        let inside = file.strip_prefix("/").unwrap();
        let snap = root.join("snapshots/2026-11-30_08-00-01/localhost");
        write_at(&snap.join(inside), "old", 3_000);
        let store = Store {
            source: Source::Timeshift,
            root: root.clone(),
        };
        let v = find_in(&[store], &file);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].taken, local(2026, 11, 30, 8, 0, 1));
    }

    #[test]
    fn a_deleted_item_still_has_versions() {
        let m = temp_dir("gone");
        let file = m.join("lost.txt");
        write_at(&m.join(".zfs/snapshot/s1/lost.txt"), "kept", 100);
        assert_eq!(find_in(&zfs(&m), &file).len(), 1);
    }

    #[test]
    fn items_inside_a_snapshot_have_no_versions() {
        let m = temp_dir("inside");
        let stores = zfs(&m);
        assert!(in_snapshot(&m.join(".zfs/snapshot/a/x"), &stores));
        assert!(!in_snapshot(&m.join("x"), &stores));
    }

    #[test]
    fn dates_in_snapshot_names() {
        assert_eq!(
            date_in_name("zfs-auto-snap_daily-2026-12-01-1017"),
            local(2026, 12, 1, 10, 17, 0)
        );
        assert_eq!(
            date_in_name("autosnap_2026-12-01_10:17:05_daily"),
            local(2026, 12, 1, 10, 17, 5)
        );
        assert_eq!(date_in_name("autozsys_abc123"), None);
    }

    #[test]
    fn mountinfo_escapes_and_longest_mount() {
        let text = "22 1 0:21 / / rw - ext4 /dev/sda2 rw\n\
                    40 22 0:40 / /home/me/My\\040Disk rw - zfs pool/disk rw\n";
        let mounts = parse_mountinfo(text);
        assert_eq!(mounts[1].point, PathBuf::from("/home/me/My Disk"));
        let m = mount_of(&mounts, Path::new("/home/me/My Disk/a")).unwrap();
        assert_eq!(m.fstype, "zfs");
        let m = mount_of(&mounts, Path::new("/home/me/b")).unwrap();
        assert_eq!(m.fstype, "ext4");
    }

    #[test]
    fn timeshift_on_any_mounted_local_disk() {
        let disk = temp_dir("ts-disk");
        let home = temp_dir("ts-home");
        let file = home.join("notes.md");
        write_at(&file, "now", 9_000);
        let full = file.strip_prefix("/").unwrap();
        write_at(
            &disk
                .join("timeshift/snapshots/2026-12-01_10-00-01/localhost")
                .join(full),
            "old",
            1_000,
        );
        let mounts = vec![
            Mount {
                point: disk.clone(),
                fstype: "ext4".into(),
            },
            // The same folder seen again through a network mount: ignored.
            Mount {
                point: disk.clone(),
                fstype: "nfs4".into(),
            },
        ];
        let stores = timeshift_stores(&mounts);
        assert_eq!(stores.len(), 1);
        assert_eq!(stores[0].root, disk.join("timeshift"));
        let found = find_in_stores(&file, &stores, "ext4".into());
        assert!(found.kept);
        assert_eq!(found.versions.len(), 1);
        assert_eq!(found.versions[0].snapshot, "2026-12-01_10-00-01");
        let nfs = vec![Mount {
            point: disk,
            fstype: "nfs4".into(),
        }];
        assert!(timeshift_stores(&nfs).is_empty());
    }

    #[test]
    fn snapper_config_by_subvolume() {
        let configs = temp_dir("snapper-configs");
        fs::write(configs.join("root"), "SUBVOLUME=\"/\"\nFSTYPE=\"btrfs\"\n").unwrap();
        fs::write(configs.join("data"), "# x\nSUBVOLUME=\"/srv/data\"\n").unwrap();
        assert_eq!(snapper_config(&configs, Path::new("/")), "root");
        assert_eq!(snapper_config(&configs, Path::new("/srv/data")), "data");
        // No config says so (or none can be read): the usual names.
        assert_eq!(snapper_config(&configs, Path::new("/home")), "home");
        assert_eq!(
            snapper_config(Path::new("/no/such/dir"), Path::new("/")),
            "root"
        );
        assert!(
            snapper_grant(&configs, Path::new("/srv/data"))
                .starts_with("sudo snapper -c data set-config ALLOW_USERS=")
        );
    }

    #[test]
    fn snapper_readable_by_root_only_says_how_to_allow() {
        use std::os::unix::fs::PermissionsExt;
        let m = temp_dir("snapper-locked");
        let file = m.join("notes.md");
        write_at(&file, "now", 9_000);
        write_at(&m.join(".snapshots/1/snapshot/notes.md"), "old", 1_000);
        let snaps = m.join(".snapshots");
        fs::set_permissions(&snaps, fs::Permissions::from_mode(0o000)).unwrap();
        let stores = vec![Store {
            source: Source::Snapper,
            root: m.clone(),
        }];
        let readable = fs::read_dir(&snaps).is_ok(); // true when the tests run as root
        let found = find_in_stores(&file, &stores, "btrfs".into());
        fs::set_permissions(&snaps, fs::Permissions::from_mode(0o755)).unwrap();
        if readable {
            return;
        }
        assert!(found.kept, "snapshots are there, just not readable");
        assert!(found.versions.is_empty());
        let command = found.locked.expect("the command that allows this user");
        assert!(command.contains("set-config ALLOW_USERS="), "{command}");
        assert!(command.contains("SYNC_ACL=yes"), "{command}");
    }

    #[test]
    fn spec_for_tests() {
        let s = parse_spec("zfs:/a; snapper:/b;bogus:/c;timeshift:/d");
        assert_eq!(s.len(), 3);
        assert_eq!(s[1].source, Source::Snapper);
        assert_eq!(s[2].root, PathBuf::from("/d"));
    }
}
