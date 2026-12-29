// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! steward-cloud: Steward's OneDrive daemon (ADR 0017).
//!
//! - One worker thread per account runs the sync engine: a pass when
//!   something changes locally (GIO file monitors), when the app asks, and
//!   every minute for OneDrive's changes.
//! - D-Bus `io.github.m_umair_khan_dev.steward.Cloud1` at
//!   `/io/github/m_umair_khan_dev/steward/Cloud`: accounts, sign-in, states,
//!   pause, sharing, versions, previews, search, activity, Shared with me,
//!   SharePoint libraries, browsing.
//! - Pauses on metered networks and on battery when the settings say so.
//!
//! Security: the session bus is the user's own (sandboxed apps cannot reach
//! this name unless granted). Every path given over D-Bus must lie inside an
//! account's sync folder and is checked with the same rules as the engine;
//! nothing is ever written outside the sync folders, Steward's own data and
//! the Downloads folder (a version the user asked to download). Sync folder
//! locations are checked before they are used. Tokens never leave the
//! keyring and this process.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gio::prelude::*;
use serde_json::{Value, json};

use steward_cloud::auth::Tokens;
use steward_cloud::client::{Client, Error};
use steward_cloud::config::{self, Account, Config, Kind, Mode, Settings};
use steward_cloud::engine::{self, Engine, Status};
use steward_cloud::graph::DriveItem;
use steward_cloud::store::Store;
use steward_cloud::{secrets, signin};
use steward_core::ops::sync::{self as ops_sync, SyncRoot};

const BUS_NAME: &str = "io.github.m_umair_khan_dev.steward.Cloud";
const OBJECT_PATH: &str = "/io/github/m_umair_khan_dev/steward/Cloud";
const IFACE: &str = "io.github.m_umair_khan_dev.steward.Cloud1";
const ERROR: &str = "io.github.m_umair_khan_dev.steward.Cloud1.Error";
/// `paused_until` while a new account waits for the user to finish setup.
const SETUP_PENDING: i64 = i64::MAX;
/// The usual folders folder backup can move into OneDrive.
const BACKUP_FOLDERS: [glib::UserDirectory; 3] = [
    glib::UserDirectory::Desktop,
    glib::UserDirectory::Documents,
    glib::UserDirectory::Pictures,
];

const INTERFACE: &str = r#"
<node>
  <interface name="io.github.m_umair_khan_dev.steward.Cloud1">
    <method name="Accounts"><arg type="s" name="json" direction="out"/></method>
    <method name="States">
      <arg type="as" name="paths" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <method name="StartSignIn">
      <arg type="s" name="hint" direction="in"/><arg type="s" name="url" direction="out"/>
    </method>
    <method name="StartOwnSignIn">
      <arg type="s" name="client_id" direction="in"/><arg type="s" name="tenant" direction="in"/>
      <arg type="s" name="hint" direction="in"/><arg type="s" name="url" direction="out"/>
    </method>
    <method name="CancelSignIn"/>
    <method name="SetAccount">
      <arg type="s" name="id" direction="in"/><arg type="s" name="json" direction="in"/>
    </method>
    <method name="SignOut">
      <arg type="s" name="id" direction="in"/><arg type="b" name="remove_files" direction="in"/>
    </method>
    <method name="Settings"><arg type="s" name="json" direction="out"/></method>
    <method name="SetSettings"><arg type="s" name="json" direction="in"/></method>
    <method name="Pause">
      <arg type="s" name="id" direction="in"/><arg type="u" name="seconds" direction="in"/>
    </method>
    <method name="Resume"><arg type="s" name="id" direction="in"/></method>
    <method name="SyncNow"><arg type="s" name="id" direction="in"/></method>
    <method name="AnswerDeletions">
      <arg type="s" name="id" direction="in"/><arg type="b" name="delete" direction="in"/>
    </method>
    <method name="Folders">
      <arg type="s" name="id" direction="in"/><arg type="s" name="item" direction="in"/>
      <arg type="s" name="json" direction="out"/>
    </method>
    <method name="ShareLink">
      <arg type="s" name="path" direction="in"/><arg type="s" name="kind" direction="in"/>
      <arg type="s" name="scope" direction="in"/><arg type="s" name="expiry" direction="in"/>
      <arg type="s" name="password" direction="in"/><arg type="s" name="url" direction="out"/>
    </method>
    <method name="Invite">
      <arg type="s" name="path" direction="in"/><arg type="as" name="emails" direction="in"/>
      <arg type="s" name="role" direction="in"/><arg type="s" name="message" direction="in"/>
    </method>
    <method name="Permissions">
      <arg type="s" name="path" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <method name="RemovePermission">
      <arg type="s" name="path" direction="in"/><arg type="s" name="id" direction="in"/>
    </method>
    <method name="Versions">
      <arg type="s" name="path" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <method name="RestoreVersion">
      <arg type="s" name="path" direction="in"/><arg type="s" name="id" direction="in"/>
    </method>
    <method name="AnswerClash">
      <arg type="s" name="path" direction="in"/><arg type="b" name="use_mine" direction="in"/>
    </method>
    <method name="ReadOnly">
      <arg type="s" name="path" direction="in"/><arg type="b" name="on" direction="in"/>
    </method>
    <method name="DownloadVersion">
      <arg type="s" name="path" direction="in"/><arg type="s" name="id" direction="in"/>
      <arg type="s" name="saved" direction="out"/>
    </method>
    <method name="WebUrl">
      <arg type="s" name="path" direction="in"/><arg type="s" name="url" direction="out"/>
    </method>
    <method name="Thumbnail">
      <arg type="s" name="path" direction="in"/><arg type="s" name="size" direction="in"/>
      <arg type="s" name="file" direction="out"/>
    </method>
    <method name="Search">
      <arg type="s" name="text" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <method name="Activity">
      <arg type="s" name="id" direction="in"/><arg type="u" name="limit" direction="in"/>
      <arg type="s" name="json" direction="out"/>
    </method>
    <method name="SharedWithMe">
      <arg type="s" name="id" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <method name="AddShortcut">
      <arg type="s" name="id" direction="in"/><arg type="s" name="drive" direction="in"/>
      <arg type="s" name="item" direction="in"/><arg type="s" name="name" direction="in"/>
    </method>
    <method name="Libraries">
      <arg type="s" name="id" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <method name="AddLibrary">
      <arg type="s" name="id" direction="in"/><arg type="s" name="drive" direction="in"/>
      <arg type="s" name="name" direction="in"/><arg type="s" name="new_id" direction="out"/>
    </method>
    <method name="Browse">
      <arg type="s" name="id" direction="in"/><arg type="s" name="item" direction="in"/>
      <arg type="s" name="json" direction="out"/>
    </method>
    <method name="OpenOnline">
      <arg type="s" name="id" direction="in"/><arg type="s" name="item" direction="in"/>
      <arg type="s" name="file" direction="out"/>
    </method>
    <method name="Pin">
      <arg type="as" name="paths" direction="in"/><arg type="s" name="state" direction="in"/>
    </method>
    <method name="FreeUpSpace">
      <arg type="u" name="days" direction="in"/><arg type="s" name="json" direction="out"/>
    </method>
    <signal name="AccountsChanged"/>
    <signal name="Leaving"/>
    <signal name="StateChanged"><arg type="s" name="id"/></signal>
    <signal name="SignInFinished"><arg type="s" name="id"/><arg type="s" name="error"/></signal>
  </interface>
</node>"#;

enum Cmd {
    Wake,
    Reload(Box<Account>, Box<Settings>),
    Stop,
}

/// What the main thread keeps about a running account.
struct Worker {
    tx: Sender<Cmd>,
    status: Arc<Status>,
    client: Arc<Mutex<Option<Arc<Client>>>>,
    thread: std::thread::JoinHandle<()>,
}

struct Daemon {
    config: Config,
    workers: HashMap<String, Worker>,
    connection: Option<gio::DBusConnection>,
    /// Read connections to each account's state database.
    stores: HashMap<String, Store>,
    monitors: HashMap<String, Vec<gio::FileMonitor>>,
    settle: HashMap<String, glib::SourceId>,
    metered: Arc<AtomicBool>,
    on_battery: Arc<AtomicBool>,
    signin_cancel: Option<Arc<AtomicBool>>,
    /// Workers told to stop, until the account's next one has waited for them.
    stopping: HashMap<String, std::thread::JoinHandle<()>>,
    /// Notifications already shown, so a state is announced once.
    announced: HashMap<String, String>,
}

