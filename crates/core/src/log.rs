// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The log (P11-T20): what each Steward process did, kept on disk so a
//! problem can be understood after it happened, even when nobody started
//! Steward from a terminal.
//!
//! Each process writes `$XDG_STATE_HOME/steward/<process>.log` (normally
//! `~/.local/state/steward/steward.log`). A file starts afresh at 1 MiB and
//! the previous one is kept as `<process>.log.1`. Every line also goes to
//! standard error, so the journal and the tests still see it.
//!
//! Also recorded: panics with a backtrace, GLib and GTK messages (a fatal
//! GLib error is written before the process ends), and, through
//! [`busy`] and [`watchdog`], the window not responding.
//!
//! `STEWARD_LOG=debug` (or `error`, `warn`, `info`) chooses how much is
//! written; the default is `info`.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A log file starts afresh past this size; the previous one is kept.
pub const MAX_SIZE: u64 = 1024 * 1024;

/// How long the window may be busy before the watchdog writes it down.
pub const UNRESPONSIVE: Duration = Duration::from_secs(5);

/// A finished task this slow is written down even though it ended.
pub const SLOW: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    /// `STEWARD_LOG`'s value; anything else means the default, info.
    pub fn parse(text: &str) -> Level {
        match text.trim().to_ascii_lowercase().as_str() {
            "error" => Level::Error,
            "warn" | "warning" => Level::Warn,
            "debug" | "all" => Level::Debug,
            _ => Level::Info,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // pad, not write_str, so `{:<5}` lines the levels up.
        f.pad(self.name())
    }
}

struct Sink {
    process: String,
    path: Option<PathBuf>,
    file: Option<File>,
    size: u64,
    level: Level,
}

fn sink() -> &'static Mutex<Sink> {
    static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();
    SINK.get_or_init(|| {
        Mutex::new(Sink {
            process: "steward".into(),
            path: None,
            file: None,
            size: 0,
            level: Level::Info,
        })
    })
}

/// The folder the logs go in, from the environment: `$XDG_STATE_HOME`, or
/// `.local/state` in the snap's own folder or the home folder.
pub fn dir_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|v| !v.is_empty());
    let state = match set("XDG_STATE_HOME") {
        Some(dir) => PathBuf::from(dir),
        // The snap may not write hidden folders of the home folder, but its
        // own folder is always writable.
        None => PathBuf::from(set("SNAP_USER_DATA").or_else(|| set("HOME"))?).join(".local/state"),
    };
    Some(state.join("steward"))
}

/// Where this process's log is, once [`init`] found a place for it.
pub fn path() -> Option<PathBuf> {
    sink().lock().ok()?.path.clone()
}

/// The log of the window process (the one Report a Bug points to).
pub fn app_log_path() -> Option<PathBuf> {
    dir_from(|name| std::env::var(name).ok()).map(|dir| dir.join("steward.log"))
}

/// Starts this process's log: opens the file, records panics and GLib's
/// messages, and writes the first line. Calling it again does nothing.
pub fn init(process: &str) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let level = std::env::var("STEWARD_LOG")
        .map(|v| Level::parse(&v))
        .unwrap_or(Level::Info);
    let dir = dir_from(|name| std::env::var(name).ok());
    let path = dir.map(|dir| dir.join(format!("{process}.log")));
    if let Ok(mut s) = sink().lock() {
        s.process = process.to_string();
        s.level = level;
        if let Some(path) = path {
            s.file = open(&path);
            let meta = s.file.as_ref().and_then(|f| f.metadata().ok());
            s.size = meta.map_or(0, |m| m.len());
            s.path = s.file.is_some().then_some(path);
        }
    }
    #[cfg(feature = "observe")]
    crate::trace::init(process);
    install_panic_hook();
    install_glib_writer();
    write(
        Level::Info,
        &format!(
            "{process} {} started (pid {})",
            env!("CARGO_PKG_VERSION"),
            std::process::id()
        ),
    );
}

