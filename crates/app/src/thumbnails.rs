// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Thumbnails (DESIGN.md P1-T08, §8.5).
//!
//! Existing thumbnails come from the shared FreeDesktop cache (GIO reports them
//! as `thumbnail::path` while listing). Missing ones are made by the system's
//! thumbnailers (`/usr/share/thumbnailers/*.thumbnailer`), run inside a
//! bubblewrap sandbox with no network and a read-only view of the one input
//! file (ADR 0005). Only items that are on screen are queued.

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gio::prelude::*;

use steward_core::FileEntry;

const MAX_RUNNING: usize = 2;

/// The FreeDesktop thumbnail sizes Steward makes, as (cache folder,
/// pixels). Large is the size on ordinary screens; the bigger ones are for
/// high-DPI screens, where a card needs more pixels than 256 (P11-T22).
pub const SIZES: [(&str, u32); 3] = [("large", 256), ("x-large", 512), ("xx-large", 1024)];

/// The smallest size that covers `needed` device pixels; never smaller
/// than large.
pub fn size_for(needed: f64) -> (&'static str, u32) {
    SIZES
        .iter()
        .copied()
        .find(|&(_, px)| f64::from(px) >= needed)
        .unwrap_or(SIZES[SIZES.len() - 1])
}

/// The size of an existing thumbnail, read from its cache folder (one we
/// do not know counts as large).
pub fn size_of_path(path: &str) -> u32 {
    let folder = Path::new(path)
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str());
    match folder {
        Some("normal") => 128,
        Some("x-large") => 512,
        Some("xx-large") => 1024,
        _ => 256,
    }
}
const TIMEOUT: Duration = Duration::from_secs(15);

struct Spec {
    mime_types: Vec<String>,
    exec: Vec<OsString>,
}

pub struct Thumbnailer {
    specs: Vec<Spec>,
    sandbox: Option<PathBuf>,
    queue: RefCell<VecDeque<FileEntry>>,
    queued: RefCell<HashSet<String>>,
    /// Files that gave no thumbnail, by [`version`]: a file that changes
    /// afterwards (a recording that finished) is tried again.
    failed: RefCell<HashSet<String>>,
    attempts: RefCell<std::collections::HashMap<String, u32>>,
    running: Cell<usize>,
    serial: Cell<u64>,
    /// The size made now: large, or bigger on a high-DPI screen.
    size: Cell<(&'static str, u32)>,
    /// Whether the sandbox can have a /proc of its own, found out by trying
    /// once (a desktop can; a container usually can't).
    own_proc: Cell<Option<bool>>,
}

impl Thumbnailer {
    pub fn new() -> Rc<Self> {
        let sandbox = glib::find_program_in_path("bwrap");
        if sandbox.is_none() {
            glib::g_warning!(
                "steward",
                "bwrap not found; thumbnails will not be generated"
            );
        }
        Rc::new(Self {
            specs: load_specs(),
            sandbox,
            queue: RefCell::default(),
            queued: RefCell::default(),
            failed: RefCell::default(),
            attempts: RefCell::default(),
            running: Cell::new(0),
            serial: Cell::new(0),
            size: Cell::new(SIZES[0]),
            own_proc: Cell::new(None),
        })
    }

    fn spec_for(&self, content_type: &str) -> Option<&Spec> {
        self.specs
            .iter()
            .find(|spec| spec.mime_types.iter().any(|m| m == content_type))
    }

