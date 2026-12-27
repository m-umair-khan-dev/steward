// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Open In (P7-T02) and the path bar's commands (P7-T03; reference:
//! developers.gif): open the current folder in a terminal (F4) or an editor
//! (Shift+F4), chosen in Preferences from the apps installed, or your own
//! command.

use std::path::{Path, PathBuf};

use gettextrs::gettext;
use gio::prelude::*;
use serde_json::{Value, json};

use steward_core::openin::{self, Found, PathCommand, Role};

use super::{Controller, Event, dirty, later};
use crate::settings;

#[derive(Default, Debug)]
pub struct OpenInState {
    found: Option<Vec<Found>>,
    /// Whether the system has a terminal launcher, found with the apps.
    system_terminal: bool,
    /// A background look for the installed apps is under way.
    scanning: bool,
    /// Bumped by a rescan, so a look that began before it is not used.
    generation: u32,
    /// The last command started (tests read it): program and arguments, folder.
    last: Option<(Vec<String>, String)>,
}

fn on_path(program: &str) -> bool {
    steward_core::tools::on_path(program)
}

/// The installed terminals and editors, and whether a system terminal
/// launcher exists. Reads every installed app's desktop file: 25-30 ms
/// warm, about 0.3 s just after boot, so it is not done on the main thread
/// unless a command needs the answer at once.
fn scan() -> (Vec<Found>, bool) {
    let desktop: Vec<(String, String, String)> = gio::AppInfo::all()
        .into_iter()
        .filter_map(|app| {
            Some((
                app.id()?.to_string(),
                app.commandline()?.to_string_lossy().into_owned(),
                app.display_name().to_string(),
            ))
        })
        .collect();
    let terminal = on_path("xdg-terminal-exec") || on_path("x-terminal-emulator");
    (openin::detect(&desktop), terminal)
}

impl Controller {
    /// The apps found, looked for now if no look has finished yet (a
    /// command such as F4 needs the answer straight away).
    fn openin_found(&mut self) -> &[Found] {
        if self.openin.found.is_none() {
            let (found, terminal) = scan();
            self.openin.found = Some(found);
            self.openin.system_terminal = terminal;
        }
        self.openin.found.as_deref().unwrap_or_default()
    }

    /// Starts a background look for the installed apps; Preferences is
    /// rebuilt with them when it ends (P14-T65: it was done on the main
    /// thread while the window first opened).
    fn openin_scan_later(&mut self) {
        if self.openin.scanning || self.openin.found.is_some() {
            return;
        }
        self.openin.scanning = true;
        let generation = self.openin.generation;
        std::thread::spawn(move || {
            let (found, terminal) = scan();
            glib::MainContext::default().invoke(move || {
                later(move |c| {
                    c.openin.scanning = false;
                    // A command may have looked in the meantime (either
                    // answer is current); a rescan since makes this stale.
                    if c.openin.found.is_none() && c.openin.generation == generation {
                        c.openin.found = Some(found);
                        c.openin.system_terminal = terminal;
                    }
                    c.mark(dirty::PREFS);
                })
            });
        });
    }

    /// Looks for installed apps again (Preferences opens, an app was added).
    pub fn openin_rescan(&mut self) {
        self.openin.found = None;
        self.openin.generation = self.openin.generation.wrapping_add(1);
        self.mark(dirty::PREFS);
    }

    /// The command that opens `folder` in the chosen app for `role`.
    fn openin_command(&mut self, role: Role, folder: &Path) -> Option<(Vec<String>, String)> {
        let s = settings::get();
        let (key, command_key) = match role {
            Role::Terminal => ("open-in-terminal", "open-in-terminal-command"),
            Role::Editor => ("open-in-editor", "open-in-editor-command"),
        };
        let chosen = s.string(key).to_string();
        if chosen == "custom" {
            let words = openin::custom_command(&s.string(command_key), folder)?;
            return Some((words, gettext("your command")));
        }
        let found: Vec<Found> = self
            .openin_found()
            .iter()
            .filter(|f| f.known.role == role)
            .cloned()
            .collect();
        if let Some(f) = found.iter().find(|f| f.known.id == chosen) {
            return Some((openin::command(f, folder), f.label.clone()));
        }
        // Nothing chosen: the system's terminal (it opens in the working
        // folder, which `launch` sets), else the first one found.
        if role == Role::Terminal && chosen.is_empty() {
            for program in ["xdg-terminal-exec", "x-terminal-emulator"] {
                if on_path(program) {
                    return Some((vec![program.to_string()], gettext("the terminal")));
                }
            }
        }
        let first = found.first()?;
        Some((openin::command(first, folder), first.label.clone()))
    }

