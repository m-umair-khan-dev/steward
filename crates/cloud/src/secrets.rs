// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Refresh tokens in the GNOME Keyring, through the freedesktop Secret
//! Service over D-Bus (no extra library: GIO speaks D-Bus). Never in a file.
//!
//! The end-to-end tests set `STEWARD_CLOUD_SECRETS_FILE`: tokens then go to
//! that JSON file inside the fixture home, and the real keyring is never
//! touched. That switch exists only in test builds (`e2e` feature): a
//! release build cannot be told to keep tokens in a file.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use glib::variant::{ObjectPath, ToVariant};

const SERVICE: &str = "org.freedesktop.secrets";
const PATH: &str = "/org/freedesktop/secrets";
const SERVICE_IFACE: &str = "org.freedesktop.Secret.Service";
const DEFAULT_COLLECTION: &str = "/org/freedesktop/secrets/aliases/default";
const APP: &str = "io.github.m_umair_khan_dev.steward";

#[cfg(feature = "e2e")]
fn test_file() -> Option<std::path::PathBuf> {
    std::env::var_os("STEWARD_CLOUD_SECRETS_FILE").map(Into::into)
}

#[cfg(not(feature = "e2e"))]
fn test_file() -> Option<std::path::PathBuf> {
    None
}

fn read_test_file(path: &std::path::Path) -> HashMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_test_file(path: &std::path::Path, map: &HashMap<String, String>) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let text = serde_json::to_string(map).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new() // E2-13 allow: test-only token file in the fixture home
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

struct Keyring {
    bus: gio::DBusConnection,
    session: String,
}

fn call(
    bus: &gio::DBusConnection,
    path: &str,
    iface: &str,
    method: &str,
    args: Option<&glib::Variant>,
) -> Result<glib::Variant, String> {
    bus.call_sync(
        Some(SERVICE),
        path,
        iface,
        method,
        args,
        None,
        gio::DBusCallFlags::NONE,
        30_000,
        gio::Cancellable::NONE,
    )
    .map_err(|e| format!("keyring: {e}"))
}

fn object_path(text: &str) -> ObjectPath {
    ObjectPath::try_from(text.to_string()).expect("a valid object path")
}