thread_local! {
    static DAEMON: RefCell<Option<Daemon>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Daemon) -> R) -> Option<R> {
    DAEMON.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn now() -> i64 {
    ops_sync::now()
}

/// How often OneDrive is asked for changes.
fn poll_every() -> Duration {
    if cfg!(feature = "e2e")
        && let Some(secs) = std::env::var("STEWARD_CLOUD_POLL_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
    {
        return Duration::from_secs(secs);
    }
    Duration::from_secs(60)
}

fn home() -> PathBuf {
    glib::home_dir()
}

// --- checks ----------------------------------------------------------------------------------

/// Whether a folder may be a sync folder: absolute and plain (no `..`),
/// inside Home but not Home itself, not in a hidden top-level folder
/// (`~/.ssh`, `~/.config`), not a link, and neither inside nor around
/// another account's folder.
fn check_root(root: &Path, others: &[PathBuf]) -> Result<(), String> {
    let home = home();
    if !root.is_absolute()
        || root
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err("choose a full folder path".into());
    }
    let Ok(rel) = root.strip_prefix(&home) else {
        return Err("the folder must be inside your Home folder".into());
    };
    let Some(first) = rel.components().next() else {
        return Err("your Home folder itself cannot be the OneDrive folder".into());
    };
    if first.as_os_str().to_string_lossy().starts_with('.') {
        return Err("hidden folders cannot hold OneDrive".into());
    }
    // No link anywhere on the way (from Home down).
    let mut walk = home.clone();
    for part in rel.components() {
        walk.push(part);
        match walk.symlink_metadata() {
            Ok(m) if m.file_type().is_symlink() => {
                return Err("the folder path goes through a link".into());
            }
            Ok(m) if !m.is_dir() => return Err("a file is in the way".into()),
            _ => {}
        }
    }
    for other in others {
        if root.starts_with(other) || other.starts_with(root) {
            return Err("another account's folder is inside it, or it is inside one".into());
        }
    }
    Ok(())
}

/// A relative path from a caller: plain parts only.
fn check_relative(rel: &str) -> Result<String, String> {
    let trimmed = rel.trim_matches('/');
    if Path::new(trimmed)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        Ok(trimmed.to_string())
    } else {
        Err("not a folder inside OneDrive".into())
    }
}

// --- the main thread -------------------------------------------------------------------------

impl Daemon {
    fn save(&self) {
        if let Err(e) = self.config.save() {
            steward_core::log_warn!("could not save the settings: {e}");
        }
    }

    fn store(&mut self, id: &str) -> Option<&Store> {
        if !self.stores.contains_key(id) {
            let store = Store::open(&Store::path_for(id)).ok()?;
            self.stores.insert(id.to_string(), store);
        }
        self.stores.get(id)
    }

    fn client(&self, id: &str) -> Result<Arc<Client>, String> {
        // A library signs in with its account's token.
        let owner = self
            .config
            .account(id)
            .and_then(|a| a.parent.clone())
            .unwrap_or_else(|| id.to_string());
        let worker = self.workers.get(id).or_else(|| self.workers.get(&owner));
        if let Some(c) = worker.and_then(|w| w.client.lock().ok().and_then(|c| c.clone())) {
            return Ok(c);
        }
        let account = self.config.account(id).ok_or("no such account")?;
        let registration = registration_of(account).map_err(|e| e.to_string())?;
        make_client(&owner, &registration)
            .map(Arc::new)
            .map_err(|e| e.to_string())
    }

    /// The account, client and state record for a path inside a sync folder.
    fn locate(
        &mut self,
        path: &str,
    ) -> Result<
        (
            Account,
            Arc<Client>,
            Option<steward_cloud::store::Record>,
            String,
        ),
        String,
    > {
        let (account, rel) = self
            .config
            .locate(Path::new(path))
            .map(|(a, r)| (a.clone(), r))
            .ok_or("not inside a OneDrive folder")?;
        let rel = check_relative(&rel)?;
        let client = self.client(&account.id)?;
        let record = self.store(&account.id).and_then(|s| s.by_path(&rel));
        Ok((account, client, record, rel))
    }

    fn item_for(&mut self, path: &str) -> Result<(Account, Arc<Client>, String), String> {
        let (account, client, record, _) = self.locate(path)?;
        let record = record.ok_or("not in OneDrive yet")?;
        Ok((account, client, record.id))
    }

    fn start_worker(&mut self, account: &Account) {
        if self.workers.contains_key(&account.id) {
            return;
        }
        let (tx, rx) = channel();
        let status = Arc::new(Status::default());
        if let Ok(mut o) = status.online_only.lock() {
            *o = account.online_only.clone();
        }
        let client = Arc::new(Mutex::new(None));
        let shared = WorkerEnv {
            tx: tx.clone(),
            status: status.clone(),
            client: client.clone(),
            metered: self.metered.clone(),
            on_battery: self.on_battery.clone(),
        };
        let account_copy = account.clone();
        let settings = self.config.settings.clone();
        let name = format!("cloud-{}", account.id.chars().take(8).collect::<String>());
        let last = self.stopping.remove(&account.id);
        let thread = std::thread::Builder::new().name(name).spawn(move || {
            // Never two at once on one folder: the last one finishes the
            // step it is in first.
            if let Some(last) = last {
                let _ = last.join();
            }
            worker(account_copy, settings, rx, shared)
        });
        let Ok(thread) = thread else {
            steward_core::log_warn!("could not start a worker");
            return;
        };
        self.workers.insert(
            account.id.clone(),
            Worker {
                tx,
                status,
                client,
                thread,
            },
        );
        self.watch(&account.id);
    }

    fn stop_worker(&mut self, id: &str) {
        if let Some(w) = self.workers.remove(id) {
            // In this order: see `worker`.
            let _ = w.tx.send(Cmd::Stop);
            w.status.cancel.store(true, Ordering::SeqCst);
            self.stopping.insert(id.to_string(), w.thread);
        }
        self.monitors.remove(id);
        if let Some(source) = self.settle.remove(id) {
            source.remove();
        }
    }

    fn wake(&self, id: &str) {
        if let Some(w) = self.workers.get(id) {
            let _ = w.tx.send(Cmd::Wake);
        }
    }

    fn reload(&mut self) {
        for account in self.config.accounts.clone() {
            if let Some(w) = self.workers.get(&account.id) {
                let _ = w.tx.send(Cmd::Reload(
                    Box::new(account.clone()),
                    Box::new(self.config.settings.clone()),
                ));
            }
        }
    }