    fn launch(&mut self, argv: Vec<String>, folder: &Path, label: &str) {
        let launcher = gio::SubprocessLauncher::new(gio::SubprocessFlags::NONE);
        launcher.set_cwd(folder);
        let args: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
        match launcher.spawn(&args) {
            Ok(_) => {
                self.openin.last = Some((argv, folder.display().to_string()));
                self.emit(Event::Toast(
                    format!("{} {label}", gettext("Opened in")),
                    false,
                ));
            }
            Err(error) => self.emit(Event::Toast(
                format!("{} {label}: {error}", gettext("Could not start")),
                false,
            )),
        }
    }

    fn openin_target(&self, path: &str) -> Option<PathBuf> {
        if path.is_empty() {
            self.current().and_then(|f| f.path())
        } else {
            Some(PathBuf::from(path))
        }
    }

    /// F4 / Shift+F4 and the menus: `path` empty means the current folder.
    pub fn open_in(&mut self, role: Role, path: &str) {
        let Some(folder) = self.openin_target(path) else {
            return;
        };
        match self.openin_command(role, &folder) {
            Some((argv, label)) => self.launch(argv, &folder, &label),
            None => self.emit(Event::Toast(
                match role {
                    Role::Terminal => {
                        gettext("No terminal found. Choose one in Preferences › General.")
                    }
                    Role::Editor => {
                        gettext("No editor found. Choose one in Preferences › General.")
                    }
                },
                false,
            )),
        }
    }

    /// The path bar: "code .", "zed src", "terminal". True if it was a command.
    pub fn path_command(&mut self, text: &str) -> bool {
        let Some(here) = self.current().and_then(|f| f.path()) else {
            return false;
        };
        match openin::path_command(text, &here) {
            Some(PathCommand::Terminal(folder)) => {
                self.open_in(Role::Terminal, &folder.display().to_string());
                true
            }
            Some(PathCommand::App(known, folder)) => {
                let found = self
                    .openin_found()
                    .iter()
                    .find(|f| f.known.id == known.id)
                    .cloned();
                match found {
                    Some(f) => self.launch(openin::command(&f, &folder), &folder, &f.label),
                    None => self.emit(Event::Toast(
                        format!("{} {}", known.name, gettext("is not installed")),
                        false,
                    )),
                }
                true
            }
            None => false,
        }
    }

    pub fn openin_json(&mut self) -> Value {
        // Until the background look ends the lists are empty, and
        // "scanning" says why; the preferences are rebuilt when it ends.
        self.openin_scan_later();
        let found: Vec<Found> = self.openin.found.clone().unwrap_or_default();
        let list = |role: Role| -> Vec<Value> {
            found
                .iter()
                .filter(|f| f.known.role == role)
                .map(|f| json!({ "id": f.known.id, "label": f.label }))
                .collect()
        };
        let s = settings::get();
        json!({
            "terminals": list(Role::Terminal),
            "editors": list(Role::Editor),
            "terminal": s.string("open-in-terminal").as_str(),
            "editor": s.string("open-in-editor").as_str(),
            "terminalCommand": s.string("open-in-terminal-command").as_str(),
            "editorCommand": s.string("open-in-editor-command").as_str(),
            "systemTerminal": self.openin.system_terminal,
            "scanning": self.openin.found.is_none(),
        })
    }

    #[cfg(feature = "e2e")]
    pub fn openin_test_json(&mut self) -> Value {
        let mut out = self.openin_json();
        out["last"] = match &self.openin.last {
            Some((argv, cwd)) => json!({ "argv": argv, "cwd": cwd }),
            None => Value::Null,
        };
        out
    }
}
