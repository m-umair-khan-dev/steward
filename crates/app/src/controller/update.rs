// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Check for Updates (P14-T05, ADR 0023): the newest Steward for this
//! edition, from the repository's GitHub releases.
//!
//! Automatic checks run daily by default (weekly, monthly or never in
//! Preferences › General). They never interrupt: a found update shows as a
//! small "Update" button beside the main menu, and the menu item says so.
//! The dialog opens only when the person asks (the menu, Preferences, or
//! that button).

use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gettextrs::{gettext, ngettext};
use gio::prelude::*;
use serde_json::{Value, json};
use steward_core::update::{self, Edition, Problem, Release};

use super::{Controller, dirty};
use crate::settings;

/// Where the check is.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    /// Nothing newer for this edition.
    Current,
    /// A newer release with a file for this edition (or the Snap Store's).
    Available,
    /// Downloading: bytes so far and in all.
    Downloading(u64, u64),
    Installing,
    Installed,
    /// The Flatpak, handed to the system's software installer.
    Opened,
    /// Downloaded and checked in the background (automatic updates, the
    /// Flatpak): one click hands it to the software installer.
    Ready,
    Failed(String),
}

impl Phase {
    fn id(&self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Checking => "checking",
            Phase::Current => "current",
            Phase::Available => "available",
            Phase::Downloading(..) => "downloading",
            Phase::Installing => "installing",
            Phase::Installed => "installed",
            Phase::Opened => "opened",
            Phase::Ready => "ready",
            Phase::Failed(_) => "failed",
        }
    }
}

#[derive(Default)]
pub struct UpdateState {
    phase: Phase,
    release: Option<Release>,
    /// Why the last check failed (logged; the dialog still says one thing).
    problem: Option<Problem>,
    file: Option<PathBuf>,
    /// The check runs on a thread; a newer request replaces an older one.
    generation: u64,
    /// This download or install was started by automatic updates, not by
    /// a click (ADR 0024).
    background: bool,
    /// Turning automatic updates on or off is waiting for the helper (the
    /// .deb's password question).
    auto_pending: bool,
    /// Installing Pivot from Preferences › Extensions (PX-T02): running,
    /// and whether the last try failed.
    pivot_installing: bool,
    pivot_install_failed: bool,
}