    /// The thumbnail size wanted for the screen (see [`size_for`]).
    pub fn set_size(&self, size: (&'static str, u32)) {
        self.size.set(size);
    }

    /// How many file versions gave no thumbnail (test state).
    #[cfg(feature = "e2e")]
    pub fn failed_count(&self) -> usize {
        self.failed.borrow().len()
    }

    /// The thumbnail size made now, in pixels.
    pub fn size(&self) -> u32 {
        self.size.get().1
    }

    fn wants(&self, entry: &FileEntry) -> bool {
        let data = entry.data();
        // None yet, or one smaller than the screen needs (that one stays on
        // screen until the bigger one is ready).
        let too_small = entry
            .thumbnail_path()
            .is_none_or(|path| size_of_path(&path) < self.size());
        !data.is_dir
            && too_small
            && data
                .file
                .path()
                .is_some_and(|p| !steward_core::ops::sync::online_only(&p))
            && self.spec_for(&data.content_type).is_some()
            && !self.failed.borrow().contains(&version(entry))
    }

    /// Queues a thumbnail for `entry` if it needs one.
    pub fn request(self: &Rc<Self>, entry: &FileEntry) {
        if !self.wants(entry) || !self.queued.borrow_mut().insert(entry.data().uri()) {
            return;
        }
        self.queue.borrow_mut().push_back(entry.clone());
        self.pump();
    }

    /// Drops `entry` from the queue if it has not started (it scrolled away).
    pub fn cancel(&self, entry: &FileEntry) {
        let mut queue = self.queue.borrow_mut();
        let before = queue.len();
        queue.retain(|queued| queued != entry);
        if queue.len() != before {
            self.queued.borrow_mut().remove(&entry.data().uri());
        }
    }

    fn pump(self: &Rc<Self>) {
        while self.running.get() < MAX_RUNNING {
            let Some(entry) = self.queue.borrow_mut().pop_front() else {
                return;
            };
            self.running.set(self.running.get() + 1);
            let this = self.clone();
            glib::spawn_future_local(async move {
                let uri = entry.data().uri();
                let tried = version(&entry);
                match this.generate(&entry).await {
                    Ok(path) => entry.set_thumbnail_path(Some(&path.to_string_lossy())),
                    Err(reason) => {
                        let attempts = {
                            let mut map = this.attempts.borrow_mut();
                            let n = map.entry(tried.clone()).or_insert(0);
                            *n += 1;
                            *n
                        };
                        glib::g_debug!(
                            "steward",
                            "no thumbnail for {uri} (attempt {attempts}): {reason}"
                        );
                        if attempts >= 2 {
                            this.failed.borrow_mut().insert(tried);
                        } else {
                            // Try once more at the back of the queue.
                            this.queue.borrow_mut().push_back(entry.clone());
                            this.running.set(this.running.get() - 1);
                            this.pump();
                            return;
                        }
                    }
                }
                this.queued.borrow_mut().remove(&uri);
                this.running.set(this.running.get() - 1);
                // The screen may have asked for a bigger size meanwhile.
                this.request(&entry);
                this.pump();
            });
        }
    }

    /// Tries once whether bwrap can give the sandbox a /proc of its own.
    async fn own_proc(&self, bwrap: &Path) -> bool {
        if let Some(known) = self.own_proc.get() {
            return known;
        }
        let mut argv: Vec<OsString> = vec![bwrap.into()];
        argv.extend(
            [
                "--ro-bind",
                "/usr",
                "/usr",
                "--symlink",
                "usr/lib",
                "/lib",
                "--symlink",
                "usr/lib64",
                "/lib64",
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "--unshare-all",
                "--die-with-parent",
                "--",
                "/usr/bin/true",
            ]
            .map(OsString::from),
        );
        let refs: Vec<&std::ffi::OsStr> = argv.iter().map(OsString::as_os_str).collect();
        let works = match gio::Subprocess::newv(
            &refs,
            gio::SubprocessFlags::STDOUT_SILENCE | gio::SubprocessFlags::STDERR_SILENCE,
        ) {
            Ok(process) => {
                matches!(
                    glib::future_with_timeout(TIMEOUT, process.wait_future()).await,
                    Ok(Ok(()))
                ) && process.is_successful()
            }
            Err(_) => false,
        };
        if !works {
            glib::g_debug!("steward", "thumbnail sandbox: no /proc of its own here");
        }
        self.own_proc.set(Some(works));
        works
    }

    async fn generate(&self, entry: &FileEntry) -> Result<PathBuf, String> {
        let data = entry.data();
        let input = data.file.path().ok_or("not a local file")?;
        let spec = self.spec_for(&data.content_type).ok_or("no thumbnailer")?;
        let bwrap = self.sandbox.as_ref().ok_or("no sandbox")?;
        let uri = data.uri();
        let md5 =
            glib::compute_checksum_for_string(glib::ChecksumType::Md5, &uri).ok_or("checksum")?;

        let (folder, pixels) = self.size.get();
        let cache = glib::user_cache_dir().join("thumbnails").join(folder);
        create_private_dir(&cache)?;
        self.serial.set(self.serial.get() + 1);
        let work = glib::user_cache_dir()
            .join("steward")
            .join("thumbnail-work")
            .join(format!("{md5}-{}", self.serial.get()));
        let _ = std::fs::remove_dir_all(&work); // E2-13 allow: thumbnail work folder, not user files
        create_private_dir(&work)?;

        let ext = input
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let inner_input = format!("{INNER_INPUT}{ext}");
        let own_proc = self.own_proc(bwrap).await;
        let argv = sandbox_argv(
            bwrap,
            &input,
            &inner_input,
            &work,
            &spec.exec,
            pixels,
            own_proc,
        );
        let argv_refs: Vec<&std::ffi::OsStr> = argv.iter().map(OsString::as_os_str).collect();
        let process = gio::Subprocess::newv(
            &argv_refs,
            gio::SubprocessFlags::STDOUT_SILENCE | gio::SubprocessFlags::STDERR_SILENCE,
        )
        .map_err(|e| e.to_string())?;
        match glib::future_with_timeout(TIMEOUT, process.wait_future()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(error.to_string()),
            Err(_) => {
                process.force_exit();
                return Err("thumbnailer timed out".into());
            }
        }
        if !process.is_successful() {
            let _ = std::fs::remove_dir_all(&work); // E2-13 allow: thumbnail work folder, not user files
            return Err(format!("thumbnailer exited with {}", process.exit_status()));
        }

        let produced = work.join(INNER_OUTPUT.trim_start_matches("/tmp/"));
        let png = std::fs::read(&produced).map_err(|e| e.to_string())?;
        let mtime = data.modified.to_string();
        let tagged = add_png_text(
            &png,
            &[
                ("Thumb::URI", uri.as_str()),
                ("Thumb::MTime", mtime.as_str()),
                ("Software", "Steward"),
            ],
        )
        .ok_or("thumbnailer did not write a PNG")?;
        let final_path = cache.join(format!("{md5}.png"));
        let temp_path = cache.join(format!("{md5}.png.steward-part-{}", self.serial.get()));
        std::fs::write(&temp_path, tagged).map_err(|e| e.to_string())?; // E2-13 allow: thumbnail cache, not user files
        std::fs::rename(&temp_path, &final_path).map_err(|e| e.to_string())?; // E2-13 allow: thumbnail cache, not user files
        let _ = std::fs::remove_dir_all(&work); // E2-13 allow: thumbnail work folder, not user files
        Ok(final_path)
    }
}

/// A file as it is now: its address, size and time of change. A video that
/// is still being recorded (an MP4 can't be read until it ends) has another
/// version once it is finished.
fn version(entry: &FileEntry) -> String {
    let data = entry.data();
    format!("{}\n{}:{}", data.uri(), data.size, data.modified)
}

/// Where the sandbox shows the input and where the thumbnailer writes, both
/// in its /tmp: the names GNOME's own thumbnail sandbox uses. Ubuntu's
/// AppArmor profiles for the Papers and Evince thumbnailers let them read and
/// write only `/tmp/gnome-desktop-*` there, so with any other name every PDF
/// thumbnail was refused.
const INNER_INPUT: &str = "/tmp/gnome-desktop-file-to-thumbnail";
const INNER_OUTPUT: &str = "/tmp/gnome-desktop-thumbnailer.png";

/// The sandbox: read-only /usr, a private writable /tmp (the work folder),
/// the input bound read-only inside it, every namespace unshared (so no
/// network), and,
/// where bwrap can make one (`own_proc`), a /proc of its own that shows only
/// the sandbox's processes.
///
/// The /proc is for thumbnailers that sandbox themselves. On Ubuntu 26.10 the
/// video thumbnailer hands the frame to glycin, which starts bwrap again; a
/// sandbox can't be made inside ours on a desktop, and glycin falls back to
/// running in ours only when its check can read /proc. Without it every
/// video failed. A container doesn't allow a new /proc but does allow the
/// nested sandbox, so there it is left out.
fn sandbox_argv(
    bwrap: &Path,
    input: &Path,
    inner_input: &str,
    work: &Path,
    exec: &[OsString],
    pixels: u32,
    own_proc: bool,
) -> Vec<OsString> {
    let mut argv: Vec<OsString> = vec![bwrap.into()];
    let mut add = |items: &[&str]| argv.extend(items.iter().map(OsString::from));
    add(&["--ro-bind", "/usr", "/usr"]);
    add(&[
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
    ]);
    add(&[
        "--symlink",
        "usr/bin",
        "/bin",
        "--symlink",
        "usr/sbin",
        "/sbin",
    ]);
    add(&["--ro-bind-try", "/etc/ld.so.cache", "/etc/ld.so.cache"]);
    add(&["--ro-bind-try", "/etc/fonts", "/etc/fonts"]);
    add(&["--dev", "/dev"]);
    if own_proc {
        add(&["--proc", "/proc"]);
    }
    argv.push("--bind".into());
    argv.push(work.into());
    argv.push("/tmp".into());
    argv.push("--ro-bind".into());
    argv.push(input.into());
    argv.push(inner_input.into());
    let mut add = |items: &[&str]| argv.extend(items.iter().map(OsString::from));
    add(&[
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--clearenv",
    ]);
    add(&[
        "--setenv",
        "PATH",
        "/usr/bin:/bin",
        "--setenv",
        "HOME",
        "/tmp",
        "--",
    ]);
    let input_uri = format!("file://{inner_input}");
    let size = pixels.to_string();
    for arg in exec {
        let replaced = arg
            .to_string_lossy()
            .replace("%u", &input_uri)
            .replace("%i", inner_input)
            .replace("%o", INNER_OUTPUT)
            .replace("%s", &size);
        argv.push(replaced.into());
    }
    argv
}

fn create_private_dir(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; // E2-13 allow: thumbnail cache, not user files
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)); // E2-13 allow: thumbnail cache, not user files
    Ok(())
}