    /// Watches every folder of an account's sync folder; a change wakes the
    /// worker after a short pause (a burst of changes is one pass).
    fn watch(&mut self, id: &str) {
        let Some(account) = self.config.account(id).cloned() else {
            return;
        };
        if account.mode == Mode::Browse || account.paused_until == Some(SETUP_PENDING) {
            return;
        }
        let mut monitors = Vec::new();
        // On demand, the engine's files live in the private folder.
        let mut stack = vec![config::local_dir(&account)];
        while let Some(dir) = stack.pop() {
            if monitors.len() >= 8192 {
                break; // past that, the minute's pass catches changes
            }
            let Ok(monitor) = gio::File::for_path(&dir)
                .monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
            else {
                continue;
            };
            let account_id = id.to_string();
            monitor.connect_changed(move |_, file, _, _| {
                let name = file
                    .basename()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if ops_sync::is_part(&name) {
                    return;
                }
                let account_id = account_id.clone();
                glib::idle_add_local_once(move || {
                    with(|d| d.changed(&account_id));
                });
            });
            monitors.push(monitor);
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    if entry.file_type().is_ok_and(|t| t.is_dir()) {
                        stack.push(entry.path());
                    }
                }
            }
        }
        self.monitors.insert(id.to_string(), monitors);
    }

    fn changed(&mut self, id: &str) {
        if let Some(source) = self.settle.remove(id) {
            source.remove();
        }
        let account_id = id.to_string();
        let source = glib::timeout_add_local_once(Duration::from_secs(2), move || {
            with(|d| {
                d.settle.remove(&account_id);
                d.wake(&account_id);
                // New folders get watched too.
                d.watch(&account_id);
            });
        });
        self.settle.insert(id.to_string(), source);
    }

    fn emit(&self, signal: &str, args: Option<glib::Variant>) {
        if let Some(c) = &self.connection {
            let _ = c.emit_signal(None, OBJECT_PATH, IFACE, signal, args.as_ref());
        }
    }

    /// A desktop notification, once per account and state.
    fn notify(&mut self, id: &str, key: &str, summary: &str, body: &str) {
        if self.announced.get(id).map(String::as_str) == Some(key) {
            return;
        }
        self.announced.insert(id.to_string(), key.to_string());
        let Some(c) = &self.connection else { return };
        let hints = glib::VariantDict::new(None);
        hints.insert_value("desktop-entry", &steward_core::APP_ID.to_variant());
        let args = (
            "Steward",
            0u32,
            steward_core::APP_ID,
            summary,
            body,
            Vec::<String>::new(),
            hints.end(),
            -1i32,
        )
            .to_variant();
        c.call(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
            "Notify",
            Some(&args),
            None,
            gio::DBusCallFlags::NONE,
            -1,
            gio::Cancellable::NONE,
            |_| {},
        );
    }

    fn state_changed(&mut self, id: &str) {
        self.emit("StateChanged", Some((id,).to_variant()));
        let Some(status) = self.workers.get(id).map(|w| w.status.snapshot()) else {
            return;
        };
        let name = self
            .config
            .account(id)
            .map(|a| a.name.clone())
            .unwrap_or_default();
        match status.state.as_str() {
            "signin" => self.notify(id, "signin", &name, "Sign in again to keep syncing."),
            "confirm" => {
                let (cloud, here) = status.held_deletions;
                let body = format!(
                    "{} deleted in OneDrive, {} deleted here. Open Steward to choose what happens.",
                    cloud, here
                );
                self.notify(id, "confirm", &name, &body);
            }
            "error" => self.notify(
                id,
                &format!("error:{}", status.message),
                &name,
                &status.message,
            ),
            _ if !status.in_use.is_empty() => {
                let body = format!(
                    "“{}” is in use by someone else. Your changes will be sent once it is free. To work on it together, choose View Online in Steward.",
                    status.in_use[0]
                );
                self.notify(
                    id,
                    &format!("in-use:{}", status.in_use.join("|")),
                    &name,
                    &body,
                );
            }
            _ if !status.clashes.is_empty() => {
                let body = format!(
                    "Someone else changed “{}” too. Your version is in its Version History; open Steward to use it instead.",
                    status.clashes[0]
                );
                self.notify(
                    id,
                    &format!("clash:{}", status.clashes.join("|")),
                    &name,
                    &body,
                );
            }
            _ if status.quota_total > 0 && status.quota_used * 100 / status.quota_total >= 95 => {
                self.notify(id, "quota", &name, "OneDrive is almost full.")
            }
            _ if !status.problems.is_empty() => {
                let body = format!("{} items could not sync.", status.problems.len());
                self.notify(
                    id,
                    &format!("problems:{}", status.problems.len()),
                    &name,
                    &body,
                );
            }
            _ => {
                self.announced.remove(id);
            }
        }
    }

    fn accounts_json(&self) -> String {
        let list: Vec<Value> = self
            .config
            .accounts
            .iter()
            .map(|a| {
                let status = self
                    .workers
                    .get(&a.id)
                    .map(|w| w.status.snapshot())
                    .unwrap_or_default();
                json!({
                    "id": a.id, "kind": a.kind, "name": a.name, "email": a.email, "ownApp": a.client_id.is_some(),
                    "root": a.root, "mode": a.mode, "selected": a.selected,
                    "parent": a.parent, "backupFolders": a.backup_folders,
                    "setupPending": a.paused_until == Some(SETUP_PENDING),
                    "pausedUntil": a.paused_until.filter(|t| *t != SETUP_PENDING),
                    "status": status,
                })
            })
            .collect();
        // available: a sign-in is possible (always: the user can bring an
        // app registration); builtIn: the build carries its own.
        let built_in = signin::client_id().is_some();
        json!({ "accounts": list, "available": true, "builtIn": built_in }).to_string()
    }

    fn states(&mut self, paths: Vec<String>) -> String {
        let mut out = serde_json::Map::new();
        for path in paths {
            let Some((account, rel)) = self
                .config
                .locate(Path::new(&path))
                .map(|(a, r)| (a.clone(), r))
            else {
                continue;
            };
            let status = self
                .workers
                .get(&account.id)
                .map(|w| w.status.snapshot())
                .unwrap_or_default();
            let state = if rel.is_empty() {
                match status.state.as_str() {
                    "" | "idle" => "available".to_string(),
                    other => other.to_string(),
                }
            } else if status.current.iter().any(|c| c == &rel) {
                "syncing".to_string()
            } else {
                match self.store(&account.id).and_then(|s| s.by_path(&rel)) {
                    Some(r) if r.problem.is_some() => "error".to_string(),
                    Some(r) => {
                        let base = match r.pin.as_str() {
                            "online" => "online",
                            "pinned" => "pinned",
                            _ => "available",
                        };
                        if r.shared {
                            format!("{base},shared")
                        } else {
                            base.to_string()
                        }
                    }
                    None if config::excluded(&self.config.settings, &account, &rel) => {
                        "excluded".to_string()
                    }
                    None => "pending".to_string(),
                }
            };
            out.insert(path, Value::String(state));
        }
        Value::Object(out).to_string()
    }

    fn set_account(&mut self, id: &str, json: &str) -> Result<(), String> {
        let change: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let others: Vec<PathBuf> = self
            .config
            .accounts
            .iter()
            .filter(|a| a.id != id && a.mode != Mode::Browse)
            .map(|a| a.root.clone())
            .collect();
        let account = self.config.account(id).cloned().ok_or("no such account")?;
        let pending = account.paused_until == Some(SETUP_PENDING);
        let mut next = account.clone();
        if let Some(mode) = change.get("mode") {
            next.mode = serde_json::from_value(mode.clone()).map_err(|e| e.to_string())?;
        }
        if let Some(root) = change.get("root").and_then(Value::as_str) {
            let root = PathBuf::from(root);
            if root != account.root && !pending {
                return Err("the folder can only be chosen when the account is added".into());
            }
            next.root = root;
        }
        if next.mode != Mode::Browse {
            check_root(&next.root, &others)?;
        }
        if let Some(selected) = change.get("selected").and_then(Value::as_array) {
            let mut list = Vec::new();
            for s in selected {
                list.push(check_relative(s.as_str().unwrap_or_default())?);
            }
            list.retain(|s| !s.is_empty());
            // Chosen again (or everything is): back on this computer too.
            next.online_only
                .retain(|f| !list.is_empty() && !list.contains(f));
            next.selected = list;
        }
        if change.get("finishSetup").and_then(Value::as_bool) == Some(true) && pending {
            next.paused_until = None;
            if next.mode != Mode::Browse {
                SyncRoot::new(next.root.clone())
                    .ensure_root()
                    .map_err(|e| e.to_string())?;
            }
        }
        // Folder backup: move Desktop, Documents and Pictures in, or back.
        if let Some(backup) = change.get("backupFolders").and_then(Value::as_bool)
            && backup != account.backup_folders
        {
            if next.mode == Mode::Browse || next.paused_until == Some(SETUP_PENDING) {
                return Err("finish setting up the account first".into());
            }
            if backup {
                backup_folders(&next.root, true)?;
                next.online_only.clear();
            } else {
                // Their copies stay in OneDrive: known to the worker before
                // the folders leave, so it never takes them as deleted.
                for (_, name) in usual_folders() {
                    if !next.online_only.contains(&name) {
                        next.online_only.push(name);
                    }
                }
                self.online_only(id, &next.online_only);
                let moved = backup_folders(&next.root, false);
                // Those that did not move go on syncing.
                let sync = &next.root;
                next.online_only.retain(|n| !sync.join(n).exists());
                if let Err(e) = moved {
                    self.online_only(id, &next.online_only);
                    if let Some(a) = self.config.account_mut(id) {
                        a.online_only = next.online_only;
                    }
                    self.save();
                    return Err(e);
                }
            }
            next.backup_folders = backup;
        }
        self.online_only(id, &next.online_only);
        if next.selected != account.selected || next.online_only.len() < account.online_only.len() {
            // Newly chosen folders come with a full listing.
            if let Some(store) = self.store(id) {
                let _ = store.set_meta("delta", None);
            }
            if let Some(w) = self.workers.get(id) {
                w.status.relist.store(true, Ordering::SeqCst);
            }
        }
        let restart = next.mode != account.mode || next.root != account.root;
        if let Some(a) = self.config.account_mut(id) {
            *a = next.clone();
        }
        self.save();
        if restart || pending {
            self.stop_worker(id);
            if next.paused_until != Some(SETUP_PENDING) {
                self.start_worker(&next);
            }
        } else {
            self.reload();
            self.wake(id);
        }
        self.emit("AccountsChanged", None);
        Ok(())
    }

    fn online_only(&self, id: &str, folders: &[String]) {
        if let Some(w) = self.workers.get(id)
            && let Ok(mut o) = w.status.online_only.lock()
        {
            *o = folders.to_vec();
        }
    }

    /// Unlocks the documents an account keeps locked, within a few seconds:
    /// nobody is to stay locked out by a computer that is switched off.
    /// Stops these accounts' workers and waits a little for them to end,
    /// so none locks a document again after `unlock_documents` (E15-26).
    fn stop_workers(&mut self, ids: &[String]) {
        for id in ids {
            self.stop_worker(id);
        }
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < until
            && ids
                .iter()
                .any(|id| self.stopping.get(id).is_some_and(|t| !t.is_finished()))
        {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Releases these accounts' locks. Their workers are stopped first.
    fn unlock_documents(&mut self, ids: &[String]) {
        let (done, wait) = channel::<()>();
        let mut any = false;
        for id in ids {
            let Some(drive) = self.config.account(id).map(|a| a.drive_id.clone()) else {
                continue;
            };
            let path = Store::path_for(id);
            let locked = self.store(id).is_some_and(|s| !s.metas("lock:").is_empty());
            let Some(client) = locked.then(|| self.client(id).ok()).flatten() else {
                continue;
            };
            any = true;
            let done = done.clone();
            std::thread::spawn(move || {
                if let Ok(store) = Store::open(&path) {
                    steward_cloud::engine::unlock_all(&store, &client, &drive);
                }
                drop(done);
            });
        }
        drop(done);
        if any {
            let _ = wait.recv_timeout(Duration::from_secs(8));
        }
    }

    fn sign_out(&mut self, id: &str, remove_files: bool) -> Result<(), String> {
        let account = self.config.account(id).cloned().ok_or("no such account")?;
        // Its libraries go with it.
        let ids: Vec<String> = self
            .config
            .accounts
            .iter()
            .filter(|a| a.id == id || a.parent.as_deref() == Some(id))
            .map(|a| a.id.clone())
            .collect();
        self.stop_workers(&ids);
        self.unlock_documents(&ids);
        for each in &ids {
            let a = self.config.account(each).cloned();
            self.stop_worker(each);
            self.stores.remove(each);
            if let Some(a) = a {
                if a.backup_folders {
                    let _ = backup_folders(&a.root, false);
                }
                if remove_files && a.mode != Mode::Browse && a.root.exists() {
                    // To the Trash, never away for good.
                    let root = SyncRoot::new(a.root.parent().unwrap_or(&home()).to_path_buf());
                    root.trash_item(&a.root).map_err(|e| e.to_string())?;
                }
            }
            let db = Store::path_for(each);
            for suffix in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{suffix}", db.display())); // E2-13 allow: the account's own state database
            }
        }
        if account.parent.is_none() {
            secrets::delete(id)?;
        }
        self.config.accounts.retain(|a| !ids.contains(&a.id));
        self.save();
        if self.config.accounts.is_empty() {
            start_at_login(false);
        }
        self.emit("AccountsChanged", None);
        Ok(())
    }
}

