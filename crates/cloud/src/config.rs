// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accounts and sync settings (not secrets: tokens live in the keyring).
//! Kept as JSON in `$XDG_CONFIG_HOME/steward/cloud.json`, written by the
//! daemon only; the app changes them through D-Bus.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Every selected folder downloaded (works in every package).
    #[default]
    FullSync,
    /// Files listed, downloaded when opened (FUSE; Phase 12.6).
    OnDemand,
    /// No local folder: browsed online.
    Browse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    Personal,
    Business,
    /// A SharePoint document library, synced like a drive.
    Library,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ConflictPolicy {
    /// One file: OneDrive's version stays, and this computer's becomes an
    /// earlier version of the same file. It is the default, as keeping both
    /// files was before, so settings that say so now mean this one.
    #[default]
    #[serde(alias = "keep-both")]
    OneFile,
    /// Two files: this computer's copy renamed with the computer's name.
    BothFiles,
    PreferNewer,
    PreferCloud,
}

/// One signed-in account, or one SharePoint library of an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Our id: the Microsoft account id, plus the drive for a library.
    pub id: String,
    pub kind: Kind,
    /// "OneDrive - Personal", "OneDrive - Contoso", "Contoso - Marketing".
    pub name: String,
    pub email: String,
    pub drive_id: String,
    /// The local folder (absolute).
    pub root: PathBuf,
    #[serde(default)]
    pub mode: Mode,
    /// Folders to sync (relative paths); empty means everything.
    #[serde(default)]
    pub selected: Vec<String>,
    /// For a library: the account whose sign-in it uses.
    #[serde(default)]
    pub parent: Option<String>,
    /// Sync Desktop, Documents and Pictures into this account.
    #[serde(default)]
    pub backup_folders: bool,
    /// Folders that stay in OneDrive but not on this computer: the backed-up
    /// ones after backup was turned off (relative paths).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub online_only: Vec<String>,
    #[serde(default)]
    pub paused_until: Option<i64>,
    /// Signed in with the user's own app registration: its client id and
    /// directory (not secrets). None: the build's registration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant: Option<String>,
}

/// Settings shared by every account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub pause_on_metered: bool,
    pub pause_on_battery: bool,
    /// KB/s; 0 is unlimited.
    pub upload_limit: u32,
    pub download_limit: u32,
    pub conflicts: ConflictPolicy,
    /// Check documents out in OneDrive while they are open here, so nobody
    /// else changes them meanwhile.
    pub lock_open: bool,
    /// Names and patterns never synced (`*` and `?` wildcards).
    pub exclude: Vec<String>,
    /// Files larger than this many MB are not synced; 0 is no limit.
    pub max_file_mb: u64,
    /// On demand: make files not opened for this many days online-only
    /// again; 0 is never.
    pub free_after_days: u32,
    /// Ask before applying this many deletions from one side at once.
    pub large_deletion: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pause_on_metered: true,
            pause_on_battery: false,
            upload_limit: 0,
            download_limit: 0,
            conflicts: ConflictPolicy::OneFile,
            lock_open: true,
            exclude: vec![
                "node_modules".into(),
                ".git".into(),
                "*.tmp".into(),
                "~$*".into(),
                ".~lock.*".into(),
            ],
            max_file_mb: 0,
            free_after_days: 0,
            large_deletion: 100,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub accounts: Vec<Account>,
    pub settings: Settings,
}

impl Config {
    pub fn path() -> PathBuf {
        glib::user_config_dir().join("steward").join("cloud.json")
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    /// Writes atomically (temporary file, then rename).
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?; // E2-13 allow: Steward's own settings folder
        }
        let temp = path.with_extension("json.new");
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Only the user may read it: it names accounts and folders.
        let mut file = std::fs::OpenOptions::new() // E2-13 allow: Steward's own settings file
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temp, path) // E2-13 allow: Steward's own settings file
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn account_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    /// The account whose sync folder contains `path`, and the path relative
    /// to that folder.
    pub fn locate<'a>(&'a self, path: &Path) -> Option<(&'a Account, String)> {
        self.accounts
            .iter()
            .filter(|a| a.mode != Mode::Browse)
            .find_map(|a| {
                path.strip_prefix(&a.root)
                    .ok()
                    .map(|rel| (a, rel.to_string_lossy().into_owned()))
            })
    }
}

/// Where the engine keeps an account's files. Full sync: the sync folder
/// itself. On demand: a private folder in Steward's data (not the cache,
/// which cleaners empty), shown at the sync folder through FUSE.
pub fn local_dir(account: &Account) -> PathBuf {
    match account.mode {
        Mode::OnDemand => {
            let safe: String = account
                .id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            glib::user_data_dir()
                .join("steward")
                .join("cloud-files")
                .join(safe)
        }
        _ => account.root.clone(),
    }
}