fn load_specs() -> Vec<Spec> {
    let mut dirs = vec![glib::user_data_dir()];
    dirs.extend(glib::system_data_dirs());
    let mut specs = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir.join("thumbnailers")) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "thumbnailer"))
        {
            if let Some(spec) = parse_spec(&path) {
                specs.push(spec);
            }
        }
    }
    specs
}

fn parse_spec(path: &Path) -> Option<Spec> {
    let file = glib::KeyFile::new();
    file.load_from_file(path, glib::KeyFileFlags::NONE).ok()?;
    let group = "Thumbnailer Entry";
    if let Ok(try_exec) = file.string(group, "TryExec") {
        glib::find_program_in_path(try_exec.as_str())?;
    }
    let exec = glib::shell_parse_argv(file.string(group, "Exec").ok()?.as_str()).ok()?;
    let mime_types = file
        .string_list(group, "MimeType")
        .ok()?
        .iter()
        .map(|m| m.to_string())
        .collect();
    Some(Spec { mime_types, exec })
}

/// Adds tEXt chunks (FreeDesktop thumbnail metadata) right after the PNG
/// header chunk. Returns None if `png` is not a PNG.
fn add_png_text(png: &[u8], entries: &[(&str, &str)]) -> Option<Vec<u8>> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !png.starts_with(SIGNATURE) || png.len() < 33 {
        return None;
    }
    let ihdr_len = u32::from_be_bytes(png[8..12].try_into().ok()?) as usize;
    let after_ihdr = 8 + 12 + ihdr_len;
    let mut out = png[..after_ihdr].to_vec();
    for (key, value) in entries {
        let mut data = key.as_bytes().to_vec();
        data.push(0);
        data.extend_from_slice(value.as_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut chunk = b"tEXt".to_vec();
        chunk.extend_from_slice(&data);
        out.extend_from_slice(&chunk);
        out.extend_from_slice(&crc32(&chunk).to_be_bytes());
    }
    out.extend_from_slice(&png[after_ihdr..]);
    Some(out)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_cover_the_screen_and_never_shrink() {
        assert_eq!(size_for(0.0), ("large", 256));
        assert_eq!(size_for(245.0), ("large", 256), "small cards at 125%");
        assert_eq!(size_for(300.0), ("x-large", 512), "medium cards at 125%");
        assert_eq!(size_for(592.0), ("xx-large", 1024), "large cards at 200%");
        assert_eq!(size_for(5000.0), ("xx-large", 1024), "the biggest there is");
        assert_eq!(size_of_path("/c/thumbnails/normal/a.png"), 128);
        assert_eq!(size_of_path("/c/thumbnails/large/a.png"), 256);
        assert_eq!(size_of_path("/c/thumbnails/x-large/a.png"), 512);
        assert_eq!(size_of_path("/c/thumbnails/xx-large/a.png"), 1024);
        assert_eq!(size_of_path("/elsewhere/a.png"), 256);
    }

    #[test]
    fn the_sandbox_has_its_own_proc_where_it_can_and_no_network() {
        let exec = [
            "gst-video-thumbnailer",
            "--input-uri",
            "%u",
            "--output",
            "%o",
            "--size",
            "%s",
        ]
        .map(OsString::from);
        let argv = |own_proc| {
            sandbox_argv(
                Path::new("/usr/bin/bwrap"),
                Path::new("/home/a/v.mp4"),
                "/tmp/gnome-desktop-file-to-thumbnail.mp4",
                Path::new("/home/a/.cache/w"),
                &exec,
                512,
                own_proc,
            )
            .iter()
            .map(|a| a.to_string_lossy().into())
            .collect::<Vec<String>>()
        };
        let without = argv(false);
        assert!(!without.contains(&"--proc".to_string()));
        assert!(without.contains(&"--unshare-all".to_string()));
        let text = argv(true);
        let pair = |a: &str, b: &str| text.windows(2).any(|w| w[0] == a && w[1] == b);
        assert!(
            pair("--proc", "/proc"),
            "glycin needs it to see it can't nest"
        );
        assert!(text.contains(&"--unshare-all".to_string()));
        // The work folder is the sandbox's /tmp, and the input is bound into
        // it afterwards (the other way round, /tmp would cover it), under the
        // names Ubuntu's AppArmor profiles allow thumbnailers.
        let at = |a: &str, b: &str| text.windows(2).position(|w| w[0] == a && w[1] == b);
        let tmp = at("/home/a/.cache/w", "/tmp").expect("the work folder is /tmp");
        let input =
            at("/home/a/v.mp4", "/tmp/gnome-desktop-file-to-thumbnail.mp4").expect("the input");
        assert!(tmp < input, "the input is bound after /tmp");
        assert!(!text.contains(&"--tmpfs".to_string()));
        assert!(text.ends_with(&[
            "gst-video-thumbnailer".into(),
            "--input-uri".into(),
            "file:///tmp/gnome-desktop-file-to-thumbnail.mp4".into(),
            "--output".into(),
            "/tmp/gnome-desktop-thumbnailer.png".into(),
            "--size".into(),
            "512".into(),
        ]));
    }

    #[test]
    fn crc_matches_the_png_spec() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn text_chunks_go_after_the_header() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0; 13]);
        png.extend_from_slice(&[0; 4]);
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&crc32(b"IEND").to_be_bytes());
        let tagged = add_png_text(&png, &[("Thumb::URI", "file:///x")]).unwrap();
        let ihdr_end = 8 + 12 + 13;
        assert_eq!(&tagged[ihdr_end + 4..ihdr_end + 8], b"tEXt");
        assert!(tagged.ends_with(&png[ihdr_end..]));
        assert!(add_png_text(b"not a png", &[]).is_none());
    }
}