/// Starts the daemon at login while an account exists (installed builds:
/// the systemd user unit), so files sync without the window open.
fn start_at_login(on: bool) {
    if !Path::new("/usr/lib/systemd/user/steward-cloud.service").exists() {
        return;
    }
    let verb = if on { "enable" } else { "disable" };
    let _ = std::process::Command::new("systemctl")
        .args(["--user", "--quiet", verb, "steward-cloud.service"])
        .status();
}

/// Desktop, Documents and Pictures: where they are and their names.
fn usual_folders() -> Vec<(PathBuf, String)> {
    BACKUP_FOLDERS
        .into_iter()
        .filter_map(glib::user_special_dir)
        .filter(|folder| *folder != home())
        .filter_map(|folder| {
            let name = folder.file_name()?.to_string_lossy().into_owned();
            Some((folder, name))
        })
        .collect()
}

/// Moves the usual folders into the sync folder (or back), each through
/// `ops::sync`; stops at the first problem, saying which folder.
fn backup_folders(root: &Path, on: bool) -> Result<(), String> {
    let sync = SyncRoot::new(root.to_path_buf());
    for (folder, name) in usual_folders() {
        let result = if on {
            if folder
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink())
            {
                continue; // already backed up
            }
            sync.back_up_folder(&folder, &name).map(|_| ())
        } else {
            if !folder
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink())
            {
                continue;
            }
            sync.stop_backing_up(&folder, &name)
        };
        result.map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

// --- workers ---------------------------------------------------------------------------------

struct WorkerEnv {
    tx: Sender<Cmd>,
    status: Arc<Status>,
    client: Arc<Mutex<Option<Arc<Client>>>>,
    metered: Arc<AtomicBool>,
    on_battery: Arc<AtomicBool>,
}

/// The app registration an account signs in with: its own (checked again),
/// or the build's.
fn registration_of(account: &Account) -> Result<signin::Registration, Error> {
    match &account.client_id {
        Some(id) => signin::Registration::own(id, account.tenant.as_deref().unwrap_or_default())
            .map_err(Error::SignIn),
        None => signin::Registration::built_in().ok_or_else(|| {
            Error::SignIn("this build has no app registration: sign in again with your own".into())
        }),
    }
}

fn make_client(owner: &str, registration: &signin::Registration) -> Result<Client, Error> {
    let client_id = registration.client_id.clone();
    let refresh = secrets::load(owner)
        .map_err(Error::SignIn)?
        .ok_or_else(|| Error::SignIn("signed out".into()))?;
    let tokens = Tokens {
        access: String::new(),
        refresh: Some(refresh),
        expires_at: 0,
    };
    let owner_id = owner.to_string();
    let on_refresh = Box::new(move |rotated: &str| {
        if let Err(e) = secrets::store(&owner_id, "Steward: OneDrive", rotated) {
            steward_core::log_warn!("could not keep the new sign-in: {e}");
        }
    });
    Ok(Client::new(client_id, tokens, on_refresh, now).with_tenant(registration.tenant.as_deref()))
}

fn tell_main(id: &str) {
    let id = id.to_string();
    glib::MainContext::default().invoke(move || {
        with(|d| d.state_changed(&id));
    });
}