/// Opens the log for appending; a full one is first moved to `.log.1`.
fn open(path: &Path) -> Option<File> {
    fs::create_dir_all(path.parent()?).ok()?; // E2-13 allow: the log's own folder
    if fs::metadata(path).is_ok_and(|m| m.len() >= MAX_SIZE) {
        rotate(path);
    }
    append(path)
}

/// The log file, opened for appending (created if missing).
fn append(path: &Path) -> Option<File> {
    let mut options = OpenOptions::new(); // E2-13 allow: the log's own file
    options.create(true).append(true).open(path).ok()
}

fn rotate(path: &Path) {
    let mut old = path.as_os_str().to_owned();
    old.push(".1");
    let _ = fs::rename(path, PathBuf::from(old)); // E2-13 allow: the log's own file
}

/// The time as people read it in a log: local, to the millisecond.
fn now() -> String {
    glib::DateTime::now_local()
        .ok()
        .and_then(|t| {
            let base = t.format("%Y-%m-%d %H:%M:%S").ok()?;
            Some(format!("{base}.{:03}", t.microsecond() / 1000))
        })
        .unwrap_or_default()
}

/// The line written for one message (several lines are indented).
pub fn line(time: &str, level: Level, process: &str, message: &str) -> String {
    let message = message.trim_end().replace('\n', "\n    ");
    format!("{time} {level:<5} {process}: {message}\n")
}

/// Writes one message, if the level is wanted.
pub fn write(level: Level, message: &str) {
    let Ok(mut s) = sink().lock() else {
        return;
    };
    if level > s.level {
        return;
    }
    let text = line(&now(), level, &s.process, message);
    let _ = std::io::stderr().write_all(text.as_bytes());
    if s.file.is_none() {
        return;
    }
    if s.size + text.len() as u64 > MAX_SIZE
        && let Some(path) = s.path.clone()
    {
        s.file = None;
        rotate(&path);
        s.file = append(&path);
        s.size = 0;
    }
    if let Some(file) = s.file.as_mut()
        && file.write_all(text.as_bytes()).is_ok()
    {
        s.size += text.len() as u64;
    }
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Error, &format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Warn, &format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Info, &format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Debug, &format!($($arg)*)) };
}

/// A panic is written with where it happened and a backtrace, then the
/// usual message follows on standard error.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let backtrace = std::backtrace::Backtrace::force_capture();
        write(
            Level::Error,
            &format!("panic in thread {name}: {info}\n{backtrace}"),
        );
        previous(info);
    }));
}

/// GLib's and GTK's messages (warnings and worse) go into the log too,
/// then on to GLib's usual writer. A fatal error is written before GLib
/// ends the process.
fn install_glib_writer() {
    use glib::LogLevel;
    glib::log_set_writer_func(|level, fields| {
        let ours = match level {
            LogLevel::Error | LogLevel::Critical => Some(Level::Error),
            LogLevel::Warning => Some(Level::Warn),
            LogLevel::Message => Some(Level::Info),
            LogLevel::Info | LogLevel::Debug => None,
        };
        if let Some(ours) = ours {
            let field = |key: &str| {
                fields
                    .iter()
                    .find(|f| f.key() == key)
                    .and_then(|f| f.value_str())
                    .unwrap_or("")
                    .to_string()
            };
            let mut domain = field("GLIB_DOMAIN");
            if domain.is_empty() {
                domain = "glib".into();
            }
            let message = field("MESSAGE");
            write(ours, &format!("[{domain}] {message}"));
        }
        glib::log_writer_default(level, fields)
    });
}

// ---------------------------------------------------------------------------
// Not responding

/// What the main thread is doing, innermost last, with when each began.
struct Task {
    id: u64,
    label: String,
    started: Instant,
    reported: u32,
    /// Its span while tracing is on ([`crate::trace`]).
    #[cfg(feature = "observe")]
    span: Option<SpanStart>,
}