thread_local! {
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Seconds between automatic checks; `None` for never.
fn interval(frequency: &str) -> Option<i64> {
    match frequency {
        "never" => None,
        "weekly" => Some(7 * 86_400),
        "monthly" => Some(30 * 86_400),
        _ => Some(86_400),
    }
}

/// This installation's edition. Test builds may pretend to be another.
pub fn edition() -> Edition {
    #[cfg(feature = "e2e")]
    if let Ok(label) = std::env::var("STEWARD_TEST_EDITION") {
        return Edition::detect(None, Some(&label));
    }
    Edition::detect(super::detect_sandbox(), update::build_label())
}

/// Where releases are asked for: GitHub's API, and the release page as the
/// fallback. Test builds point both at a local server, and never ask GitHub
/// unless told to.
fn source() -> Option<(String, Option<String>)> {
    #[cfg(feature = "e2e")]
    {
        let api = std::env::var("STEWARD_UPDATE_URL").ok()?;
        Some((api, std::env::var("STEWARD_UPDATE_PAGE_URL").ok()))
    }
    #[cfg(not(feature = "e2e"))]
    {
        Some((update::latest_url(), Some(update::latest_page_url())))
    }
}

fn edition_label(edition: &Edition) -> String {
    match edition {
        Edition::Deb(release) => format!("{} {release} (.deb)", gettext("Ubuntu")),
        Edition::Flatpak => gettext("Flatpak"),
        Edition::Snap => gettext("Snap"),
        Edition::Arch => gettext("Arch Linux package"),
        Edition::Source => gettext("Built from source"),
    }
}

/// "Today", "Yesterday", "5 days ago" for the last check.
fn when(seconds: i64) -> String {
    if seconds <= 0 {
        return gettext("Never");
    }
    let days = (now() - seconds).max(0) / 86_400;
    match days {
        0 => gettext("Today"),
        1 => gettext("Yesterday"),
        n => ngettext("{} day ago", "{} days ago", n as u32).replace("{}", &n.to_string()),
    }
}

impl Controller {
    /// At start-up: the first automatic check a little after the window is
    /// up, then a look every hour whether one is due.
    pub fn update_schedule(&mut self) {
        if SCHEDULED.with(|s| s.replace(true)) {
            return;
        }
        let first = std::env::var("STEWARD_UPDATE_DELAY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(45);
        glib::timeout_add_seconds_local_once(first, || super::with(|c| c.update_if_due()));
        glib::timeout_add_seconds_local(3600, || {
            super::with(|c| c.update_if_due());
            glib::ControlFlow::Continue
        });
    }

    fn update_if_due(&mut self) {
        let s = settings::get();
        let Some(every) = interval(&s.string("update-check")) else {
            steward_core::log_debug!("update check: automatic checks are off");
            return;
        };
        let busy = !matches!(
            self.update.phase,
            Phase::Idle | Phase::Current | Phase::Failed(_)
        );
        if matches!(edition(), Edition::Source) || busy {
            steward_core::log_debug!("update check: not for this edition, or busy");
            return;
        }
        if now() - s.int64("update-last-check") >= every {
            self.update_check(false);
        } else {
            steward_core::log_debug!("update check: not due yet");
        }
    }

    /// Menu › Check for Updates, Preferences › Check Now: the dialog opens
    /// and shows the check as it happens.
    pub fn update_ask(&mut self) {
        if !matches!(
            self.update.phase,
            Phase::Downloading(..)
                | Phase::Installing
                | Phase::Installed
                | Phase::Opened
                | Phase::Ready
        ) {
            self.update_check(true);
        }
        self.show_dialog("update");
        self.mark(dirty::PREFS);
    }

    /// The "Update" button beside the menu: the dialog, as things stand.
    pub fn update_show(&mut self) {
        self.show_dialog("update");
        self.mark(dirty::PREFS);
    }

    fn update_check(&mut self, manual: bool) {
        let Some((api, page)) = source() else {
            if manual {
                self.update.phase = Phase::Failed(gettext("Update checks are off in test builds."));
            }
            self.mark(dirty::PREFS);
            return;
        };
        self.update.phase = Phase::Checking;
        self.update.generation += 1;
        let generation = self.update.generation;
        self.mark(dirty::PREFS);
        std::thread::spawn(move || {
            let result = update::check(&api, page.as_deref());
            glib::MainContext::default().invoke(move || {
                super::later(move |c| c.update_checked(generation, result));
            });
        });
    }

    fn update_checked(&mut self, generation: u64, result: Result<Release, Problem>) {
        if generation != self.update.generation {
            return;
        }
        let s = settings::get();
        match result {
            Ok(release) => {
                self.update.problem = None;
                let _ = s.set_int64("update-last-check", now());
                let newer = update::is_newer(env!("CARGO_PKG_VERSION"), &release.version);
                let edition = edition();
                let offered = match edition {
                    Edition::Snap => true, // the Snap Store brings it
                    _ => update::pick(&release, &edition).is_some(),
                };
                self.update.phase = if newer && offered {
                    Phase::Available
                } else {
                    Phase::Current
                };
                let skipped = s.string("update-skipped") == release.version.as_str();
                self.update.release = Some(release);
                if self.update.phase == Phase::Available && auto_on() && !skipped {
                    self.update_in_background();
                }
            }
            Err(problem) => {
                glib::g_warning!(
                    "steward",
                    "update check failed: {problem} ({})",
                    problem.id()
                );
                self.update.phase = Phase::Failed(gettext(
                    "Steward could not reach GitHub. Check your connection and try again.",
                ));
                self.update.problem = Some(problem);
            }
        }
        self.mark(dirty::PREFS);
    }

    /// Automatic updates (ADR 0024), once a check finds a newer version:
    /// the .deb's helper installs it; the Flatpak is downloaded and checked,
    /// ready for one click.
    fn update_in_background(&mut self) {
        self.update.background = true;
        match edition() {
            Edition::Deb(_) => self.update_run_helper_install(),
            Edition::Flatpak | Edition::Arch => self.update_fetch(),
            Edition::Snap | Edition::Source => self.update.background = false,
        }
    }

    /// Download and Install: fetch this edition's file, check its sum,
    /// then hand it to the installer.
    pub fn update_install(&mut self) {
        // A click: whatever happens next, the person is watching.
        self.update.background = false;
        // With automatic updates on, the .deb's helper does it, without the
        // password.
        if matches!(edition(), Edition::Deb(_)) && auto_on() && self.update.release.is_some() {
            self.update_run_helper_install();
            return;
        }
        self.update_fetch();
    }

    /// Fetches this edition's file and checks its sum; a click then hands it
    /// to the installer, automatic updates leave the Flatpak ready.
    fn update_fetch(&mut self) {
        let Some(release) = self.update.release.clone() else {
            return;
        };
        let Some((package, sums)) = update::pick(&release, &edition()) else {
            return;
        };
        if let Some(file) = self.update.file.clone().filter(|f| f.exists()) {
            self.update_run_installer(file);
            return;
        }
        self.update.phase = Phase::Downloading(0, package.size);
        self.update.generation += 1;
        let generation = self.update.generation;
        self.mark(dirty::PREFS);
        let folder = update::download_dir();
        std::thread::spawn(move || {
            let mut last = std::time::Instant::now();
            let result = update::download(&package, &sums, &folder, |done, total| {
                // A few progress reports a second are enough for the bar.
                if last.elapsed() >= Duration::from_millis(150) {
                    last = std::time::Instant::now();
                    glib::MainContext::default().invoke(move || {
                        super::later(move |c| {
                            if c.update.generation == generation {
                                c.update.phase = Phase::Downloading(done, total);
                                c.mark(dirty::PREFS);
                            }
                        });
                    });
                }
            });
            glib::MainContext::default().invoke(move || {
                super::later(move |c| c.update_downloaded(generation, result));
            });
        });
    }

    fn update_downloaded(&mut self, generation: u64, result: Result<PathBuf, String>) {
        if generation != self.update.generation {
            return;
        }
        match result {
            Ok(file) => {
                self.update.file = Some(file.clone());
                if self.update.background && matches!(edition(), Edition::Flatpak | Edition::Arch) {
                    // Automatic updates: ready, and one click finishes it.
                    self.update.phase = Phase::Ready;
                    self.mark(dirty::PREFS);
                } else {
                    self.update_run_installer(file);
                }
            }
            Err(error) => {
                glib::g_warning!("steward", "update download failed: {error}");
                self.update.phase = Phase::Failed(gettext(
                    "The download did not finish or did not match its checksum, so nothing was installed. Try again.",
                ));
                self.mark(dirty::PREFS);
            }
        }
    }

    /// The .deb goes to apt and the Arch package to pacman (both ask for the
    /// password); the Flatpak opens in the system's software installer.
    fn update_run_installer(&mut self, file: PathBuf) {
        let path = file.display().to_string();
        let argv: Vec<String> = match edition() {
            Edition::Deb(_) => installer_command(&path),
            Edition::Arch => arch_installer_command(&path),
            _ => {
                let uri = gio::File::for_path(&file).uri();
                if let Err(error) =
                    gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE)
                {
                    glib::g_warning!("steward", "could not open the update: {error}");
                    self.update.phase = Phase::Failed(gettext(
                        "No software installer opened the update. It is in Steward’s cache folder; open it from there.",
                    ));
                } else {
                    self.update.phase = Phase::Opened;
                }
                self.mark(dirty::PREFS);
                return;
            }
        };
        self.update.phase = Phase::Installing;
        self.mark(dirty::PREFS);
        let args: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
        match gio::Subprocess::newv(&args, gio::SubprocessFlags::NONE) {
            Ok(process) => {
                glib::spawn_future_local(async move {
                    let ok = process.wait_check_future().await.is_ok();
                    super::with(|c| {
                        c.update.phase = if ok {
                            Phase::Installed
                        } else {
                            Phase::Failed(gettext(
                                "The update was not installed. If you cancelled the password question, try again.",
                            ))
                        };
                        c.mark(dirty::PREFS);
                    });
                });
            }
            Err(error) => {
                glib::g_warning!("steward", "could not start the installer: {error}");
                self.update.phase = Phase::Failed(gettext("The installer could not start."));
                self.mark(dirty::PREFS);
            }
        }
    }

    /// The .deb's helper installs the newest release itself (it takes no file
    /// from Steward); with automatic updates on, polkit lets it run without
    /// the password.
    fn update_run_helper_install(&mut self) {
        self.update.phase = Phase::Installing;
        self.update.generation += 1;
        let generation = self.update.generation;
        self.mark(dirty::PREFS);
        self.update_helper("install", move |c, ok| {
            if c.update.generation != generation {
                return;
            }
            c.update.phase = if ok {
                Phase::Installed
            } else {
                Phase::Failed(gettext(
                    "The update was not installed. Steward will try again at the next check.",
                ))
            };
        });
    }

    /// Preferences or the Software Update dialog: "Install updates
    /// automatically". Turning it on is the person's consent; on the .deb it
    /// also asks for the administrator password, once (ADR 0024).
    pub fn update_set_auto(&mut self, on: bool) {
        if self.update.auto_pending || on == auto_on() {
            self.mark(dirty::PREFS);
            return;
        }
        match edition() {
            Edition::Deb(_) => {
                self.update.auto_pending = true;
                self.mark(dirty::PREFS);
                self.update_helper(if on { "enable" } else { "disable" }, move |c, ok| {
                    c.update.auto_pending = false;
                    if ok || !on {
                        // Off is off, even if the rule could not be removed:
                        // Steward stops asking the helper.
                        let _ = settings::get().set_boolean("update-auto", on);
                    } else {
                        c.toast(&gettext(
                            "Automatic updates stay off: Ubuntu did not give permission.",
                        ));
                    }
                    if ok && on && c.update.phase == Phase::Available {
                        c.update_in_background();
                    }
                });
            }
            Edition::Flatpak | Edition::Arch => {
                let _ = settings::get().set_boolean("update-auto", on);
                if on && self.update.phase == Phase::Available {
                    self.update_in_background();
                }
            }
            Edition::Snap | Edition::Source => {}
        }
        self.mark(dirty::PREFS);
    }

    /// Runs `steward-update-helper <verb>` through pkexec, then `done` with
    /// whether it worked.
    fn update_helper(&mut self, verb: &str, done: impl FnOnce(&mut Self, bool) + 'static) {
        let argv = helper_command(verb);
        let args: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
        match gio::Subprocess::newv(&args, gio::SubprocessFlags::NONE) {
            Ok(process) => {
                let verb = verb.to_string();
                glib::spawn_future_local(async move {
                    let ok = process.wait_check_future().await.is_ok();
                    if !ok {
                        glib::g_warning!("steward", "steward-update-helper {verb} did not work");
                    }
                    super::with(|c| {
                        done(c, ok);
                        c.mark(dirty::PREFS);
                    });
                });
            }
            Err(error) => {
                glib::g_warning!("steward", "could not start steward-update-helper: {error}");
                done(self, false);
                self.mark(dirty::PREFS);
            }
        }
    }

    /// Install Pivot (PX-T02, ADR 0030). The .deb editions run the helper
    /// (the administrator password each time), which fetches and checks
    /// Pivot's newest release itself; the others open Pivot's release page,
    /// as their own installer brings it.
    pub fn extension_install(&mut self, id: &str) {
        if id != "pivot" || self.update.pivot_installing {
            return;
        }
        if let Edition::Deb(_) = edition() {
            self.update.pivot_installing = true;
            self.update.pivot_install_failed = false;
            self.update_helper("install-pivot", |c, ok| {
                c.update.pivot_installing = false;
                c.update.pivot_install_failed = !ok;
            });
        } else {
            self.open_page(update::pivot_latest_page_url());
        }
        self.mark(dirty::PREFS);
    }

    /// For the Extensions page: whether Pivot is being installed, the last
    /// try failed, and this edition installs it itself.
    pub fn extension_json(&self) -> Value {
        json!({
            "installing": self.update.pivot_installing,
            "failed": self.update.pivot_install_failed,
            "here": matches!(edition(), Edition::Deb(_)),
        })
    }

    /// Skip This Version: no reminder until a newer one comes out.
    pub fn update_skip(&mut self) {
        if let Some(release) = &self.update.release {
            let _ = settings::get().set_string("update-skipped", &release.version);
        }
        self.close_dialog();
        self.mark(dirty::PREFS);
    }

    /// The release's page on GitHub, in the browser.
    pub fn update_notes(&mut self) {
        let page = self
            .update
            .release
            .as_ref()
            .map(|r| r.page.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| {
                format!("https://github.com/{}/releases/latest", update::REPOSITORY)
            });
        self.open_page(page);
    }

    /// A release page in the browser (test builds note it instead).
    fn open_page(&mut self, page: String) {
        #[cfg(feature = "e2e")]
        {
            self.update_opened = page;
        }
        #[cfg(not(feature = "e2e"))]
        if let Err(error) = gio::AppInfo::launch_default_for_uri(&page, gio::AppLaunchContext::NONE)
        {
            glib::g_warning!("steward", "could not open the release page: {error}");
        }
    }

    /// Restart after installing: a new Steward starts once this one has gone.
    pub fn update_restart(&mut self) {
        let pid = std::process::id();
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "steward".into());
        let exe = exe.trim_end_matches(" (deleted)").to_string();
        let script = format!("while kill -0 {pid} 2>/dev/null; do sleep 0.2; done; exec \"$0\"");
        let argv = ["sh", "-c", script.as_str(), exe.as_str()];
        let args: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
        if gio::Subprocess::newv(&args, gio::SubprocessFlags::NONE).is_ok() {
            self.emit(super::Event::Quit);
        }
    }

    /// For Preferences, the menu, the header and the dialog.
    pub fn update_json(&self) -> Value {
        let s = settings::get();
        let edition = edition();
        let release = self.update.release.as_ref();
        let latest = release.map(|r| r.version.clone()).unwrap_or_default();
        let skipped = s.string("update-skipped").to_string();
        let available = self.update.phase == Phase::Available
            || matches!(
                self.update.phase,
                Phase::Downloading(..)
                    | Phase::Installing
                    | Phase::Installed
                    | Phase::Opened
                    | Phase::Ready
            );
        let (done, total) = match self.update.phase {
            Phase::Downloading(done, total) => (done, total),
            _ => (0, 0),
        };
        json!({
            "phase": self.update.phase.id(),
            "error": match &self.update.phase { Phase::Failed(text) => text.clone(), _ => String::new() },
            // Why it failed, for a later dialog: "rate-limited", "clock",
            // "offline" or "other", and the wait GitHub named, in minutes.
            "problem": self.update.problem.as_ref().map(Problem::id).unwrap_or(""),
            "retryMinutes": self.update.problem.as_ref().and_then(Problem::retry_minutes),
            "current": env!("CARGO_PKG_VERSION"),
            "latest": latest,
            "published": release.map(|r| r.published.clone()).unwrap_or_default(),
            "highlights": release.map(|r| update::highlights(&r.notes, 8)).unwrap_or_default(),
            "page": release.map(|r| r.page.clone()).unwrap_or_default(),
            "edition": edition.id(),
            "editionLabel": edition_label(&edition),
            // The header's button: only for a version not skipped.
            // Automatic updates also show it once the update is ready or in.
            "badge": (self.update.phase == Phase::Available && latest != skipped)
                || (self.update.background && matches!(self.update.phase, Phase::Ready | Phase::Installed)),
            "available": available,
            "canInstall": matches!(edition, Edition::Deb(_) | Edition::Flatpak | Edition::Arch),
            // Install updates automatically (ADR 0024): the setting, and
            // whether the .deb's password question is still open.
            "auto": auto_on(),
            "autoPending": self.update.auto_pending,
            "background": self.update.background,
            "fraction": if total > 0 { done as f64 / total as f64 } else { 0.0 },
            "progress": if total > 0 {
                format!("{} {} {}", crate::format::size(done), gettext("of"), crate::format::size(total))
            } else { String::new() },
            "frequency": s.string("update-check").to_string(),
            "lastChecked": when(s.int64("update-last-check")),
        })
    }

    #[cfg(feature = "e2e")]
    pub fn update_test_json(&self) -> Value {
        let mut state = self.update_json();
        state["opened"] = json!(self.update_opened);
        state["file"] = json!(self.update.file.as_ref().map(|f| f.display().to_string()));
        state
    }
}