fn worker(mut account: Account, mut settings: Settings, rx: Receiver<Cmd>, env: WorkerEnv) {
    let owner = account.parent.clone().unwrap_or_else(|| account.id.clone());
    let mut engine: Option<Engine> = None;
    // On demand: the FUSE view, unmounted when dropped.
    let mut view: Option<fuser::BackgroundSession> = None;
    let mut wait = poll_every();
    let mut failures = 0u32;
    let mut waiting: Option<Cmd> = None;
    loop {
        // Every message first: a wake-up must not start a pass while a pause
        // or a stop is behind it. Those send their message before they set
        // `cancel`, so either the message is seen here or `cancel` is set
        // after this line and ends the pass.
        env.status.cancel.store(false, Ordering::SeqCst);
        while let Some(cmd) = waiting.take().or_else(|| rx.try_recv().ok()) {
            match cmd {
                Cmd::Wake => {}
                Cmd::Reload(a, s) => {
                    account = *a;
                    settings = *s;
                    if let Some(e) = engine.as_mut() {
                        e.account = account.clone();
                        e.settings = settings.clone();
                    }
                    // Limits live in the client: build it again.
                    if engine.as_ref().is_some_and(|e| {
                        e.client.upload_limit != settings.upload_limit
                            || e.client.download_limit != settings.download_limit
                    }) {
                        engine = None;
                    }
                }
                Cmd::Stop => {
                    drop(view.take());
                    return;
                }
            }
        }
        // Paused?
        let paused = if account.paused_until.is_some_and(|t| t > now()) {
            Some("paused")
        } else if settings.pause_on_metered && env.metered.load(Ordering::SeqCst) {
            Some("on a metered connection")
        } else if settings.pause_on_battery && env.on_battery.load(Ordering::SeqCst) {
            Some("on battery")
        } else {
            None
        };
        if let Some(reason) = paused {
            env.status.set(|s| {
                s.state = "paused".into();
                s.message = reason.into();
            });
            tell_main(&account.id);
        } else if account.mode == Mode::Browse {
            env.status.set(|s| {
                s.state = "idle".into();
                s.message.clear();
            });
        } else {
            if engine.is_none() {
                match registration_of(&account)
                    .and_then(|r| make_client(&owner, &r))
                    .and_then(|mut c| {
                        c.upload_limit = settings.upload_limit;
                        c.download_limit = settings.download_limit;
                        let client = Arc::new(c);
                        let store = Store::open(&Store::path_for(&account.id))
                            .map_err(|e| Error::Network(e.to_string()))?;
                        Ok((client, store))
                    }) {
                    Ok((client, store)) => {
                        if let Ok(mut slot) = env.client.lock() {
                            *slot = Some(client.clone());
                        }
                        if account.mode == Mode::OnDemand && view.is_none() {
                            match mount_view(&account, client.clone(), &env.tx) {
                                Ok(session) => view = Some(session),
                                Err(message) => {
                                    env.status.set(|s| {
                                        s.state = "error".into();
                                        s.message = message;
                                    });
                                    tell_main(&account.id);
                                }
                            }
                        }
                        engine = Some(Engine::new(
                            account.clone(),
                            settings.clone(),
                            client,
                            store,
                            env.status.clone(),
                        ));
                    }
                    Err(e) => {
                        // Only a refused sign-in is answered by signing in.
                        let state = match e {
                            Error::SignIn(_) => "signin",
                            _ => "error",
                        };
                        env.status.set(|s| {
                            s.state = state.into();
                            s.message = e.to_string();
                        });
                        tell_main(&account.id);
                    }
                }
            }
            if let Some(engine) = engine.as_mut() {
                env.status.set(|s| s.state = "syncing".into());
                tell_main(&account.id);
                match engine.run_once() {
                    Ok(summary) => {
                        failures = 0;
                        wait = if summary.again {
                            Duration::from_millis(500)
                        } else {
                            poll_every()
                        };
                        env.status.set(|s| s.message.clear());
                    }
                    Err(Error::SignIn(message)) => {
                        env.status.set(|s| {
                            s.state = "signin".into();
                            s.message = message;
                        });
                        wait = Duration::from_secs(3600);
                    }
                    Err(Error::Cancelled) => wait = poll_every(),
                    Err(Error::Network(message)) if message.contains("sync folder") => {
                        env.status.set(|s| {
                            s.state = "error".into();
                            s.message = message;
                        });
                        wait = poll_every();
                    }
                    Err(e) => {
                        failures += 1;
                        env.status.set(|s| {
                            s.state = "offline".into();
                            s.message = e.to_string();
                        });
                        // Back off: 1, 2, 4 … minutes, at most 15.
                        wait = Duration::from_secs(60 * (1u64 << failures.min(4)).min(15));
                    }
                }
                tell_main(&account.id);
            }
        }
        match rx.recv_timeout(wait) {
            Ok(cmd) => waiting = Some(cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => waiting = Some(Cmd::Stop),
        }
    }
}

/// Mounts the on-demand view of an account at its folder.
fn mount_view(
    account: &Account,
    client: Arc<Client>,
    tx: &Sender<Cmd>,
) -> Result<fuser::BackgroundSession, String> {
    if !steward_cloud::ondemand::available() {
        return Err(
            "on-demand files need FUSE (fuse3), which this installation does not have".into(),
        );
    }
    let store = Store::open(&Store::path_for(&account.id)).map_err(|e| e.to_string())?;
    let backing = config::local_dir(account);
    SyncRoot::new(backing.clone())
        .ensure_root()
        .map_err(|e| e.to_string())?;
    let tx = Mutex::new(tx.clone());
    let wake = Box::new(move || {
        if let Ok(t) = tx.lock() {
            let _ = t.send(Cmd::Wake);
        }
    });
    let view =
        steward_cloud::ondemand::View::new(store, client, account.drive_id.clone(), backing, wake);
    steward_cloud::ondemand::mount(view, &account.root).map_err(|e| e.to_string())
}

// --- sign-in ---------------------------------------------------------------------------------

/// Signs in with a registration: the build's (StartSignIn) or the user's
/// own (StartOwnSignIn, checked by Registration::own).
fn start_sign_in(registration: signin::Registration, hint: &str) -> Result<String, String> {
    let pending = signin::start(&registration, (!hint.is_empty()).then_some(hint))
        .map_err(|e| e.to_string())?;
    let url = pending.url.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    with(|d| {
        if let Some(old) = d.signin_cancel.replace(cancel.clone()) {
            old.store(true, Ordering::SeqCst);
        }
    });
    let flag = cancel.clone();
    std::thread::spawn(move || {
        let result = pending
            .finish(&|| flag.load(Ordering::SeqCst), now)
            .map_err(|e| e.to_string())
            .and_then(|tokens| new_account(&registration, tokens));
        glib::MainContext::default().invoke(move || {
            with(|d| d.signed_in(result));
        });
    });
    if let Err(e) = signin::open_browser(&url) {
        steward_core::log_warn!("could not open the browser: {e}");
    }
    Ok(url)
}

/// After sign-in: who it is, which drive, and the account record (setup
/// still to be finished by the user).
fn new_account(registration: &signin::Registration, tokens: Tokens) -> Result<Account, String> {
    let refresh = tokens
        .refresh
        .clone()
        .ok_or("Microsoft did not allow staying signed in")?;
    let client = Client::new(
        registration.client_id.clone(),
        tokens,
        Box::new(|_| {}),
        now,
    )
    .with_tenant(registration.tenant.as_deref());
    // Remember the user's own registration; the build's is implied.
    let own = signin::Registration::built_in().as_ref() != Some(registration);
    let me = client.me().map_err(|e| e.to_string())?;
    let drive = client.my_drive().map_err(|e| e.to_string())?;
    let id = me["id"].as_str().ok_or("no account id")?.to_string();
    let email = me["mail"]
        .as_str()
        .or(me["userPrincipalName"].as_str())
        .unwrap_or_default()
        .to_string();
    let personal = drive["driveType"].as_str() == Some("personal");
    let organisation = if personal {
        None
    } else {
        client
            .get("/organization?$select=displayName")
            .ok()
            .and_then(|v| v["value"][0]["displayName"].as_str().map(str::to_string))
            .or_else(|| email.split('@').nth(1).map(str::to_string))
    };
    let name = match &organisation {
        Some(org) => format!("OneDrive - {org}"),
        None => "OneDrive - Personal".to_string(),
    };
    // The token goes to the keyring at once; nothing else keeps it.
    secrets::store(&id, &format!("Steward: {name}"), &refresh)?;
    Ok(Account {
        id,
        kind: if personal {
            Kind::Personal
        } else {
            Kind::Business
        },
        name,
        email,
        drive_id: drive["id"].as_str().unwrap_or_default().to_string(),
        root: PathBuf::new(),
        mode: Mode::FullSync,
        selected: Vec::new(),
        parent: None,
        backup_folders: false,
        online_only: Vec::new(),
        paused_until: Some(SETUP_PENDING),
        client_id: own.then(|| registration.client_id.clone()),
        tenant: if own {
            registration.tenant.clone()
        } else {
            None
        },
    })
}

impl Daemon {
    fn signed_in(&mut self, result: Result<Account, String>) {
        self.signin_cancel = None;
        match result {
            Ok(mut account) => {
                let id = account.id.clone();
                if let Some(existing) = self.config.account_mut(&id) {
                    // Signed in again (perhaps with another registration):
                    // keep the setup, restart the worker.
                    existing.client_id = account.client_id.clone();
                    existing.tenant = account.tenant.clone();
                    self.save();
                    self.stop_worker(&id);
                    if let Some(a) = self.config.account(&id).cloned()
                        && a.paused_until != Some(SETUP_PENDING)
                    {
                        self.start_worker(&a);
                    }
                } else {
                    let taken: Vec<PathBuf> = self
                        .config
                        .accounts
                        .iter()
                        .map(|a| a.root.clone())
                        .collect();
                    let org = account
                        .name
                        .strip_prefix("OneDrive - ")
                        .filter(|o| *o != "Personal")
                        .map(str::to_string);
                    account.root = config::default_root(&home(), org.as_deref(), &|p| {
                        p.exists() || taken.iter().any(|t| t == p)
                    });
                    self.config.accounts.push(account);
                    self.save();
                    start_at_login(true);
                }
                self.emit("AccountsChanged", None);
                self.emit("SignInFinished", Some((id, String::new()).to_variant()));
            }
            Err(error) => self.emit("SignInFinished", Some((String::new(), error).to_variant())),
        }
    }
}

// --- D-Bus -----------------------------------------------------------------------------------

/// Runs network work off the main loop and answers when it is done.
fn reply_async<F>(invocation: gio::DBusMethodInvocation, work: F)
where
    F: FnOnce() -> Result<glib::Variant, String> + Send + 'static,
{
    glib::MainContext::default().spawn_local(async move {
        match gio::spawn_blocking(work).await {
            Ok(Ok(value)) => invocation.return_value(Some(&value)),
            Ok(Err(message)) => invocation.return_dbus_error(ERROR, &message),
            Err(_) => invocation.return_dbus_error(ERROR, "the request failed"),
        }
    });
}

fn answer(invocation: gio::DBusMethodInvocation, result: Result<Option<glib::Variant>, String>) {
    match result {
        Ok(value) => invocation.return_value(value.as_ref()),
        Err(message) => invocation.return_dbus_error(ERROR, &message),
    }
}

fn text(v: Value) -> glib::Variant {
    (v.to_string(),).to_variant()
}

fn items_json(items: &[DriveItem]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|i| {
                json!({
                    "id": i.id, "name": i.name, "folder": i.is_folder() || i.remote_item.is_some(),
                    "size": i.size, "modified": i.last_modified_date_time, "webUrl": i.web_url,
                    "remote": i.remote_item,
                })
            })
            .collect(),
    )
}

/// Whether an id from a caller can go into a Graph address as one path
/// part: OneDrive ids are letters, digits and `!-_.`; nothing that could
/// climb (`..`, `/`) or start a query reaches Graph with the user's token.
fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "!-_.".contains(c))
}

/// A file name that is safe to write, or an error.
fn safe(name: &str) -> Result<&str, String> {
    if engine::safe_name(name) {
        Ok(name)
    } else {
        Err("OneDrive sent a name that is not safe to use".into())
    }
}

/// A free name in `dir` for `name` with a tag: `Report (version 3).docx`.
fn free_name(dir: &Path, name: &str, tag: &str) -> String {
    steward_cloud::reconcile::conflict_name(name, tag, &|n| dir.join(n).symlink_metadata().is_ok())
}

/// Downloads an item into `dir` (Steward's cache or Downloads) through
/// `ops::sync`, never over an existing file.
fn download_into(
    client: &Client,
    drive: &str,
    item: &str,
    dir: PathBuf,
    name: &str,
    version: Option<&str>,
) -> Result<PathBuf, String> {
    let sync = SyncRoot::new(dir.clone());
    sync.ensure_root().map_err(|e| e.to_string())?;
    let target = dir.join(name);
    let mut part = sync.begin(&target).map_err(|e| e.to_string())?;
    let result = match version {
        Some(v) => client.download_version(drive, item, v, &mut part),
        None => client.download(drive, item, None, &mut part, &|| false),
    };
    if let Err(e) = result {
        sync.discard(part);
        return Err(e.to_string());
    }
    sync.finish(part, &target, None, None)
        .map_err(|e| e.to_string())?;
    Ok(target)
}