impl Keyring {
    fn open() -> Result<Self, String> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
            .map_err(|e| format!("no session bus: {e}"))?;
        let reply = call(
            &bus,
            PATH,
            SERVICE_IFACE,
            "OpenSession",
            Some(&("plain", "".to_variant()).to_variant()),
        )?;
        let session: ObjectPath = reply.child_value(1).get().ok_or("keyring: no session")?;
        Ok(Self {
            bus,
            session: session.as_str().to_string(),
        })
    }

    /// Runs a prompt (unlocking the keyring) and waits for it to finish, on
    /// a main context of its own (callers may be worker threads).
    fn prompt(&self, prompt: &str) -> Result<(), String> {
        if prompt == "/" {
            return Ok(());
        }
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let done = std::rc::Rc::new(std::cell::Cell::new(None::<bool>));
                let flag = done.clone();
                #[allow(deprecated)] // subscribe_to_signal needs a newer GLib than 24.04's
                let id = self.bus.signal_subscribe(
                    Some(SERVICE),
                    Some("org.freedesktop.Secret.Prompt"),
                    Some("Completed"),
                    Some(prompt),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |_, _, _, _, _, params| {
                        let dismissed: bool = params.child_value(0).get().unwrap_or(true);
                        flag.set(Some(!dismissed));
                    },
                );
                let sent = call(
                    &self.bus,
                    prompt,
                    "org.freedesktop.Secret.Prompt",
                    "Prompt",
                    Some(&("",).to_variant()),
                );
                let deadline = Instant::now() + Duration::from_secs(120);
                while sent.is_ok() && done.get().is_none() && Instant::now() < deadline {
                    context.iteration(false);
                    std::thread::sleep(Duration::from_millis(20));
                }
                #[allow(deprecated)]
                self.bus.signal_unsubscribe(id);
                sent?;
                match done.get() {
                    Some(true) => Ok(()),
                    Some(false) => Err("the keyring stayed locked".to_string()),
                    None => Err("the keyring did not answer".to_string()),
                }
            })
            .map_err(|e| e.to_string())?
    }

    fn unlock(&self, objects: &[String]) -> Result<(), String> {
        let paths: Vec<ObjectPath> = objects.iter().map(|o| object_path(o)).collect();
        let reply = call(
            &self.bus,
            PATH,
            SERVICE_IFACE,
            "Unlock",
            Some(&(paths,).to_variant()),
        )?;
        let prompt: ObjectPath = reply.child_value(1).get().ok_or("keyring: bad reply")?;
        self.prompt(prompt.as_str())
    }

    fn attributes(account: &str) -> HashMap<String, String> {
        HashMap::from([
            ("application".to_string(), APP.to_string()),
            ("account".to_string(), account.to_string()),
        ])
    }

    fn search(&self, account: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let reply = call(
            &self.bus,
            PATH,
            SERVICE_IFACE,
            "SearchItems",
            Some(&(Self::attributes(account),).to_variant()),
        )?;
        let unlocked: Vec<ObjectPath> = reply.child_value(0).get().unwrap_or_default();
        let locked: Vec<ObjectPath> = reply.child_value(1).get().unwrap_or_default();
        let text = |v: Vec<ObjectPath>| v.iter().map(|p| p.as_str().to_string()).collect();
        Ok((text(unlocked), text(locked)))
    }

    fn store(&self, account: &str, label: &str, secret: &str) -> Result<(), String> {
        self.unlock(&[DEFAULT_COLLECTION.to_string()])?;
        let properties = glib::VariantDict::new(None);
        properties.insert_value("org.freedesktop.Secret.Item.Label", &label.to_variant());
        properties.insert_value(
            "org.freedesktop.Secret.Item.Attributes",
            &Self::attributes(account).to_variant(),
        );
        let value = (
            object_path(&self.session),
            Vec::<u8>::new(),
            secret.as_bytes().to_vec(),
            "text/plain".to_string(),
        );
        let args = (properties.end(), value, true).to_variant();
        let reply = call(
            &self.bus,
            DEFAULT_COLLECTION,
            "org.freedesktop.Secret.Collection",
            "CreateItem",
            Some(&args),
        )?;
        let prompt: ObjectPath = reply.child_value(1).get().ok_or("keyring: bad reply")?;
        self.prompt(prompt.as_str())
    }

    fn load(&self, account: &str) -> Result<Option<String>, String> {
        let (mut unlocked, locked) = self.search(account)?;
        if unlocked.is_empty() && !locked.is_empty() {
            self.unlock(&locked)?;
            unlocked = locked;
        }
        let Some(item) = unlocked.first() else {
            return Ok(None);
        };
        let reply = call(
            &self.bus,
            PATH,
            SERVICE_IFACE,
            "GetSecrets",
            Some(&(vec![object_path(item)], object_path(&self.session)).to_variant()),
        )?;
        let secrets = reply.child_value(0);
        Ok(secrets.iter().next().map(|entry| {
            let bytes: Vec<u8> = entry
                .child_value(1)
                .child_value(2)
                .get()
                .unwrap_or_default();
            String::from_utf8_lossy(&bytes).into_owned()
        }))
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        let (unlocked, locked) = self.search(account)?;
        for item in unlocked.iter().chain(locked.iter()) {
            let reply = call(
                &self.bus,
                item,
                "org.freedesktop.Secret.Item",
                "Delete",
                None,
            )?;
            let prompt: ObjectPath = reply.child_value(0).get().ok_or("keyring: bad reply")?;
            self.prompt(prompt.as_str())?;
        }
        Ok(())
    }
}

/// Saves an account's refresh token.
pub fn store(account: &str, label: &str, token: &str) -> Result<(), String> {
    if let Some(path) = test_file() {
        let mut map = read_test_file(&path);
        map.insert(account.to_string(), token.to_string());
        return write_test_file(&path, &map);
    }
    Keyring::open()?.store(account, label, token)
}

/// An account's refresh token, if one is saved.
pub fn load(account: &str) -> Result<Option<String>, String> {
    if let Some(path) = test_file() {
        return Ok(read_test_file(&path).remove(account));
    }
    Keyring::open()?.load(account)
}

/// Forgets an account's token (signing out).
pub fn delete(account: &str) -> Result<(), String> {
    if let Some(path) = test_file() {
        let mut map = read_test_file(&path);
        map.remove(account);
        return write_test_file(&path, &map);
    }
    Keyring::open()?.delete(account) // E2-13 allow: removes the keyring entry, not a file
}