#[cfg(feature = "observe")]
struct SpanStart {
    trace: String,
    id: String,
    parent: Option<String>,
    start_ns: u128,
    thread: String,
}

fn tasks() -> &'static Mutex<Vec<Task>> {
    static TASKS: OnceLock<Mutex<Vec<Task>>> = OnceLock::new();
    TASKS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Milliseconds since [`watchdog`] started at the main loop's last beat.
static BEAT: AtomicU64 = AtomicU64::new(0);

fn clock() -> &'static Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now)
}

fn millis() -> u64 {
    clock().elapsed().as_millis() as u64
}

/// Marks the main thread busy with `label` until the guard is dropped. A
/// task that takes longer than [`SLOW`] is written down when it ends; one
/// that takes longer than [`UNRESPONSIVE`] is written down while it runs.
#[must_use = "the task ends when the guard is dropped"]
pub fn busy(label: impl Into<String>) -> Busy {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut t) = tasks().lock() {
        // The task it runs inside, if any, is its parent span.
        #[cfg(feature = "observe")]
        let span = crate::trace::enabled().then(|| {
            let outer = t.last().and_then(|task| task.span.as_ref());
            SpanStart {
                trace: outer.map_or_else(|| crate::trace::trace_id(id), |o| o.trace.clone()),
                id: crate::trace::span_id(id),
                parent: outer.map(|o| o.id.clone()),
                start_ns: crate::trace::now_ns(),
                thread: std::thread::current()
                    .name()
                    .unwrap_or("unnamed")
                    .to_string(),
            }
        });
        t.push(Task {
            id,
            label: label.into(),
            started: Instant::now(),
            reported: 0,
            #[cfg(feature = "observe")]
            span,
        });
    }
    Busy { id }
}

pub struct Busy {
    id: u64,
}

impl Drop for Busy {
    fn drop(&mut self) {
        let Ok(mut t) = tasks().lock() else {
            return;
        };
        let Some(at) = t.iter().position(|task| task.id == self.id) else {
            return;
        };
        let task = t.remove(at);
        drop(t);
        let took = task.started.elapsed();
        #[cfg(feature = "observe")]
        if let Some(span) = task.span {
            crate::trace::record(crate::trace::Span {
                trace: span.trace,
                id: span.id,
                parent: span.parent,
                name: task.label.clone(),
                start_ns: span.start_ns,
                end_ns: span.start_ns + took.as_nanos(),
                thread: span.thread,
            });
        }
        if task.reported > 0 {
            write(
                Level::Warn,
                &format!(
                    "the window responds again: {} took {:.1} s",
                    task.label,
                    took.as_secs_f64()
                ),
            );
        } else if took >= SLOW {
            let secs = took.as_secs_f64();
            write(
                Level::Info,
                &format!("slow: {} took {secs:.1} s", task.label),
            );
        }
    }
}

/// The main loop's heartbeat: call it from a timer on the main thread
/// about once a second.
pub fn beat() {
    BEAT.store(millis(), Ordering::Relaxed);
}

/// What the watchdog writes, if anything, when the main loop last beat
/// `silent` ago and the main thread is busy with `labels` (outermost
/// first; empty when no task is marked). `reported` counts the reports
/// already written for this stall: one at 5 s, then at 30 s and every
/// 2 minutes.
pub fn verdict(silent: Duration, labels: &[String], reported: u32) -> Option<String> {
    let due = match reported {
        0 => UNRESPONSIVE,
        1 => Duration::from_secs(30),
        n => Duration::from_secs(120 * u64::from(n - 1)),
    };
    if silent < due {
        return None;
    }
    let doing = if labels.is_empty() {
        "no marked task (start-up, drawing or a library call)".to_string()
    } else {
        labels.join(" › ")
    };
    Some(format!(
        "the window has not responded for {} s; busy with: {doing}",
        silent.as_secs()
    ))
}

