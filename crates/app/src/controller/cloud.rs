// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's side of OneDrive (ADR 0017, Phase 12.3–12.7): talks to the
//! `steward-cloud` daemon over D-Bus and publishes what the window shows
//! (sidebar section, file badges, the cloud flyout, dialogs, pages).
//!
//! Privacy: the daemon is started only when an account exists or the user
//! asks to add one; until then nothing contacts Microsoft.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gettextrs::gettext;
use gio::prelude::*;
use serde_json::{Value, json};

use super::{Controller, Event, dirty, later};

const BUS_NAME: &str = "io.github.m_umair_khan_dev.steward.Cloud";
const OBJECT_PATH: &str = "/io/github/m_umair_khan_dev/steward/Cloud";
const IFACE: &str = "io.github.m_umair_khan_dev.steward.Cloud1";

type Pending = Box<dyn FnOnce(&mut Controller)>;

#[derive(Default)]
pub struct CloudState {
    proxy: Option<gio::DBusProxy>,
    starting: bool,
    /// The app started the client itself: calls wait until it owns its name.
    held: bool,
    /// When the app last started the client again after it went away.
    restarted: Option<std::time::Instant>,
    /// The client said it is leaving on purpose (logging out, stopped).
    leaving: bool,
    waiting: Vec<Pending>,
    /// The daemon's Accounts() answer.
    accounts: Value,
    /// Sync folders (from the settings file, readable without the daemon).
    roots: Vec<PathBuf>,
    /// path → state for the items on screen.
    states: HashMap<String, String>,
    signing_in: bool,
    signin_url: String,
    signin_error: String,
    activity: Value,
    shared: Value,
    libraries: Value,
    settings: Value,
    /// Choose folders: (account, parent item) → subfolders.
    folders: HashMap<String, Value>,
    versions: Value,
    permissions: Value,
    link: String,
    /// Online search results for the search overlay.
    results: Value,
    /// The Browse page: account and the folders opened (id, name).
    browse: (String, Vec<(String, String)>),
    browse_items: Value,
    /// Which OneDrive page is open (shared, activity, browse), if any.
    pub page: String,
    /// Files not opened lately, for Free Up Space.
    unused: Value,
    /// The OneDrive client is installed here (not in the snap yet).
    pub supported: bool,
}

fn config_path() -> PathBuf {
    glib::user_config_dir().join("steward").join("cloud.json")
}

/// Sync folders from the daemon's settings file (no daemon needed).
fn read_roots() -> (Vec<PathBuf>, bool) {
    let Some(value) = std::fs::read_to_string(config_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return (Vec::new(), false);
    };
    let accounts = value["accounts"].as_array().cloned().unwrap_or_default();
    let roots = accounts
        .iter()
        .filter(|a| a["mode"].as_str() != Some("browse"))
        .filter_map(|a| a["root"].as_str().map(PathBuf::from))
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    (roots, !accounts.is_empty())
}

/// The message of a D-Bus error, without GDBus's prefix.
fn message(error: &glib::Error) -> String {
    let text = error.message().to_string();
    match text.strip_prefix("GDBus.Error:") {
        Some(rest) => rest
            .split_once(": ")
            .map(|(_, m)| m.to_string())
            .unwrap_or(rest.to_string()),
        None => text,
    }
}

fn parse(v: &glib::Variant) -> Value {
    v.child_value(0)
        .get::<String>()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

/// The daemon binary beside ours (development and tests).
fn daemon_binary() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let beside = me.parent()?.join("steward-cloud");
    beside.exists().then_some(beside)
}