/// Whether "Install updates automatically" is on, for an edition that can.
fn auto_on() -> bool {
    matches!(
        edition(),
        Edition::Deb(_) | Edition::Flatpak | Edition::Arch
    ) && settings::get().boolean("update-auto")
}

/// The .deb's update helper through pkexec. Test builds run a stand-in that
/// notes what it was asked.
fn helper_command(verb: &str) -> Vec<String> {
    #[cfg(feature = "e2e")]
    if let Ok(program) = std::env::var("STEWARD_UPDATE_HELPER") {
        return vec![program, verb.to_string()];
    }
    ["pkexec", "/usr/libexec/steward-update-helper", verb]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// apt installs the .deb after the password question (pkexec). Test builds
/// run a stand-in that notes what it was given.
fn installer_command(path: &str) -> Vec<String> {
    #[cfg(feature = "e2e")]
    if let Ok(program) = std::env::var("STEWARD_UPDATE_INSTALLER") {
        return vec![program, path.to_string()];
    }
    ["pkexec", "/usr/bin/apt-get", "install", "-y", path]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// pacman installs the Arch package after the password question (pkexec),
/// fetching any new dependency from the system's repositories. Test builds
/// run the same stand-in as for the .deb.
fn arch_installer_command(path: &str) -> Vec<String> {
    #[cfg(feature = "e2e")]
    if let Ok(program) = std::env::var("STEWARD_UPDATE_INSTALLER") {
        return vec![program, path.to_string()];
    }
    ["pkexec", "/usr/bin/pacman", "-U", "--noconfirm", path]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals() {
        assert_eq!(interval("daily"), Some(86_400));
        assert_eq!(interval("weekly"), Some(604_800));
        assert_eq!(interval("monthly"), Some(2_592_000));
        assert_eq!(interval("never"), None);
        assert_eq!(
            interval("anything else"),
            Some(86_400),
            "unknown means the default"
        );
    }
}