/// What the main thread is doing, from the kernel: whether it runs, waits
/// for the disk or sleeps, where, and in which system call. The main
/// thread's id is the process id.
fn main_thread_state() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let dir = format!("/proc/self/task/{}", std::process::id());
        let stat = std::fs::read_to_string(format!("{dir}/stat")).ok()?;
        let wchan = std::fs::read_to_string(format!("{dir}/wchan")).unwrap_or_default();
        let syscall = std::fs::read_to_string(format!("{dir}/syscall")).unwrap_or_default();
        Some(describe_thread(&stat, &wchan, &syscall))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Words for a thread's state, from its `/proc` `stat`, `wchan` and
/// `syscall` files.
pub fn describe_thread(stat: &str, wchan: &str, syscall: &str) -> String {
    let state = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .unwrap_or("?");
    let doing = match state {
        "R" => "running",
        "S" => "sleeping",
        "D" => "waiting for the disk",
        "T" | "t" => "stopped",
        _ => "in state",
    };
    let mut out = format!("main thread {doing} ({state})");
    let wchan = wchan.trim();
    if !wchan.is_empty() && wchan != "0" {
        out.push_str(&format!(" in {wchan}"));
    }
    if let Some(number) = syscall
        .split_whitespace()
        .next()
        .and_then(|n| n.parse::<i64>().ok())
        .filter(|n| *n >= 0)
    {
        out.push_str(&format!(", system call {}", syscall_name(number)));
    }
    out
}

/// The name of a system call this machine numbers `number`, for the ones
/// a stalled window usually waits in; otherwise the number.
fn syscall_name(number: i64) -> String {
    #[cfg(target_arch = "x86_64")]
    let name = match number {
        0 => Some("read"),
        1 => Some("write"),
        7 => Some("poll"),
        17 => Some("pread64"),
        18 => Some("pwrite64"),
        35 => Some("nanosleep"),
        74 => Some("fsync"),
        75 => Some("fdatasync"),
        202 => Some("futex"),
        230 => Some("clock_nanosleep"),
        232 => Some("epoll_wait"),
        271 => Some("ppoll"),
        281 => Some("epoll_pwait"),
        _ => None,
    };
    #[cfg(not(target_arch = "x86_64"))]
    let name: Option<&str> = None;
    name.map_or_else(|| number.to_string(), str::to_string)
}

