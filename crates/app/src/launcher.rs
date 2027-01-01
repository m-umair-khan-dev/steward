// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Desktop launchers (`.desktop` files) shown the way KDE Plasma's own file
//! manager shows them: by the launcher's name and icon (P14-T109).
//!
//! Only under Plasma. GNOME Files shows a launcher as the plain file it is,
//! so elsewhere nothing changes. The file keeps its real name for renaming,
//! searching and every file operation; only what the card shows changes.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The launcher's own name and, when it can be found, its icon file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launcher {
    pub name: String,
    pub icon: Option<String>,
}

/// True under KDE Plasma (`XDG_CURRENT_DESKTOP` lists KDE).
pub fn wanted() -> bool {
    static KDE: LazyLock<bool> =
        LazyLock::new(|| is_kde(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()));
    *KDE
}

fn is_kde(desktops: &str) -> bool {
    desktops.split(':').any(|d| d.eq_ignore_ascii_case("KDE"))
}

/// The launcher in `path`, if it is a `.desktop` file with a name.
pub fn read(path: &Path) -> Option<Launcher> {
    if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
        return None;
    }
    let file = glib::KeyFile::new();
    file.load_from_file(path, glib::KeyFileFlags::NONE).ok()?;
    const GROUP: &str = "Desktop Entry";
    let name = file
        .locale_string(GROUP, "Name", None)
        .ok()?
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }
    let icon = file
        .locale_string(GROUP, "Icon", None)
        .ok()
        .and_then(|icon| icon_path(icon.trim()))
        .map(|p| p.display().to_string());
    Some(Launcher { name, icon })
}

/// The icon theme Plasma uses (`kdeglobals`), Breeze when not set.
fn theme() -> String {
    let file = glib::KeyFile::new();
    let path = glib::user_config_dir().join("kdeglobals");
    file.load_from_file(path, glib::KeyFileFlags::NONE)
        .ok()
        .and_then(|_| file.string("Icons", "Theme").ok())
        .map(|t| t.to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "breeze".into())
}

/// Where the icon called `icon` is: a path as it is, or a name looked up in
/// the icon theme, then hicolor, then pixmaps. Large sizes first.
fn icon_path(icon: &str) -> Option<PathBuf> {
    if icon.is_empty() {
        return None;
    }
    let given = Path::new(icon);
    if given.is_absolute() {
        return given.is_file().then(|| given.to_path_buf());
    }
    let mut bases = vec![
        glib::home_dir().join(".icons"),
        glib::user_data_dir().join("icons"),
    ];
    bases.extend(glib::system_data_dirs().iter().map(|d| d.join("icons")));
    let themes = [theme(), "hicolor".into()];
    const SIZES: [&str; 6] = ["scalable", "256", "128", "96", "64", "48"];
    for theme in &themes {
        for base in &bases {
            let root = base.join(theme);
            if !root.is_dir() {
                continue;
            }
            for size in SIZES {
                // hicolor lays sizes out as 48x48/apps, Breeze as apps/48.
                let numbered = if size == "scalable" {
                    size.to_string()
                } else {
                    format!("{size}x{size}")
                };
                for dir in [
                    root.join(&numbered).join("apps"),
                    root.join("apps").join(size),
                ] {
                    for ext in ["svg", "png"] {
                        let file = dir.join(format!("{icon}.{ext}"));
                        if file.is_file() {
                            return Some(file);
                        }
                    }
                }
            }
        }
    }
    ["png", "svg", "xpm"]
        .iter()
        .map(|ext| PathBuf::from(format!("/usr/share/pixmaps/{icon}.{ext}")))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder of our own under the temporary folder.
    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("steward-launcher-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_kde_counts() {
        assert!(is_kde("KDE"));
        assert!(is_kde("ubuntu:KDE"));
        assert!(!is_kde("ubuntu:GNOME"));
        assert!(!is_kde(""));
        assert!(!is_kde("XFCE"));
    }

    #[test]
    fn reads_the_name_and_an_icon_given_as_a_path() {
        let dir = scratch("name");
        let icon = dir.join("logo.png");
        std::fs::write(&icon, b"not really a png").unwrap();
        let file = dir.join("try-it.desktop");
        std::fs::write(
            &file,
            format!(
                "[Desktop Entry]\nType=Application\nName=Try It\nIcon={}\nExec=true\n",
                icon.display()
            ),
        )
        .unwrap();
        let launcher = read(&file).unwrap();
        assert_eq!(launcher.name, "Try It");
        assert_eq!(launcher.icon.as_deref(), Some(icon.to_str().unwrap()));
    }

    #[test]
    fn leaves_other_files_alone() {
        let dir = scratch("other");
        let text = dir.join("notes.txt");
        std::fs::write(&text, "[Desktop Entry]\nName=Nope\n").unwrap();
        assert_eq!(read(&text), None);
        let nameless = dir.join("broken.desktop");
        std::fs::write(&nameless, "[Desktop Entry]\nType=Application\n").unwrap();
        assert_eq!(read(&nameless), None);
        let missing_icon = dir.join("plain.desktop");
        std::fs::write(
            &missing_icon,
            "[Desktop Entry]\nName=Plain\nIcon=no-such-icon-anywhere\n",
        )
        .unwrap();
        assert_eq!(read(&missing_icon).unwrap().icon, None);
    }
}