/// The default local folder for a new account: `~/OneDrive`, or
/// `~/OneDrive - Contoso` for a work account, made unique if taken.
pub fn default_root(
    home: &Path,
    organisation: Option<&str>,
    taken: &dyn Fn(&Path) -> bool,
) -> PathBuf {
    let base = match organisation {
        Some(org) if !org.is_empty() => format!("OneDrive - {org}"),
        _ => "OneDrive".to_string(),
    };
    let mut candidate = home.join(&base);
    let mut n = 2;
    while taken(&candidate) {
        candidate = home.join(format!("{base} {n}"));
        n += 1;
    }
    candidate
}

/// Whether `name` matches a pattern with `*` (any run) and `?` (one char).
pub fn matches(pattern: &str, name: &str) -> bool {
    fn go(p: &[char], n: &[char]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some('*'), _) => go(&p[1..], n) || (!n.is_empty() && go(p, &n[1..])),
            (Some('?'), Some(_)) => go(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a == b => go(&p[1..], &n[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    go(&p, &n)
}

/// Whether a relative path is excluded by the settings (any part matching a
/// pattern), or lies outside the selected folders.
pub fn excluded(settings: &Settings, account: &Account, relative: &str) -> bool {
    let parts: Vec<&str> = relative.split('/').filter(|p| !p.is_empty()).collect();
    if parts
        .iter()
        .any(|part| settings.exclude.iter().any(|pat| matches(pat, part)))
    {
        return true;
    }
    if account.selected.is_empty() {
        return false;
    }
    !account.selected.iter().any(|sel| {
        let sel = sel.trim_matches('/');
        relative == sel
            || relative.starts_with(&format!("{sel}/"))
            || sel.starts_with(&format!("{relative}/"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> Account {
        Account {
            id: "a".into(),
            kind: Kind::Personal,
            name: "OneDrive - Personal".into(),
            email: "a@example.com".into(),
            drive_id: "d".into(),
            root: PathBuf::from("/h/OneDrive"),
            mode: Mode::FullSync,
            selected: vec![],
            parent: None,
            backup_folders: false,
            online_only: Vec::new(),
            paused_until: None,
            client_id: None,
            tenant: None,
        }
    }

    #[test]
    fn patterns() {
        assert!(matches("*.tmp", "x.tmp"));
        assert!(matches("~$*", "~$Report.docx"));
        assert!(matches("a?c", "abc"));
        assert!(!matches("*.tmp", "x.txt"));
        assert!(matches("node_modules", "node_modules"));
    }

    #[test]
    fn exclusions_and_selected_folders() {
        let settings = Settings::default();
        let mut acc = account();
        assert!(excluded(&settings, &acc, "Code/app/node_modules/x.js"));
        assert!(!excluded(&settings, &acc, "Documents/a.txt"));
        acc.selected = vec!["Documents".into()];
        assert!(!excluded(&settings, &acc, "Documents/a.txt"));
        assert!(!excluded(&settings, &acc, "Documents"));
        assert!(excluded(&settings, &acc, "Pictures/b.jpg"));
        acc.selected = vec!["Documents/Taxes".into()];
        assert!(
            !excluded(&settings, &acc, "Documents"),
            "the way to a selected folder"
        );
    }

    #[test]
    fn roots_are_unique_and_paths_are_located() {
        let home = Path::new("/h");
        let none = |_: &Path| false;
        assert_eq!(
            default_root(home, None, &none),
            PathBuf::from("/h/OneDrive")
        );
        assert_eq!(
            default_root(home, Some("Contoso"), &none),
            PathBuf::from("/h/OneDrive - Contoso")
        );
        let taken = |p: &Path| p == Path::new("/h/OneDrive");
        assert_eq!(
            default_root(home, None, &taken),
            PathBuf::from("/h/OneDrive 2")
        );

        let config = Config {
            accounts: vec![account()],
            settings: Settings::default(),
        };
        let (acc, rel) = config.locate(Path::new("/h/OneDrive/Docs/a.txt")).unwrap();
        assert_eq!(acc.id, "a");
        assert_eq!(rel, "Docs/a.txt");
        assert!(config.locate(Path::new("/h/Documents/a.txt")).is_none());
    }

    #[test]
    fn config_round_trips() {
        let config = Config {
            accounts: vec![account()],
            settings: Settings::default(),
        };
        let text = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), config);
        assert_eq!(
            serde_json::from_str::<Config>("{}").unwrap(),
            Config::default()
        );
    }
}