/// Starts the thread that watches the main loop's heartbeat (see [`beat`])
/// and writes down a window that stopped responding, with what it was busy
/// with. Calling it again does nothing.
pub fn watchdog() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    beat();
    let _ = std::thread::Builder::new()
        .name("steward-watchdog".into())
        .spawn(|| {
            let mut reported = 0;
            let mut last_beat = BEAT.load(Ordering::Relaxed);
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let beat_at = BEAT.load(Ordering::Relaxed);
                if beat_at != last_beat {
                    last_beat = beat_at;
                    reported = 0;
                    continue;
                }
                let silent = Duration::from_millis(millis().saturating_sub(beat_at));
                let labels: Vec<String> = tasks()
                    .lock()
                    .map(|t| t.iter().map(|task| task.label.clone()).collect())
                    .unwrap_or_default();
                if let Some(message) = verdict(silent, &labels, reported) {
                    // What the kernel says the window's thread is doing, so
                    // a stall with no marked task still names what held it
                    // (P14-T62).
                    let message = match main_thread_state() {
                        Some(state) => format!("{message}; {state}"),
                        None => message,
                    };
                    write(Level::Warn, &message);
                    reported += 1;
                    if let Ok(mut t) = tasks().lock() {
                        for task in t.iter_mut() {
                            task.reported = reported;
                        }
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stalled_thread_is_described_in_words() {
        let stat = "4132 (steward (main)) S 1 4132 4132 0 -1";
        assert_eq!(
            describe_thread(stat, "futex_wait_queue", "202 0x7f 0x80 0x0"),
            if cfg!(target_arch = "x86_64") {
                "main thread sleeping (S) in futex_wait_queue, system call futex"
            } else {
                "main thread sleeping (S) in futex_wait_queue, system call 202"
            }
        );
        assert_eq!(
            describe_thread("1 (steward) R 0", "0", "running"),
            "main thread running (R)"
        );
        // A page fault: waiting for the disk, not in a system call.
        assert_eq!(
            describe_thread("1 (steward) D 0", "folio_wait_bit_common", "-1 0x7ffd 0x55"),
            "main thread waiting for the disk (D) in folio_wait_bit_common"
        );
        assert_eq!(describe_thread("", "", ""), "main thread in state (?)");
    }

    #[test]
    fn levels_parse_with_info_by_default() {
        assert_eq!(Level::parse("debug"), Level::Debug);
        assert_eq!(Level::parse(" WARN "), Level::Warn);
        assert_eq!(Level::parse("error"), Level::Error);
        assert_eq!(Level::parse("loud"), Level::Info);
        assert!(Level::Error < Level::Info, "lower levels are more severe");
    }

    #[test]
    fn the_folder_follows_xdg_then_the_snap_then_home() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(
            dir_from(env(&[("XDG_STATE_HOME", "/s"), ("HOME", "/h")])),
            Some(PathBuf::from("/s/steward"))
        );
        assert_eq!(
            dir_from(env(&[("SNAP_USER_DATA", "/snap/u"), ("HOME", "/h")])),
            Some(PathBuf::from("/snap/u/.local/state/steward"))
        );
        assert_eq!(
            dir_from(env(&[("XDG_STATE_HOME", ""), ("HOME", "/h")])),
            Some(PathBuf::from("/h/.local/state/steward"))
        );
        assert_eq!(dir_from(env(&[])), None);
    }

    #[test]
    fn lines_carry_time_level_and_process() {
        assert_eq!(
            line("2026-12-05 00:15:50.123", Level::Warn, "steward", "a\nb\n"),
            "2026-12-05 00:15:50.123 WARN  steward: a\n    b\n"
        );
    }

    #[test]
    fn a_full_log_is_kept_as_dot_one() {
        let name = format!("steward-log-test-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("x.log");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, vec![b'a'; MAX_SIZE as usize]).unwrap();
        let mut file = open(&path).expect("the log opens");
        file.write_all(b"new\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
        assert_eq!(fs::metadata(dir.join("x.log.1")).unwrap().len(), MAX_SIZE);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_watchdog_reports_at_5_s_30_s_then_every_2_minutes() {
        let labels = vec!["win.open".to_string(), "load /big".to_string()];
        let secs = Duration::from_secs;
        assert_eq!(verdict(secs(4), &labels, 0), None);
        let first = verdict(secs(5), &labels, 0).expect("reported at 5 s");
        assert!(first.contains("5 s"), "{first}");
        assert!(first.contains("win.open › load /big"), "{first}");
        assert_eq!(verdict(secs(29), &labels, 1), None);
        assert!(verdict(secs(30), &labels, 1).is_some());
        assert_eq!(verdict(secs(119), &labels, 2), None);
        assert!(verdict(secs(240), &labels, 3).is_some());
        let unmarked = verdict(secs(6), &[], 0).unwrap();
        assert!(unmarked.contains("no marked task"), "{unmarked}");
    }

    #[test]
    fn busy_tasks_nest_and_end_in_any_order() {
        let outer = busy("outer-test-task");
        let inner = busy("inner-test-task");
        let labels = || -> Vec<String> {
            tasks()
                .lock()
                .unwrap()
                .iter()
                .map(|t| t.label.clone())
                .filter(|l| l.ends_with("-test-task"))
                .collect()
        };
        assert_eq!(labels(), ["outer-test-task", "inner-test-task"]);
        drop(outer);
        assert_eq!(labels(), ["inner-test-task"]);
        drop(inner);
        assert!(labels().is_empty());
    }
}