fn handle(method: &str, params: &glib::Variant, invocation: gio::DBusMethodInvocation) {
    let s = |i: usize| params.child_value(i).get::<String>().unwrap_or_default();
    match method {
        "Accounts" => {
            let json = with(|d| d.accounts_json()).unwrap_or_default();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        "States" => {
            let paths: Vec<String> = params.child_value(0).get().unwrap_or_default();
            let json = with(|d| d.states(paths)).unwrap_or_default();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        "StartSignIn" => answer(
            invocation,
            signin::Registration::built_in()
                .ok_or_else(|| "this build has no app registration: use your own".to_string())
                .and_then(|r| start_sign_in(r, &s(0)))
                .map(|url| Some((url,).to_variant())),
        ),
        "StartOwnSignIn" => answer(
            invocation,
            signin::Registration::own(&s(0), &s(1))
                .and_then(|r| start_sign_in(r, &s(2)))
                .map(|url| Some((url,).to_variant())),
        ),
        "CancelSignIn" => {
            with(|d| {
                if let Some(c) = d.signin_cancel.take() {
                    c.store(true, Ordering::SeqCst);
                }
            });
            invocation.return_value(None);
        }
        "SetAccount" => {
            let r = with(|d| d.set_account(&s(0), &s(1))).unwrap_or(Err("not ready".into()));
            answer(invocation, r.map(|_| None));
        }
        "SignOut" => {
            let remove: bool = params.child_value(1).get().unwrap_or(false);
            let r = with(|d| d.sign_out(&s(0), remove)).unwrap_or(Err("not ready".into()));
            answer(invocation, r.map(|_| None));
        }
        "Settings" => {
            let json = with(|d| serde_json::to_string(&d.config.settings).unwrap_or_default())
                .unwrap_or_default();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        "SetSettings" => {
            let r = serde_json::from_str::<Settings>(&s(0))
                .map_err(|e| e.to_string())
                .map(|mut settings| {
                    // Sensible bounds: no limit is 0; a limit is at least 16 KB/s.
                    for limit in [&mut settings.upload_limit, &mut settings.download_limit] {
                        if *limit > 0 {
                            *limit = (*limit).max(16);
                        }
                    }
                    settings
                        .exclude
                        .retain(|p| !p.trim().is_empty() && !p.contains('/'));
                    with(|d| {
                        d.config.settings = settings;
                        d.save();
                        d.reload();
                        for id in d.workers.keys().cloned().collect::<Vec<_>>() {
                            d.wake(&id);
                        }
                        d.emit("AccountsChanged", None);
                    });
                    None
                });
            answer(invocation, r);
        }
        "Pause" | "Resume" => {
            let id = s(0);
            let seconds: u32 = if method == "Pause" {
                params.child_value(1).get().unwrap_or(0)
            } else {
                0
            };
            with(|d| {
                let until = (method == "Pause").then(|| now() + i64::from(seconds.max(60)));
                for a in d.config.accounts.iter_mut() {
                    if (id.is_empty() || a.id == id) && a.paused_until != Some(SETUP_PENDING) {
                        a.paused_until = until;
                    }
                }
                d.save();
                d.reload();
                for w in d.workers.values() {
                    if method == "Pause" {
                        w.status.cancel.store(true, Ordering::SeqCst);
                    }
                    let _ = w.tx.send(Cmd::Wake);
                }
                d.emit("AccountsChanged", None);
            });
            invocation.return_value(None);
        }
        "SyncNow" => {
            let id = s(0);
            with(|d| {
                let ids: Vec<String> = d
                    .workers
                    .keys()
                    .filter(|k| id.is_empty() || **k == id)
                    .cloned()
                    .collect();
                for each in ids {
                    d.wake(&each);
                }
            });
            invocation.return_value(None);
        }
        "AnswerDeletions" => {
            let id = s(0);
            let delete: bool = params.child_value(1).get().unwrap_or(false);
            with(|d| {
                if let Some(w) = d.workers.get(&id) {
                    w.status.answer_deletions(delete);
                    let _ = w.tx.send(Cmd::Wake);
                }
            });
            invocation.return_value(None);
        }
        "Folders" | "Browse" => {
            let id = s(0);
            let item = s(1);
            if !item.is_empty() && !plain_id(&item) {
                return invocation.return_dbus_error(ERROR, "not a OneDrive item");
            }
            let found = with(|d| {
                d.client(&id)
                    .map(|c| (c, d.config.account(&id).map(|a| a.drive_id.clone())))
            });
            match found {
                Some(Ok((client, Some(drive)))) => {
                    let folders_only = method == "Folders";
                    reply_async(invocation, move || {
                        let parent = if item.is_empty() {
                            client
                                .get(&format!("/drives/{drive}/root"))
                                .map_err(|e| e.to_string())?["id"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string()
                        } else {
                            item
                        };
                        let mut children = client
                            .children(&drive, &parent)
                            .map_err(|e| e.to_string())?;
                        if folders_only {
                            children.retain(DriveItem::is_folder);
                        }
                        Ok(text(items_json(&children)))
                    });
                }
                Some(Err(e)) => invocation.return_dbus_error(ERROR, &e),
                _ => invocation.return_dbus_error(ERROR, "no such account"),
            }
        }
        "OpenOnline" => {
            let id = s(0);
            let item = s(1);
            let found = with(|d| {
                d.client(&id)
                    .map(|c| (c, d.config.account(&id).map(|a| a.drive_id.clone())))
            });
            match found {
                Some(Ok((client, Some(own_drive)))) => reply_async(invocation, move || {
                    // A shared item lives in its owner's drive: "drive/item".
                    let (drive, item) = match item.split_once('/') {
                        Some((d, i)) => (d.to_string(), i.to_string()),
                        None => (own_drive, item),
                    };
                    if !plain_id(&drive) || !plain_id(&item) {
                        return Err("not a OneDrive item".into());
                    }
                    let info = client
                        .get(&format!("/drives/{drive}/items/{item}"))
                        .map_err(|e| e.to_string())?;
                    let name = safe(info["name"].as_str().unwrap_or_default())?.to_string();
                    let dir = glib::user_cache_dir()
                        .join("steward")
                        .join("cloud-open")
                        .join(
                            item.chars()
                                .filter(char::is_ascii_alphanumeric)
                                .collect::<String>(),
                        );
                    let _ = std::fs::remove_dir_all(&dir); // E2-13 allow: Steward's own cache of opened files
                    let path = download_into(&client, &drive, &item, dir, &name, None)?;
                    Ok((path.to_string_lossy().into_owned(),).to_variant())
                }),
                Some(Err(e)) => invocation.return_dbus_error(ERROR, &e),
                _ => invocation.return_dbus_error(ERROR, "no such account"),
            }
        }
        // Both sides changed a file: put this computer's version back on top
        // (OneDrive's is then the earlier one), or leave it as it is.
        "AnswerClash" => {
            let path = s(0);
            let mine: bool = params.child_value(1).get().unwrap_or(false);
            let found = with(|d| {
                let (account, client, item) = d.item_for(&path)?;
                let key = format!("clash:{item}");
                let version = d.store(&account.id).and_then(|s| s.meta(&key));
                Ok((account, client, item, version.ok_or("already answered")?))
            });
            let (account, client, item, version) =
                match found.unwrap_or(Err::<_, String>("not ready".into())) {
                    Ok(v) => v,
                    Err(e) => return invocation.return_dbus_error(ERROR, &e),
                };
            reply_async(invocation, move || {
                if mine {
                    client
                        .restore_version(&account.drive_id, &item, &version)
                        .map_err(|e| e.to_string())?;
                }
                glib::MainContext::default().invoke(move || {
                    with(|d| {
                        if let Some(store) = d.store(&account.id) {
                            let _ = store.set_meta(&format!("clash:{item}"), None);
                        }
                        d.wake(&account.id);
                    });
                });
                Ok(().to_variant())
            });
        }
        // A document opened while offline: nobody can be kept from changing
        // it, so it is read-only until OneDrive is reached again.
        "ReadOnly" => {
            let path = s(0);
            let on: bool = params.child_value(1).get().unwrap_or(false);
            let result = with(|d| {
                let (account, rel) = d
                    .config
                    .locate(Path::new(&path))
                    .map(|(a, r)| (a.clone(), r))
                    .ok_or("not inside a OneDrive folder")?;
                let rel = check_relative(&rel)?;
                let root = SyncRoot::new(config::local_dir(&account));
                let store = d.store(&account.id).ok_or("no such account")?;
                let key = format!("readonly:{rel}");
                // One the user made read-only is not made writable later.
                let abs = root.resolve(&rel).map_err(|e| e.to_string())?;
                let writable = abs.metadata().is_ok_and(|m| !m.permissions().readonly());
                if on && !writable || !on && store.meta(&key).is_none() {
                    return Ok(None);
                }
                if on {
                    let _ = store.set_meta(&key, Some("1"));
                }
                root.set_read_only(&abs, on).map_err(|e| e.to_string())?;
                if !on {
                    let _ = store.set_meta(&key, None);
                }
                Ok(None)
            });
            answer(invocation, result.unwrap_or(Err("not ready".into())));
        }
        "ShareLink" | "Invite" | "Permissions" | "RemovePermission" | "Versions"
        | "RestoreVersion" | "DownloadVersion" | "WebUrl" | "Thumbnail" => {
            let path = s(0);
            let found = with(|d| d.item_for(&path)).unwrap_or(Err("not ready".into()));
            let (account, client, item) = match found {
                Ok(v) => v,
                Err(e) => return invocation.return_dbus_error(ERROR, &e),
            };
            let drive = account.drive_id.clone();
            let method = method.to_string();
            let p = params.clone();
            // Permission and version ids go into Graph addresses too.
            if matches!(
                method.as_str(),
                "RemovePermission" | "RestoreVersion" | "DownloadVersion"
            ) && !plain_id(&s(1))
            {
                return invocation.return_dbus_error(ERROR, "not a OneDrive id");
            }
            reply_async(invocation, move || {
                let s = |i: usize| p.child_value(i).get::<String>().unwrap_or_default();
                let e = |e: Error| e.to_string();
                match method.as_str() {
                    "ShareLink" => {
                        let kind = if s(1) == "edit" { "edit" } else { "view" };
                        let scope = if s(2) == "organization" {
                            "organization"
                        } else {
                            "anonymous"
                        };
                        let expiry = Some(s(3)).filter(|x| !x.is_empty());
                        let password = Some(s(4)).filter(|x| !x.is_empty());
                        let url = client
                            .create_link(
                                &drive,
                                &item,
                                kind,
                                scope,
                                expiry.as_deref(),
                                password.as_deref(),
                            )
                            .map_err(e)?;
                        Ok((url,).to_variant())
                    }
                    "Invite" => {
                        let emails: Vec<String> = p.child_value(1).get().unwrap_or_default();
                        if emails.is_empty()
                            || emails
                                .iter()
                                .any(|m| !m.contains('@') || m.contains(char::is_whitespace))
                        {
                            return Err("enter email addresses".into());
                        }
                        let role = if s(2) == "write" { "write" } else { "read" };
                        client
                            .invite(&drive, &item, &emails, role, &s(3))
                            .map_err(e)?;
                        Ok(().to_variant())
                    }
                    "Permissions" => Ok(text(client.permissions(&drive, &item).map_err(e)?)),
                    "RemovePermission" => {
                        client.remove_permission(&drive, &item, &s(1)).map_err(e)?;
                        Ok(().to_variant())
                    }
                    "Versions" => Ok(text(client.versions(&drive, &item).map_err(e)?)),
                    "RestoreVersion" => {
                        client.restore_version(&drive, &item, &s(1)).map_err(e)?;
                        Ok(().to_variant())
                    }
                    "DownloadVersion" => {
                        let name = Path::new(&s(0))
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let dir = glib::user_special_dir(glib::UserDirectory::Downloads)
                            .unwrap_or_else(|| home().join("Downloads"));
                        let version = s(1);
                        let tag = format!(
                            "version {}",
                            version
                                .chars()
                                .filter(|c| c.is_ascii_alphanumeric() || *c == '.')
                                .take(16)
                                .collect::<String>()
                        );
                        let saved = free_name(&dir, safe(&name)?, &tag);
                        let path =
                            download_into(&client, &drive, &item, dir, &saved, Some(&version))?;
                        Ok((path.to_string_lossy().into_owned(),).to_variant())
                    }
                    "WebUrl" => {
                        let info = client
                            .get(&format!("/drives/{drive}/items/{item}?$select=webUrl"))
                            .map_err(e)?;
                        Ok((info["webUrl"].as_str().unwrap_or_default().to_string(),).to_variant())
                    }
                    "Thumbnail" => {
                        let size = match s(1).as_str() {
                            "small" => "small",
                            "large" => "large",
                            _ => "medium",
                        };
                        let bytes = client.thumbnail(&drive, &item, size).map_err(e)?;
                        let dir = glib::user_cache_dir().join("steward").join("cloud-thumbs");
                        let key: String = format!("{drive}-{item}-{size}")
                            .chars()
                            .map(|c| {
                                if c.is_ascii_alphanumeric() || c == '-' {
                                    c
                                } else {
                                    '_'
                                }
                            })
                            .collect();
                        let file = dir.join(format!("{key}.jpg"));
                        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; // E2-13 allow: Steward's own preview cache
                        std::fs::write(&file, bytes).map_err(|e| e.to_string())?; // E2-13 allow: Steward's own preview cache
                        Ok((file.to_string_lossy().into_owned(),).to_variant())
                    }
                    _ => Err("unknown".into()),
                }
            });
        }
        "Search" => {
            let query = s(0);
            let targets: Vec<(Account, Result<Arc<Client>, String>)> = with(|d| {
                d.config
                    .accounts
                    .iter()
                    .filter(|a| a.paused_until != Some(SETUP_PENDING))
                    .map(|a| (a.clone(), d.client(&a.id)))
                    .collect()
            })
            .unwrap_or_default();
            reply_async(invocation, move || {
                let mut out = Vec::new();
                for (account, client) in targets {
                    let Ok(client) = client else { continue };
                    let Ok(items) = client.search(&account.drive_id, &query) else {
                        continue;
                    };
                    for i in items {
                        out.push(json!({
                            "account": account.id, "id": i.id, "name": i.name,
                            "folder": i.is_folder(), "size": i.size, "webUrl": i.web_url,
                            "modified": i.last_modified_date_time,
                        }));
                    }
                }
                Ok(text(Value::Array(out)))
            });
        }
        "Activity" => {
            let id = s(0);
            let limit: u32 = params.child_value(1).get().unwrap_or(20);
            let json = with(|d| {
                let ids: Vec<String> = d.config.accounts.iter().filter(|a| id.is_empty() || a.id == id).map(|a| a.id.clone()).collect();
                let mut all = Vec::new();
                for each in ids {
                    if let Some(store) = d.store(&each) {
                        for a in store.recent(limit.min(500) as usize) {
                            all.push(json!({ "account": each, "at": a.at, "kind": a.kind, "path": a.path, "detail": a.detail }));
                        }
                    }
                }
                all.sort_by(|a, b| b["at"].as_i64().cmp(&a["at"].as_i64()));
                all.truncate(limit as usize);
                Value::Array(all).to_string()
            })
            .unwrap_or_default();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        "SharedWithMe" | "Libraries" => {
            let id = s(0);
            let client = with(|d| d.client(&id)).unwrap_or(Err("not ready".into()));
            let shared = method == "SharedWithMe";
            match client {
                Ok(client) => reply_async(invocation, move || {
                    if shared {
                        let items = client.shared_with_me().map_err(|e| e.to_string())?;
                        return Ok(text(items_json(&items)));
                    }
                    let sites = client.followed_sites().map_err(|e| e.to_string())?;
                    let mut out = Vec::new();
                    for site in sites["value"].as_array().cloned().unwrap_or_default() {
                        let site_id = site["id"].as_str().unwrap_or_default();
                        let Ok(drives) = client.site_drives(site_id) else {
                            continue;
                        };
                        for d in drives["value"].as_array().cloned().unwrap_or_default() {
                            out.push(json!({
                                "site": site["displayName"], "drive": d["id"], "name": d["name"], "webUrl": d["webUrl"],
                            }));
                        }
                    }
                    Ok(text(Value::Array(out)))
                }),
                Err(e) => invocation.return_dbus_error(ERROR, &e),
            }
        }
        "AddShortcut" => {
            let id = s(0);
            let found = with(|d| {
                d.client(&id)
                    .map(|c| (c, d.config.account(&id).map(|a| a.drive_id.clone())))
            });
            match found {
                Some(Ok((client, Some(drive)))) => {
                    let (remote_drive, remote_item, name) = (s(1), s(2), s(3));
                    if !plain_id(&remote_drive) || !plain_id(&remote_item) {
                        return invocation.return_dbus_error(ERROR, "not a OneDrive item");
                    }
                    reply_async(invocation, move || {
                        client
                            .add_shortcut(&drive, &remote_drive, &remote_item, safe(&name)?)
                            .map_err(|e| e.to_string())?;
                        Ok(().to_variant())
                    });
                }
                Some(Err(e)) => invocation.return_dbus_error(ERROR, &e),
                _ => invocation.return_dbus_error(ERROR, "no such account"),
            }
        }
        "AddLibrary" => {
            let (parent, drive, name) = (s(0), s(1), s(2));
            if !plain_id(&drive) {
                return invocation.return_dbus_error(ERROR, "not a SharePoint library");
            }
            let r = with(|d| {
                let account = d
                    .config
                    .account(&parent)
                    .cloned()
                    .ok_or("no such account")?;
                if account.parent.is_some() {
                    return Err("add libraries from the account itself".to_string());
                }
                let id = format!("{parent}:{drive}");
                if d.config.account(&id).is_some() {
                    return Err("this library is already added".into());
                }
                let label: String = name.chars().filter(|c| !matches!(c, '/' | '\0')).collect();
                let org = account
                    .name
                    .strip_prefix("OneDrive - ")
                    .unwrap_or(&account.name)
                    .to_string();
                let taken: Vec<PathBuf> =
                    d.config.accounts.iter().map(|a| a.root.clone()).collect();
                let mut root = home().join(format!("{org} - {label}"));
                let mut n = 2;
                while root.exists() || taken.contains(&root) {
                    root = home().join(format!("{org} - {label} {n}"));
                    n += 1;
                }
                d.config.accounts.push(Account {
                    id: id.clone(),
                    kind: Kind::Library,
                    name: format!("{org} - {label}"),
                    email: account.email.clone(),
                    drive_id: drive.clone(),
                    root,
                    mode: Mode::FullSync,
                    selected: Vec::new(),
                    parent: Some(parent.clone()),
                    backup_folders: false,
                    online_only: Vec::new(),
                    paused_until: Some(SETUP_PENDING),
                    // A library signs in as its account does.
                    client_id: account.client_id.clone(),
                    tenant: account.tenant.clone(),
                });
                d.save();
                d.emit("AccountsChanged", None);
                Ok(id)
            })
            .unwrap_or(Err("not ready".into()));
            answer(invocation, r.map(|id| Some((id,).to_variant())));
        }
        "Pin" => {
            let paths: Vec<String> = params.child_value(0).get().unwrap_or_default();
            let state = s(1);
            let r =
                with(|d| steward_cloud_pin(d, &paths, &state)).unwrap_or(Err("not ready".into()));
            answer(invocation, r.map(|_| None));
        }
        "FreeUpSpace" => {
            let days: u32 = params.child_value(0).get().unwrap_or(30);
            let json = with(|d| {
                let before = now() - i64::from(days.max(1)) * 86_400;
                let mut out = Vec::new();
                for a in d.config.accounts.clone() {
                    if a.mode != Mode::OnDemand {
                        continue;
                    }
                    if let Some(store) = d.store(&a.id) {
                        for r in store.unused_local(before) {
                            out.push(json!({ "path": a.root.join(&r.path), "size": r.size }));
                        }
                    }
                }
                Value::Array(out).to_string()
            })
            .unwrap_or_default();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        _ => invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method),
    }
}

/// Pin, unpin or free paths (on-demand accounts only): the state is
/// recorded and the worker downloads or frees on its next pass.
fn steward_cloud_pin(d: &mut Daemon, paths: &[String], state: &str) -> Result<(), String> {
    let pin = match state {
        "pinned" => "pinned",
        "online" => "online",
        "local" => "local",
        _ => return Err("unknown state".into()),
    };
    let mut woken = Vec::new();
    for path in paths {
        let (account, _, record, rel) = d.locate(path)?;
        if account.mode != Mode::OnDemand {
            return Err("files can be freed only in on-demand mode".into());
        }
        if record.is_none() {
            return Err("not in OneDrive yet".into());
        }
        if let Some(store) = d.store(&account.id) {
            store.set_pin(&rel, pin).map_err(|e| e.to_string())?;
            for child in store.under(&rel) {
                store.set_pin(&child.path, pin).map_err(|e| e.to_string())?;
            }
        }
        woken.push(account.id.clone());
    }
    for id in woken {
        d.wake(&id);
    }
    Ok(())
}

fn register(connection: &gio::DBusConnection) {
    let node = gio::DBusNodeInfo::for_xml(INTERFACE).expect("valid interface XML");
    let interface = node.lookup_interface(IFACE).expect("interface");
    let result = connection
        .register_object(OBJECT_PATH, &interface)
        .method_call(|_, _, _, _, method, params, invocation| handle(method, &params, invocation))
        .build();
    if let Err(error) = result {
        steward_core::log_warn!("could not register {OBJECT_PATH}: {error}");
    }
}

fn watch_power(metered: Arc<AtomicBool>, on_battery: Arc<AtomicBool>) {
    let monitor = gio::NetworkMonitor::default();
    metered.store(monitor.is_network_metered(), Ordering::SeqCst);
    // Going offline, or back online, shows at once.
    monitor.connect_network_available_notify(|_| {
        glib::idle_add_local_once(|| {
            with(|d| {
                for id in d.workers.keys().cloned().collect::<Vec<_>>() {
                    d.wake(&id);
                }
            });
        });
    });
    monitor.connect_network_metered_notify(move |m| {
        metered.store(m.is_network_metered(), Ordering::SeqCst);
        glib::idle_add_local_once(|| {
            with(|d| {
                d.reload();
                for id in d.workers.keys().cloned().collect::<Vec<_>>() {
                    d.wake(&id);
                }
            });
        });
    });
    gio::DBusProxy::for_bus(
        gio::BusType::System,
        gio::DBusProxyFlags::NONE,
        None,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
        gio::Cancellable::NONE,
        move |result| {
            let Ok(proxy) = result else { return };
            let read = |p: &gio::DBusProxy| {
                p.cached_property("OnBattery")
                    .and_then(|v| v.get::<bool>())
                    .unwrap_or(false)
            };
            on_battery.store(read(&proxy), Ordering::SeqCst);
            let flag = on_battery.clone();
            proxy.connect_g_properties_changed(move |p, _, _| {
                flag.store(read(p), Ordering::SeqCst);
                with(|d| {
                    for id in d.workers.keys().cloned().collect::<Vec<_>>() {
                        d.wake(&id);
                    }
                });
            });
        },
    );
}

fn main() -> ExitCode {
    // Same rule as the app (AGENTS.md rule 4): development and test builds
    // only ever run against a fixture home.
    let guard_required =
        steward_core::guard::is_required(cfg!(debug_assertions), cfg!(feature = "e2e"), |name| {
            std::env::var(name).ok()
        });
    if guard_required {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if let Err(error) = steward_core::guard::check(home.as_deref()) {
            eprintln!("steward-cloud: {error}");
            return ExitCode::from(2);
        }
    }
    // The log (P11-T20): ~/.local/state/steward/steward-cloud.log.
    steward_core::log::init("steward-cloud");
    rustix_umask();

    let config = Config::load();
    let metered = Arc::new(AtomicBool::new(false));
    let on_battery = Arc::new(AtomicBool::new(false));
    DAEMON.with(|cell| {
        *cell.borrow_mut() = Some(Daemon {
            config,
            workers: HashMap::new(),
            connection: None,
            stores: HashMap::new(),
            monitors: HashMap::new(),
            settle: HashMap::new(),
            metered: metered.clone(),
            on_battery: on_battery.clone(),
            signin_cancel: None,
            stopping: HashMap::new(),
            announced: HashMap::new(),
        })
    });
    watch_power(metered, on_battery);

    let main_loop = glib::MainLoop::new(None, false);
    let quit = main_loop.clone();
    let _owner = gio::bus_own_name(
        gio::BusType::Session,
        BUS_NAME,
        gio::BusNameOwnerFlags::NONE,
        |connection, _| {
            register(&connection);
            with(|d| {
                d.connection = Some(connection);
                for account in d.config.accounts.clone() {
                    if account.paused_until != Some(SETUP_PENDING) {
                        d.start_worker(&account);
                    }
                }
            });
        },
        |_, _| {},
        move |_, _| {
            steward_core::log_warn!("{BUS_NAME} is taken; leaving");
            quit.quit();
        },
    );
    // Logging out or switching off ends the service with SIGTERM.
    let end = main_loop.clone();
    glib_unix::unix_signal_add_once(15, move || end.quit());
    main_loop.run();
    with(|d| {
        // Said before the name goes, so an open window does not start a
        // new client that would take the documents' locks again.
        d.emit("Leaving", None);
        if let Some(c) = &d.connection {
            let _ = c.flush_sync(gio::Cancellable::NONE);
        }
        let ids: Vec<String> = d.workers.keys().cloned().collect();
        d.stop_workers(&ids);
        d.unlock_documents(&ids);
    });
    ExitCode::SUCCESS
}

/// Group and others get nothing on what the daemon creates: state, caches
/// and the files it downloads from OneDrive (private to the user, as the
/// FUSE folder is). Files the user makes keep the permissions they chose.
fn rustix_umask() {
    let _ = rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A user manager cannot drop capabilities: with any of these the
    /// service fails at start (218/CAPABILITIES) on systemd 261 and is
    /// restarted every 30 s, for ever.
    #[test]
    fn the_user_service_drops_no_capabilities() {
        let unit = include_str!("../../../data/steward-cloud.service");
        for key in [
            "ProtectKernelModules=",
            "ProtectKernelLogs=",
            "ProtectClock=",
            "PrivateDevices=",
            "CapabilityBoundingSet=",
            "AmbientCapabilities=",
        ] {
            assert!(
                !unit.lines().any(|l| l.trim_start().starts_with(key)),
                "{key} in steward-cloud.service"
            );
        }
    }

    #[test]
    fn ids_cannot_reach_other_graph_addresses() {
        assert!(plain_id("ABC123!105"));
        assert!(plain_id("01BYE5RZ6QN3ZWBTUFOFD3GSPGOHDJD36K"));
        for bad in ["", "..", "a/b", "x?y=1", "a b", "../../me", "a#b"] {
            assert!(!plain_id(bad), "{bad}");
        }
    }

    #[test]
    fn relative_paths_cannot_climb_out() {
        assert_eq!(check_relative("/Docs/Taxes/").unwrap(), "Docs/Taxes");
        assert!(check_relative("../.ssh").is_err());
        assert!(check_relative("Docs/../../x").is_err());
    }

    #[test]
    fn sync_folders_must_be_plain_folders_in_home() {
        let home = home();
        assert!(check_root(&home, &[]).is_err());
        assert!(check_root(Path::new("/etc"), &[]).is_err());
        assert!(check_root(&home.join(".ssh/OneDrive"), &[]).is_err());
        assert!(check_root(&home.join("a/../b"), &[]).is_err());
        let one = home.join("OneDrive-test-not-created");
        assert!(check_root(&one, &[]).is_ok());
        assert!(check_root(&one.join("inner"), std::slice::from_ref(&one)).is_err());
    }
}