/// Starts the daemon from beside us. A thread collects it when it ends,
/// so a client that died leaves no zombie behind.
fn spawn_daemon(binary: &std::path::Path) -> std::io::Result<()> {
    let mut child = std::process::Command::new(binary).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Whether this installation has the OneDrive client: beside the app
/// (development, the Flatpak, the snap) or installed with D-Bus activation
/// (the .deb). A package without it hides the OneDrive parts of the window.
pub fn client_installed() -> bool {
    // Store screenshots show the window as the snap has it (test builds only).
    if cfg!(feature = "e2e") && std::env::var_os("STEWARD_TEST_NO_CLOUD").is_some() {
        return false;
    }
    daemon_binary().is_some()
        || [glib::user_data_dir()]
            .into_iter()
            .chain(glib::system_data_dirs())
            .any(|d| {
                d.join("dbus-1/services")
                    .join(format!("{BUS_NAME}.service"))
                    .exists()
            })
}

impl Controller {
    pub(super) fn cloud_init(&mut self) {
        self.cloud.supported = client_installed();
        if !self.cloud.supported {
            return;
        }
        let (roots, any) = read_roots();
        self.cloud.roots = roots;
        if any {
            self.cloud_connect();
        }
    }

    /// Whether a path lies in a OneDrive sync folder.
    pub fn in_cloud(&self, path: &Path) -> bool {
        self.cloud.roots.iter().any(|r| path.starts_with(r))
    }

    fn cloud_connect(&mut self) {
        if !self.cloud.supported {
            return;
        }
        if self.cloud.proxy.is_some() || self.cloud.starting {
            return;
        }
        self.cloud.starting = true;
        gio::DBusProxy::for_bus(
            gio::BusType::Session,
            gio::DBusProxyFlags::DO_NOT_LOAD_PROPERTIES,
            None,
            BUS_NAME,
            OBJECT_PATH,
            IFACE,
            gio::Cancellable::NONE,
            |result| {
                later(move |c| match result {
                    Ok(proxy) => c.cloud_ready(proxy),
                    Err(error) => {
                        c.cloud.starting = false;
                        glib::g_warning!("steward", "OneDrive client: {error}");
                    }
                })
            },
        );
    }

    fn cloud_ready(&mut self, proxy: gio::DBusProxy) {
        // No D-Bus activation (development, tests, Flatpak): start it from
        // beside us, and hold calls until it owns its name.
        let spawned = proxy.name_owner().is_none()
            && daemon_binary().is_some_and(|binary| spawn_daemon(&binary).is_ok());
        proxy.connect_local("g-signal", false, |values| {
            let name: String = values.get(2).and_then(|v| v.get().ok()).unwrap_or_default();
            let params: Option<glib::Variant> = values.get(3).and_then(|v| v.get().ok());
            later(move |c| c.cloud_signal(&name, params.as_ref()));
            None
        });
        proxy.connect_notify_local(Some("g-name-owner"), |proxy, _| {
            let up = proxy.name_owner().is_some();
            later(move |c| {
                if up {
                    c.cloud.leaving = false;
                    c.cloud_release();
                } else if !std::mem::take(&mut c.cloud.leaving) {
                    c.cloud_restart();
                }
                c.cloud_reload_accounts();
            });
        });
        self.cloud.proxy = Some(proxy);
        self.cloud.starting = false;
        if spawned {
            self.cloud.held = true;
            // Never wait for ever: after 10 s the calls go and report errors.
            glib::timeout_add_local_once(std::time::Duration::from_secs(10), || {
                later(|c| c.cloud_release());
            });
        } else {
            self.cloud_release();
        }
    }

    /// The client left its name without saying so: it crashed, or it was
    /// still leaving when this window started and found the name taken, so
    /// did not start one.
    /// Without D-Bus activation (development, tests, the Flatpak) nothing
    /// else brings it back, so it is started again from beside us, at most
    /// once every few seconds in case it cannot stay up. It leaves at once
    /// if another took the name meanwhile.
    fn cloud_restart(&mut self) {
        const AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(5);
        if self
            .cloud
            .restarted
            .is_some_and(|at| at.elapsed() < AGAIN_AFTER)
        {
            return;
        }
        let Some(binary) = daemon_binary() else {
            return;
        };
        self.cloud.restarted = Some(std::time::Instant::now());
        match spawn_daemon(&binary) {
            Ok(_) => steward_core::log_info!("the OneDrive client left; started it again"),
            Err(e) => glib::g_warning!("steward", "OneDrive client did not start again: {e}"),
        }
    }

    /// Sends the calls that waited for the client.
    fn cloud_release(&mut self) {
        self.cloud.held = false;
        for pending in std::mem::take(&mut self.cloud.waiting) {
            pending(self);
        }
        self.cloud_reload_accounts();
    }

    /// Calls the daemon; `done` runs with the controller afterwards.
    fn cloud_call(
        &mut self,
        method: &'static str,
        args: Option<glib::Variant>,
        done: impl FnOnce(&mut Controller, Result<glib::Variant, String>) + 'static,
    ) {
        let Some(proxy) = self.cloud.proxy.clone().filter(|_| !self.cloud.held) else {
            self.cloud
                .waiting
                .push(Box::new(move |c| c.cloud_call(method, args, done)));
            self.cloud_connect();
            return;
        };
        proxy.call(
            method,
            args.as_ref(),
            gio::DBusCallFlags::NONE,
            180_000,
            gio::Cancellable::NONE,
            move |result| {
                let result = result.map_err(|e| message(&e));
                later(move |c| done(c, result));
            },
        );
    }

    /// Calls the daemon and shows a failure as a toast.
    fn cloud_do(&mut self, method: &'static str, args: Option<glib::Variant>) {
        self.cloud_call(method, args, |c, r| {
            if let Err(e) = r {
                c.toast(&e);
            }
        });
    }

    fn cloud_signal(&mut self, name: &str, params: Option<&glib::Variant>) {
        match name {
            "AccountsChanged" => self.cloud_reload_accounts(),
            "Leaving" => self.cloud.leaving = true,
            "StateChanged" => {
                self.cloud_reload_accounts();
                self.cloud_refresh_states();
            }
            "SignInFinished" => {
                let (id, error): (String, String) =
                    params.and_then(|p| p.get()).unwrap_or_default();
                self.cloud.signing_in = false;
                self.cloud.signin_error = error.clone();
                if error.is_empty() {
                    self.cloud_reload_accounts();
                    self.dialog_data = json!({ "account": id });
                    self.show_dialog("cloud-account");
                } else {
                    self.mark(dirty::CLOUD);
                }
            }
            _ => {}
        }
    }

    fn cloud_reload_accounts(&mut self) {
        self.cloud_call("Accounts", None, |c, r| {
            if let Ok(v) = r {
                c.cloud.accounts = parse(&v);
                let (roots, _) = read_roots();
                c.cloud.roots = roots;
                c.mark(dirty::CLOUD | dirty::SIDEBAR | dirty::FOLDER);
            }
        });
    }

    /// Asks the states of the items on screen when the folder is in OneDrive.
    pub(super) fn cloud_refresh_states(&mut self) {
        let Some(folder) = self.current().and_then(|f| f.path()) else {
            return;
        };
        if !self.in_cloud(&folder) || self.cloud.proxy.is_none() {
            return;
        }
        let mut paths: Vec<String> = self
            .visible
            .iter()
            .take(2000)
            .filter_map(|e| e.data().file.path())
            .map(|p| p.display().to_string())
            .collect();
        paths.push(folder.display().to_string());
        self.cloud_call("States", Some((paths,).to_variant()), |c, r| {
            if let Ok(v) = r
                && let Value::Object(map) = parse(&v)
            {
                c.cloud.states = map
                    .into_iter()
                    .map(|(k, v)| (k, v.as_str().unwrap_or_default().to_string()))
                    .collect();
                c.mark(dirty::ROWS | dirty::ITEMS | dirty::PREVIEW | dirty::FOLDER);
            }
        });
    }

    /// The state badge for one item (empty outside OneDrive).
    pub fn cloud_state(&self, path: Option<&Path>) -> String {
        path.and_then(|p| self.cloud.states.get(&p.display().to_string()))
            .cloned()
            .unwrap_or_default()
    }

    /// The account whose folder holds the current folder, for the flyout.
    fn cloud_here(&self) -> Value {
        let Some(folder) = self.current().and_then(|f| f.path()) else {
            return Value::Null;
        };
        self.cloud.accounts["accounts"]
            .as_array()
            .and_then(|list| {
                list.iter()
                    .find(|a| {
                        a["root"]
                            .as_str()
                            .is_some_and(|r| !r.is_empty() && folder.starts_with(r))
                    })
                    .cloned()
            })
            .unwrap_or(Value::Null)
    }

    pub fn cloud_json(&self) -> Value {
        json!({
            "supported": self.cloud.supported,
            "available": self.cloud.accounts["available"].as_bool().unwrap_or(true),
            "builtIn": self.cloud.accounts["builtIn"].as_bool().unwrap_or(true),
            "accounts": self.cloud.accounts["accounts"].clone(),
            "here": self.cloud_here(),
            "signingIn": self.cloud.signing_in,
            "signinUrl": self.cloud.signin_url,
            "signinError": self.cloud.signin_error,
            "activity": self.cloud.activity,
            "shared": self.cloud.shared,
            "libraries": self.cloud.libraries,
            "settings": self.cloud.settings,
            "folders": self.cloud.folders,
            "versions": self.cloud.versions,
            "permissions": self.cloud.permissions,
            "link": self.cloud.link,
            "results": self.cloud.results,
            "page": self.cloud.page,
            "browse": {
                "account": self.cloud.browse.0,
                "trail": self.cloud.browse.1.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>(),
                "items": self.cloud.browse_items,
            },
            "unused": self.cloud.unused,
        })
    }

    /// The sidebar's Cloud section.
    pub fn cloud_sidebar_json(&self) -> Value {
        let list = self.cloud.accounts["accounts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Value::Array(
            list.iter()
                .map(|a| {
                    let state = a["status"]["state"].as_str().unwrap_or("idle");
                    let pending = a["setupPending"].as_bool().unwrap_or(false);
                    let tip = if pending {
                        gettext("Finish setting up")
                    } else {
                        cloud_state_text(state, &a["status"])
                    };
                    json!({
                        "id": a["id"], "label": a["name"], "path": a["root"],
                        "kind": a["kind"], "mode": a["mode"], "state": if pending { "setup" } else { state },
                        "tip": tip,
                    })
                })
                .collect(),
        )
    }

    // --- commands ------------------------------------------------------------------------

    pub fn cloud_add(&mut self) {
        if !self.cloud.supported {
            return;
        }
        self.cloud.signing_in = true;
        self.cloud.signin_error.clear();
        self.cloud.signin_url.clear();
        self.dialog_data = json!({ "account": "" });
        self.show_dialog("cloud-account");
        self.cloud_call("StartSignIn", Some(("",).to_variant()), |c, r| {
            match r {
                Ok(v) => c.cloud.signin_url = v.child_value(0).get().unwrap_or_default(),
                // A build without its own registration: ask for the user's.
                Err(e) if e.contains("no app registration") => {
                    c.cloud.signing_in = false;
                    c.cloud_add_own_ask();
                }
                Err(e) => {
                    c.cloud.signing_in = false;
                    c.cloud.signin_error = e;
                }
            }
            c.mark(dirty::CLOUD);
        });
        self.mark(dirty::CLOUD);
    }

    /// The account dialog, asking for the user's own app registration.
    pub fn cloud_add_own_ask(&mut self) {
        if !self.cloud.supported {
            return;
        }
        self.cloud.signing_in = false;
        self.cloud.signin_error.clear();
        self.dialog_data = json!({ "account": "", "own": true });
        self.show_dialog("cloud-account");
        self.mark(dirty::CLOUD);
    }

    /// Signs in with the user's own registration: `{"clientId", "tenant"}`.
    /// The daemon checks both again.
    pub fn cloud_add_own(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let client_id = v["clientId"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        let tenant = v["tenant"].as_str().unwrap_or_default().trim().to_string();
        self.cloud.signing_in = true;
        self.cloud.signin_error.clear();
        self.cloud.signin_url.clear();
        self.dialog_data = json!({ "account": "", "own": true });
        self.cloud_call(
            "StartOwnSignIn",
            Some((client_id, tenant, String::new()).to_variant()),
            |c, r| {
                match r {
                    Ok(v) => c.cloud.signin_url = v.child_value(0).get().unwrap_or_default(),
                    Err(e) => {
                        c.cloud.signing_in = false;
                        c.cloud.signin_error = e;
                    }
                }
                c.mark(dirty::CLOUD);
            },
        );
        self.mark(dirty::CLOUD);
    }

    pub fn cloud_cancel_signin(&mut self) {
        self.cloud.signing_in = false;
        self.cloud_do("CancelSignIn", None);
        self.mark(dirty::CLOUD);
    }

    /// Account setup: `{"id", "root", "mode", "selected", "finishSetup", "backupFolders"}`.
    pub fn cloud_setup(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let id = v["id"].as_str().unwrap_or_default().to_string();
        let finishing = v["finishSetup"].as_bool() == Some(true);
        self.cloud_call(
            "SetAccount",
            Some((id, json.to_string()).to_variant()),
            move |c, r| match r {
                Ok(_) => {
                    if finishing {
                        c.close_dialog();
                        c.toast(&gettext("OneDrive is syncing"));
                    }
                    c.cloud_reload_accounts();
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    pub fn cloud_sign_out(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let id = v["id"].as_str().unwrap_or_default().to_string();
        let remove = v["removeFiles"].as_bool().unwrap_or(false);
        self.cloud_call("SignOut", Some((id, remove).to_variant()), |c, r| match r {
            Ok(_) => {
                c.close_dialog();
                c.toast(&gettext("Signed out of OneDrive"));
                c.cloud_reload_accounts();
            }
            Err(e) => c.toast(&e),
        });
    }

    /// Preferences, on the first page.
    pub fn show_preferences(&mut self) {
        self.dialog_data = json!({});
        self.show_dialog("preferences");
    }

    /// Preferences, open on the Cloud page.
    pub fn cloud_preferences(&mut self) {
        self.dialog_data = json!({ "page": "cloud" });
        self.show_dialog("preferences");
    }

    /// Preferences, open on one of its pages (Try It on the tips that
    /// point at a setting). An unknown page opens the first one.
    pub fn preferences_page(&mut self, page: &str) {
        const PAGES: &[&str] = &[
            "general",
            "appearance",
            "shortcuts",
            "shelf",
            "search",
            "optional",
            "cloud",
            "news",
        ];
        self.dialog_data = if PAGES.contains(&page) {
            json!({ "page": page })
        } else {
            json!({})
        };
        self.show_dialog("preferences");
    }

    /// Preferences, open on the Optional page (Try It on the P13 tips).
    pub fn optional_preferences(&mut self) {
        self.dialog_data = json!({ "page": "optional" });
        self.show_dialog("preferences");
    }

    /// The account dialog for an account still to be set up.
    pub fn cloud_setup_ask(&mut self, id: &str) {
        self.dialog_data = json!({ "account": id });
        self.show_dialog("cloud-account");
    }

    pub fn cloud_sign_out_ask(&mut self, id: &str) {
        let account = self.cloud_account(id);
        self.dialog_data = json!({ "account": account });
        self.show_dialog("cloud-signout");
    }

    fn cloud_account(&self, id: &str) -> Value {
        self.cloud.accounts["accounts"]
            .as_array()
            .and_then(|l| l.iter().find(|a| a["id"].as_str() == Some(id)).cloned())
            .unwrap_or(Value::Null)
    }

    /// "id|seconds" (id empty: every account).
    pub fn cloud_pause(&mut self, param: &str) {
        let (id, secs) = param.split_once('|').unwrap_or((param, "7200"));
        let secs: u32 = secs.parse().unwrap_or(7200);
        self.cloud_do("Pause", Some((id.to_string(), secs).to_variant()));
        self.toast(&gettext("OneDrive paused"));
    }

    pub fn cloud_resume(&mut self, id: &str) {
        self.cloud_do("Resume", Some((id.to_string(),).to_variant()));
    }

    pub fn cloud_sync_now(&mut self, id: &str) {
        self.cloud_do("SyncNow", Some((id.to_string(),).to_variant()));
    }

    /// "id|delete" or "id|restore".
    pub fn cloud_deletions(&mut self, param: &str) {
        let (id, answer) = param.split_once('|').unwrap_or((param, "restore"));
        self.cloud_do(
            "AnswerDeletions",
            Some((id.to_string(), answer == "delete").to_variant()),
        );
        self.close_dialog();
    }

    pub fn cloud_deletions_ask(&mut self, id: &str) {
        self.dialog_data = json!({ "account": self.cloud_account(id) });
        self.show_dialog("cloud-deletions");
    }

    /// Choose folders: "id|item" (item empty: the top level).
    pub fn cloud_folders(&mut self, param: &str) {
        let (id, item) = param.split_once('|').unwrap_or((param, ""));
        let key = format!("{id}|{item}");
        self.cloud_call(
            "Folders",
            Some((id.to_string(), item.to_string()).to_variant()),
            move |c, r| match r {
                Ok(v) => {
                    c.cloud.folders.insert(key, parse(&v));
                    c.mark(dirty::CLOUD);
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    pub fn cloud_folders_ask(&mut self, id: &str) {
        self.dialog_data = json!({ "account": self.cloud_account(id) });
        self.show_dialog("cloud-folders");
        self.cloud_folders(&format!("{id}|"));
    }

    pub fn cloud_settings_load(&mut self) {
        self.cloud_call("Settings", None, |c, r| {
            if let Ok(v) = r {
                c.cloud.settings = parse(&v);
                c.mark(dirty::CLOUD);
            }
        });
    }

    pub fn cloud_settings_set(&mut self, json: &str) {
        self.cloud_call(
            "SetSettings",
            Some((json.to_string(),).to_variant()),
            |c, r| match r {
                Ok(_) => c.cloud_settings_load(),
                Err(e) => c.toast(&e),
            },
        );
    }

    fn selected_or(&self, path: &str) -> String {
        if !path.is_empty() {
            return path.to_string();
        }
        self.selected_paths()
            .first()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }

    pub fn cloud_share_ask(&mut self, path: &str) {
        let path = self.selected_or(path);
        self.cloud.link.clear();
        self.dialog_data = json!({ "path": path, "name": Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()) });
        self.show_dialog("cloud-share");
    }

    /// `{"path", "kind": view|edit, "scope": anonymous|organization, "expiry", "password"}`
    pub fn cloud_share_link(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let args = (s("path"), s("kind"), s("scope"), s("expiry"), s("password")).to_variant();
        self.cloud_call("ShareLink", Some(args), |c, r| match r {
            Ok(v) => {
                let url: String = v.child_value(0).get().unwrap_or_default();
                c.copy_text(&url);
                c.cloud.link = url;
                c.mark(dirty::CLOUD);
                c.toast(&gettext("Link copied"));
            }
            Err(e) => c.toast(&e),
        });
    }

    /// Copy link: a view link for anyone, straight to the clipboard.
    pub fn cloud_copy_link(&mut self, path: &str) {
        let path = self.selected_or(path);
        let json = json!({ "path": path, "kind": "view", "scope": "anonymous" }).to_string();
        self.cloud_share_link(&json);
    }

    /// `{"path", "emails": [...], "role": read|write, "message"}`
    pub fn cloud_invite(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let emails: Vec<String> = v["emails"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let args = (
            v["path"].as_str().unwrap_or_default().to_string(),
            emails,
            v["role"].as_str().unwrap_or("read").to_string(),
            v["message"].as_str().unwrap_or_default().to_string(),
        )
            .to_variant();
        self.cloud_call("Invite", Some(args), |c, r| match r {
            Ok(_) => c.toast(&gettext("Shared")),
            Err(e) => c.toast(&e),
        });
    }

    pub fn cloud_access_ask(&mut self, path: &str) {
        let path = self.selected_or(path);
        self.cloud.permissions = Value::Null;
        self.dialog_data = json!({ "path": path });
        self.show_dialog("cloud-access");
        self.cloud_load_permissions(&path);
    }

    fn cloud_load_permissions(&mut self, path: &str) {
        self.cloud_call(
            "Permissions",
            Some((path.to_string(),).to_variant()),
            |c, r| match r {
                Ok(v) => {
                    c.cloud.permissions = parse(&v);
                    c.mark(dirty::CLOUD);
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// "path|permission id"
    pub fn cloud_access_remove(&mut self, param: &str) {
        let Some((path, id)) = param.rsplit_once('|') else {
            return;
        };
        let path = path.to_string();
        self.cloud_call(
            "RemovePermission",
            Some((path.clone(), id.to_string()).to_variant()),
            move |c, r| match r {
                Ok(_) => c.cloud_load_permissions(&path),
                Err(e) => c.toast(&e),
            },
        );
    }

    pub fn cloud_versions_ask(&mut self, path: &str) {
        let path = self.selected_or(path);
        self.cloud.versions = Value::Null;
        self.dialog_data = json!({ "path": path, "name": Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()) });
        self.show_dialog("cloud-versions");
        self.cloud_call("Versions", Some((path,).to_variant()), |c, r| match r {
            Ok(v) => {
                c.cloud.versions = parse(&v);
                c.mark(dirty::CLOUD);
            }
            Err(e) => c.toast(&e),
        });
    }

    /// "path|version id"
    pub fn cloud_version_restore(&mut self, param: &str) {
        let Some((path, id)) = param.rsplit_once('|') else {
            return;
        };
        self.cloud_call(
            "RestoreVersion",
            Some((path.to_string(), id.to_string()).to_variant()),
            |c, r| match r {
                Ok(_) => {
                    c.close_dialog();
                    c.toast(&gettext("Version restored; it syncs back in a moment"));
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// "path|version id": saved in Downloads.
    pub fn cloud_version_download(&mut self, param: &str) {
        let Some((path, id)) = param.rsplit_once('|') else {
            return;
        };
        self.cloud_call(
            "DownloadVersion",
            Some((path.to_string(), id.to_string()).to_variant()),
            |c, r| match r {
                Ok(v) => {
                    let saved: String = v.child_value(0).get().unwrap_or_default();
                    let name = Path::new(&saved)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    c.toast(&format!("{} {name}", gettext("Saved in Downloads:")));
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// Opens a file with `go`. A OneDrive document opened while offline
    /// cannot be locked for others, so it is made read-only first.
    pub(super) fn launch_file(&mut self, path: Option<PathBuf>, go: impl FnOnce() + 'static) {
        let Some(path) = path.filter(|p| self.offline_document(p)) else {
            return go();
        };
        let path = path.display().to_string();
        self.cloud_call(
            "ReadOnly",
            Some((path.clone(), true).to_variant()),
            move |c, r| {
                if r.is_ok() {
                    c.emit(Event::ToastWithUndo(
                        gettext(
                            "You’re offline, so this opens read-only: others may be changing it.",
                        ),
                        "win.cloud-edit-anyway".into(),
                        path,
                    ));
                }
                go();
            },
        );
    }

    /// An Office document in a OneDrive folder that is offline now.
    fn offline_document(&self, path: &Path) -> bool {
        const DOCUMENTS: &[&str] = &[
            "doc", "docm", "docx", "fodp", "fods", "fodt", "odp", "ods", "odt", "ppt", "pptm",
            "pptx", "rtf", "xls", "xlsb", "xlsm", "xlsx",
        ];
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        DOCUMENTS.contains(&kind.to_lowercase().as_str())
            && self.cloud.settings["lockOpen"].as_bool().unwrap_or(true)
            && self.cloud.accounts["accounts"]
                .as_array()
                .is_some_and(|list| {
                    list.iter().any(|a| {
                        a["status"]["state"] == "offline"
                            && a["root"]
                                .as_str()
                                .is_some_and(|r| !r.is_empty() && path.starts_with(r))
                    })
                })
    }

    /// The document can be changed after all, without a lock.
    pub fn cloud_edit_anyway(&mut self, path: &str) {
        let args = (path.to_string(), false).to_variant();
        self.cloud_call("ReadOnly", Some(args), |c, r| match r {
            Ok(_) => c.toast(&gettext(
                "You can edit it now. If it still says read-only, close it and open it again.",
            )),
            Err(e) => c.toast(&e),
        });
    }

    /// "path|mine" puts this computer's version of a clash on top;
    /// "path|theirs" leaves OneDrive's there. The path is in the account.
    pub fn cloud_clash(&mut self, param: &str) {
        let (path, answer) = param.rsplit_once('|').unwrap_or((param, "theirs"));
        self.cloud_do(
            "AnswerClash",
            Some((path.to_string(), answer == "mine").to_variant()),
        );
    }

    pub fn cloud_view_online(&mut self, path: &str) {
        let path = self.selected_or(path);
        self.cloud_call("WebUrl", Some((path,).to_variant()), |c, r| match r {
            Ok(v) => {
                let url: String = v.child_value(0).get().unwrap_or_default();
                if url.starts_with("https://") {
                    let _ = gio::AppInfo::launch_default_for_uri(&url, gio::AppLaunchContext::NONE);
                }
            }
            Err(e) => c.toast(&e),
        });
    }

    /// `{"paths": [...], "state": pinned|online|local}`
    pub fn cloud_pin(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let mut paths: Vec<String> = v["paths"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if paths.is_empty() {
            paths = self
                .selected_paths()
                .iter()
                .map(|p| p.display().to_string())
                .collect();
        }
        let state = v["state"].as_str().unwrap_or("pinned").to_string();
        let freeing = state == "online";
        self.cloud_call(
            "Pin",
            Some((paths, state).to_variant()),
            move |c, r| match r {
                Ok(_) => {
                    c.toast(&if freeing {
                        gettext("Space is freed in a moment")
                    } else {
                        gettext("Kept on this device")
                    });
                    c.cloud_refresh_states();
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// Opens a OneDrive page: shared, activity or browse ("browse|account").
    pub fn cloud_page(&mut self, param: &str) {
        let (page, id) = param.split_once('|').unwrap_or((param, ""));
        self.close_tool();
        self.cloud.page = page.to_string();
        self.tools.page = format!("cloud-{page}");
        match page {
            "shared" => {
                let id = if id.is_empty() {
                    self.first_account()
                } else {
                    id.to_string()
                };
                self.cloud_call("SharedWithMe", Some((id,).to_variant()), |c, r| match r {
                    Ok(v) => {
                        c.cloud.shared = parse(&v);
                        c.mark(dirty::CLOUD);
                    }
                    Err(e) => c.toast(&e),
                });
            }
            "activity" => self.cloud_load_activity(id, 200),
            "browse" => {
                self.cloud.browse = (id.to_string(), Vec::new());
                self.cloud_browse_load();
            }
            _ => {}
        }
        self.mark(dirty::CLOUD | dirty::TOOLS | dirty::SIDEBAR);
    }

    fn first_account(&self) -> String {
        self.cloud.accounts["accounts"][0]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    pub fn cloud_load_activity(&mut self, id: &str, limit: u32) {
        self.cloud_call(
            "Activity",
            Some((id.to_string(), limit).to_variant()),
            |c, r| {
                if let Ok(v) = r {
                    c.cloud.activity = parse(&v);
                    c.mark(dirty::CLOUD);
                }
            },
        );
    }

    /// Browse page: "id|name" opens a folder; ".." goes up.
    pub fn cloud_browse(&mut self, param: &str) {
        if param == ".." {
            self.cloud.browse.1.pop();
        } else if let Some((id, name)) = param.split_once('|') {
            self.cloud.browse.1.push((id.to_string(), name.to_string()));
        }
        self.cloud_browse_load();
    }

    fn cloud_browse_load(&mut self) {
        let account = self.cloud.browse.0.clone();
        let item = self
            .cloud
            .browse
            .1
            .last()
            .map(|(id, _)| id.clone())
            .unwrap_or_default();
        self.cloud_call(
            "Browse",
            Some((account, item).to_variant()),
            |c, r| match r {
                Ok(v) => {
                    c.cloud.browse_items = parse(&v);
                    c.mark(dirty::CLOUD);
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// Browse page or Shared with me: "account|item" downloads a copy and opens it.
    pub fn cloud_open_online(&mut self, param: &str) {
        let Some((account, item)) = param.split_once('|') else {
            return;
        };
        self.toast(&gettext("Downloading…"));
        self.cloud_call(
            "OpenOnline",
            Some((account.to_string(), item.to_string()).to_variant()),
            |c, r| match r {
                Ok(v) => {
                    let path: String = v.child_value(0).get().unwrap_or_default();
                    let file = gio::File::for_path(&path);
                    let _ = gio::AppInfo::launch_default_for_uri(
                        &file.uri(),
                        gio::AppLaunchContext::NONE,
                    );
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// `{"account", "drive", "item", "name"}`: Add to my OneDrive.
    pub fn cloud_shortcut_add(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let args = (s("account"), s("drive"), s("item"), s("name")).to_variant();
        self.cloud_call("AddShortcut", Some(args), |c, r| match r {
            Ok(_) => c.toast(&gettext("Added to your OneDrive")),
            Err(e) => c.toast(&e),
        });
    }

    pub fn cloud_libraries_ask(&mut self, id: &str) {
        self.cloud.libraries = Value::Null;
        self.dialog_data = json!({ "account": self.cloud_account(id) });
        self.show_dialog("cloud-libraries");
        self.cloud_call(
            "Libraries",
            Some((id.to_string(),).to_variant()),
            |c, r| match r {
                Ok(v) => {
                    c.cloud.libraries = parse(&v);
                    c.mark(dirty::CLOUD);
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// `{"account", "drive", "name"}`
    pub fn cloud_library_add(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        self.cloud_call(
            "AddLibrary",
            Some((s("account"), s("drive"), s("name")).to_variant()),
            |c, r| match r {
                Ok(v) => {
                    let id: String = v.child_value(0).get().unwrap_or_default();
                    c.cloud_reload_accounts();
                    c.dialog_data = json!({ "account": id });
                    c.show_dialog("cloud-account");
                }
                Err(e) => c.toast(&e),
            },
        );
    }

    /// Online search for the search overlay ("In OneDrive").
    pub(super) fn cloud_search(&mut self, text: &str) {
        if self.cloud.roots.is_empty() || text.trim().chars().count() < 3 {
            self.cloud.results = Value::Null;
            return;
        }
        let asked = text.to_string();
        self.cloud_call(
            "Search",
            Some((asked.clone(),).to_variant()),
            move |c, r| {
                if let Ok(v) = r {
                    c.cloud.results = json!({ "query": asked, "items": parse(&v) });
                    c.mark(dirty::CLOUD | dirty::SEARCH);
                }
            },
        );
    }

    /// Free Up Space: OneDrive files not opened in `days`.
    pub(super) fn cloud_load_unused(&mut self, days: u32) {
        if self.cloud.roots.is_empty() {
            return;
        }
        self.cloud_call("FreeUpSpace", Some((days,).to_variant()), |c, r| {
            if let Ok(v) = r {
                c.cloud.unused = parse(&v);
                c.mark(dirty::CLOUD | dirty::TOOLS);
            }
        });
    }

    /// Peek and previews of online-only files: OneDrive's preview image.
    pub(super) fn cloud_thumbnail(
        &mut self,
        path: &Path,
        done: impl FnOnce(&mut Controller, String) + 'static,
    ) {
        self.cloud_call(
            "Thumbnail",
            Some((path.display().to_string(), "large".to_string()).to_variant()),
            move |c, r| {
                if let Ok(v) = r {
                    let file: String = v.child_value(0).get().unwrap_or_default();
                    done(c, file);
                }
            },
        );
    }

    /// Tidy moves files for real; in a OneDrive folder those moves would
    /// sync to OneDrive and every device. There, Steward groups by kind
    /// instead (a view: nothing moves).
    pub(super) fn cloud_refuses_tidy(&mut self, folder: &Path) -> bool {
        if !self.in_cloud(folder) {
            return false;
        }
        self.set_group(steward_core::sort::GroupBy::Kind);
        self.emit(Event::Toast(
            gettext("Tidy is off in OneDrive folders, where its moves would sync everywhere. Grouped by kind instead."),
            false,
        ));
        true
    }
}

impl Controller {
    fn copy_text(&mut self, text: &str) {
        crate::bridge::qobject::clipboard_set(
            &vec!["text/plain;charset=utf-8".into(), "text/plain".into()],
            &vec![text.to_string(), text.to_string()],
        );
    }
}

/// The plain words for an account's state.
pub fn cloud_state_text(state: &str, status: &Value) -> String {
    match state {
        "syncing" => {
            let left = status["total"]
                .as_u64()
                .unwrap_or(0)
                .saturating_sub(status["done"].as_u64().unwrap_or(0));
            if left > 0 {
                format!("{} {left}", gettext("Syncing, items left:"))
            } else {
                gettext("Syncing")
            }
        }
        "paused" => gettext("Paused"),
        "offline" => gettext("Offline; changes will sync later"),
        "signin" => gettext("Signed out: sign in again"),
        "error" => status["message"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| gettext("Needs attention")),
        "confirm" => gettext("Many deletions are waiting for your answer"),
        _ if status["problems"].as_array().is_some_and(|p| !p.is_empty()) => {
            gettext("Some items could not sync")
        }
        _ => gettext("Up to date"),
    }
}
