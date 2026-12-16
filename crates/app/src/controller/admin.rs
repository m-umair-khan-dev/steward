// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Open as Administrator (P11-T51), as Nautilus does it: through GVFS's
//! admin backend (gvfsd-admin), which asks for the password with polkit.
//! A folder is mounted at admin:// and browsed there, under a warning bar;
//! Steward's own file actions work on local paths only, so they are off in
//! it. A file is handed to its usual app as an admin:// address, which
//! GNOME's apps open and save with administrator rights.

use std::path::{Path, PathBuf};

use gettextrs::gettext;
use gio::prelude::*;

use super::{Controller, Event, later};

/// The admin:// address of a local path.
pub fn admin_uri(path: &Path) -> String {
    let uri = gio::File::for_path(path).uri();
    format!("admin://{}", uri.trim_start_matches("file://"))
}

impl Controller {
    /// Whether the folder on screen is an administrator one.
    pub fn admin_here(&self) -> bool {
        self.current()
            .is_some_and(|f| f.uri_scheme().as_deref() == Some("admin"))
    }

    /// Not in a Snap or a Flatpak: their sandbox cannot reach the admin
    /// backend. Says so and returns true.
    fn admin_blocked(&mut self) -> bool {
        if self.sandbox.is_none() {
            return false;
        }
        let text = gettext("Open as Administrator needs Steward from the .deb package");
        self.emit(Event::Toast(text, false));
        true
    }

    /// The menu entry: `path`, or the one selected item, or this folder.
    pub fn admin_open(&mut self, path: &str) {
        let target = if !path.is_empty() {
            Some(PathBuf::from(path))
        } else {
            match self.selected_paths().as_slice() {
                [one] => Some(one.clone()),
                [] => self.current_path(),
                _ => None,
            }
        };
        let Some(target) = target else {
            return;
        };
        if self.admin_here() || self.admin_blocked() {
            return;
        }
        if target.is_dir() {
            self.admin_browse(&target);
        } else {
            self.admin_open_file(&target);
        }
    }

    /// Mounts admin:// (polkit asks for the password), then opens the
    /// folder there.
    fn admin_browse(&mut self, folder: &Path) {
        let file = gio::File::for_uri(&admin_uri(folder));
        // Test builds: the admin backend is not in the test image, so the
        // scenario opens the address without mounting (the load then fails,
        // which is what a missing backend looks like).
        #[cfg(feature = "e2e")]
        if std::env::var_os("STEWARD_ADMIN_NO_MOUNT").is_some() {
            self.navigate(&file, true);
            return;
        }
        let target = file.clone();
        file.mount_enclosing_volume(
            gio::MountMountFlags::NONE,
            gio::MountOperation::NONE,
            gio::Cancellable::NONE,
            move |result| {
                later(move |c| match result {
                    Ok(()) => c.navigate(&target, true),
                    Err(e) if e.matches(gio::IOErrorEnum::AlreadyMounted) => {
                        c.navigate(&target, true)
                    }
                    Err(e) if e.matches(gio::IOErrorEnum::FailedHandled) => {}
                    Err(e) => {
                        let what = gettext("Could not get administrator access");
                        c.emit(Event::Toast(format!("{what}: {}", e.message()), false));
                    }
                });
            },
        );
    }

    /// Opens a file in its usual app as admin://, so the app reads and
    /// saves it with administrator rights.
    fn admin_open_file(&mut self, path: &Path) {
        let local = gio::File::for_path(path);
        let kind = local
            .query_info(
                gio::FILE_ATTRIBUTE_STANDARD_CONTENT_TYPE,
                gio::FileQueryInfoFlags::NONE,
                gio::Cancellable::NONE,
            )
            .ok()
            .and_then(|info| info.content_type());
        let app = kind.and_then(|k| gio::AppInfo::default_for_type(&k, true));
        let Some(app) = app else {
            let text = gettext("No app here can open this file as administrator");
            self.emit(Event::Toast(text, false));
            return;
        };
        let uri = admin_uri(path);
        if let Err(e) = app.launch_uris(&[uri.as_str()], gio::AppLaunchContext::NONE) {
            let what = gettext("Could not open it as administrator");
            self.emit(Event::Toast(format!("{what}: {}", e.message()), false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_addresses_keep_the_path_encoded() {
        assert_eq!(admin_uri(Path::new("/etc/hosts")), "admin:///etc/hosts");
        assert_eq!(
            admin_uri(Path::new("/etc/my file")),
            "admin:///etc/my%20file"
        );
    }
}
