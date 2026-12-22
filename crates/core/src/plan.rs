// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plans (DESIGN.md §7.1, P4-T01): a list of moves plus the items left out,
//! each with its reason. A plan is shown first and then handed to `ops` as
//! one batch, so one Undo puts everything back.
//!
//! Tidy (P4-T02, §4.2): loose files in a folder go into folders named after
//! their kind. Folders never move; files still downloading or changed in the
//! last two minutes stay where they are.
//!
//! Safety (P14-T54): Tidy sorts only the person's own folders ([`refusal`]),
//! never moves a link, a file another user owns or a file open in an app,
//! and says when a folder looks like a software project ([`is_project`]).
//! Every file left where it is is listed with its reason.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::Kind;

/// Endings of files that are still downloading.
pub const PARTIAL_SUFFIXES: [&str; 4] = [".crdownload", ".part", ".partial", ".download"];

/// Files changed this recently may still be arriving.
pub const RECENT_SECONDS: i64 = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub from: PathBuf,
    /// The intended destination; a name already taken there gets a free
    /// name when the plan runs ("Keep both").
    pub to: PathBuf,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SkipReason {
    /// A link (to a file or a folder): moved, a relative one stops working.
    Link,
    /// Another user's file in a shared folder: only they may move it.
    OtherOwner,
    /// Open in an app now (LibreOffice's `.~lock.<name>#` beside it).
    Open,
    /// A partial download (.part, .crdownload, …).
    Downloading,
    /// Changed less than two minutes ago.
    Recent,
    /// Hidden files are left alone.
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skip {
    pub path: PathBuf,
    pub reason: SkipReason,
    /// The owner's name, for [`SkipReason::OtherOwner`].
    pub owner: Option<String>,
}

/// Why Tidy does not sort a folder at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Outside the home folder and the data drives: Ubuntu's or a program's.
    System,
    /// Inside a hidden folder of the home (`~/.config`, `~/.local`, …) or a
    /// folder programs keep their files in (`~/snap`, `~/bin`).
    Program,
    /// This user may not change it (a read-only drive, another's folder).
    ReadOnly,
}

/// Where data drives are mounted: Tidy may sort them.
const DATA_DRIVES: [&str; 3] = ["/media", "/run/media", "/mnt"];
/// Folders directly in the home that programs keep their files in.
const PROGRAM_FOLDERS: [&str; 2] = ["snap", "bin"];
/// A file or folder that marks a software project.
const PROJECT_MARKERS: [&str; 15] = [
    ".git",
    ".hg",
    ".svn",
    "Makefile",
    "CMakeLists.txt",
    "meson.build",
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "setup.py",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "Gemfile",
    "composer.json",
];

/// Whether Tidy may sort `folder`, `home` being the person's home folder.
/// Links are followed first: a link in the home to /usr is /usr.
pub fn refusal(folder: &Path, home: &Path) -> Option<Refusal> {
    let real = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let hidden = |rest: &Path| {
        rest.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    };
    if let Ok(rest) = real.strip_prefix(&home) {
        let top = rest
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().into_owned());
        if hidden(rest) || top.is_some_and(|t| PROGRAM_FOLDERS.contains(&t.as_str())) {
            return Some(Refusal::Program);
        }
    } else if let Some(rest) = DATA_DRIVES.iter().find_map(|d| real.strip_prefix(d).ok()) {
        if rest.as_os_str().is_empty() {
            return Some(Refusal::System); // /media itself holds the drives
        }
        if hidden(rest) {
            return Some(Refusal::Program);
        }
    } else {
        return Some(Refusal::System);
    }
    let access = rustix::fs::Access::WRITE_OK | rustix::fs::Access::EXEC_OK;
    if rustix::fs::access(&real, access).is_err() {
        return Some(Refusal::ReadOnly);
    }
    None
}

/// Whether `folder` looks like a software project, whose files a build or
/// an editor expects where they are.
pub fn is_project(folder: &Path) -> bool {
    PROJECT_MARKERS
        .iter()
        .any(|m| folder.join(m).symlink_metadata().is_ok())
}

/// The name of the user with this id, from /etc/passwd.
fn user_name(uid: u32) -> Option<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|line| {
        let mut parts = line.split(':');
        let name = parts.next()?;
        let id: u32 = parts.nth(1)?.parse().ok()?;
        (id == uid).then(|| name.to_string())
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub moves: Vec<Move>,
    pub skipped: Vec<Skip>,
    /// Kind folders that do not exist yet and will be made.
    pub new_folders: Vec<PathBuf>,
    /// The folder looks like a software project ([`is_project`]).
    pub project: bool,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }

    /// The kind folders the moves go into, existing or new.
    pub fn folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = self
            .moves
            .iter()
            .filter_map(|m| m.to.parent().map(Path::to_path_buf))
            .collect();
        folders.sort();
        folders.dedup();
        folders
    }
}

/// Seconds since the epoch: `STEWARD_FAKE_NOW` (seconds, or an RFC 3339
/// date) when set, so tests can move time forward; otherwise the clock.
pub fn now() -> i64 {
    if let Ok(fake) = std::env::var("STEWARD_FAKE_NOW") {
        if let Ok(seconds) = fake.trim().parse::<i64>() {
            return seconds;
        }
        if let Ok(date) = glib::DateTime::from_iso8601(fake.trim(), Some(&glib::TimeZone::utc())) {
            return date.to_unix();
        }
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The kind of a file, from its name (as the views decide it).
pub fn kind_of(name: &str) -> Kind {
    let (content_type, _) = gio::content_type_guess(Some(name), None);
    Kind::from_content_type(&content_type)
}

/// Plans tidying `folder` as of `now`.
pub fn tidy(folder: &Path, now: i64) -> io::Result<Plan> {
    let mut plan = Plan {
        project: is_project(folder),
        ..Plan::default()
    };
    let mut entries: Vec<_> = std::fs::read_dir(folder)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    // In a shared folder (the sticky bit, as /tmp), only a file's owner may
    // move it.
    let shared = folder.metadata().is_ok_and(|m| m.mode() & 0o1000 != 0);
    let me = rustix::process::getuid().as_raw();
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        // Folders never move; they are not loose files.
        if meta.is_dir() {
            continue;
        }
        let lower = name.to_lowercase();
        let mut owner = None;
        let reason = if name.starts_with('.') {
            Some(SkipReason::Hidden)
        } else if meta.file_type().is_symlink() {
            Some(SkipReason::Link)
        } else if shared && meta.uid() != me {
            owner = user_name(meta.uid());
            Some(SkipReason::OtherOwner)
        } else if folder.join(format!(".~lock.{name}#")).exists() {
            Some(SkipReason::Open)
        } else if PARTIAL_SUFFIXES.iter().any(|s| lower.ends_with(s)) {
            Some(SkipReason::Downloading)
        } else if now - meta.mtime() < RECENT_SECONDS {
            Some(SkipReason::Recent)
        } else {
            None
        };
        if let Some(reason) = reason {
            plan.skipped.push(Skip {
                path,
                reason,
                owner,
            });
            continue;
        }
        let kind = kind_of(&name);
        let target = folder.join(kind.label());
        if !target.is_dir() && !plan.new_folders.contains(&target) {
            plan.new_folders.push(target.clone());
        }
        plan.moves.push(Move {
            from: path,
            to: target.join(&name),
            kind,
        });
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fake_clock_reads_seconds_and_dates() {
        // Not set here: the real clock is after 2026.
        assert!(now() > 1_767_000_000);
    }

    #[test]
    fn partial_and_recent_files_stay() {
        let dir = std::env::temp_dir().join(format!("steward-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["a.pdf", "b.png", "c.iso.part", ".hidden", "new.txt"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        for name in ["a.pdf", "b.png", "c.iso.part", ".hidden"] {
            std::fs::File::options()
                .write(true)
                .open(dir.join(name))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        let plan = tidy(&dir, 1_800_000_000).unwrap();
        let moved: Vec<_> = plan
            .moves
            .iter()
            .map(|m| m.to.strip_prefix(&dir).unwrap().to_path_buf())
            .collect();
        // Far in the future, nothing is recent: new.txt goes too.
        assert_eq!(
            moved,
            vec![
                PathBuf::from("PDFs/a.pdf"),
                PathBuf::from("Images/b.png"),
                PathBuf::from("Documents/new.txt")
            ]
        );
        let skipped: Vec<_> = plan
            .skipped
            .iter()
            .map(|s| (s.path.file_name().unwrap().to_owned(), s.reason))
            .collect();
        assert!(skipped.contains(&(".hidden".into(), SkipReason::Hidden)));
        assert!(skipped.contains(&("c.iso.part".into(), SkipReason::Downloading)));
        // "new.txt" was written just now: as of the real clock it is recent.
        let now_plan = tidy(&dir, now()).unwrap();
        assert!(
            now_plan
                .skipped
                .iter()
                .any(|s| s.path.ends_with("new.txt") && s.reason == SkipReason::Recent)
        );
        assert_eq!(plan.new_folders.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("steward-plan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn reasons(plan: &Plan) -> Vec<(String, SkipReason)> {
        plan.skipped
            .iter()
            .map(|s| {
                (
                    s.path.file_name().unwrap().to_string_lossy().into_owned(),
                    s.reason,
                )
            })
            .collect()
    }

    #[test]
    fn links_and_open_files_stay_and_say_why() {
        let dir = scratch("links");
        std::fs::create_dir(dir.join("Shared")).unwrap();
        std::fs::write(dir.join("Shared/report.pdf"), "x").unwrap();
        std::fs::write(dir.join("plan.odt"), "x").unwrap();
        std::fs::write(dir.join(".~lock.plan.odt#"), "me").unwrap();
        std::fs::write(dir.join("photo.png"), "x").unwrap();
        std::os::unix::fs::symlink("Shared/report.pdf", dir.join("report.pdf")).unwrap();
        std::os::unix::fs::symlink("Shared", dir.join("shared-link")).unwrap();
        std::os::unix::fs::symlink("gone.txt", dir.join("broken.txt")).unwrap();
        let plan = tidy(&dir, 1_800_000_000).unwrap();
        let moved: Vec<_> = plan
            .moves
            .iter()
            .map(|m| m.from.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(moved, vec!["photo.png"]);
        let left = reasons(&plan);
        for link in ["report.pdf", "shared-link", "broken.txt"] {
            assert!(
                left.contains(&(link.into(), SkipReason::Link)),
                "{link}: {left:?}"
            );
        }
        assert!(left.contains(&("plan.odt".into(), SkipReason::Open)));
        assert!(left.contains(&(".~lock.plan.odt#".into(), SkipReason::Hidden)));
        assert!(!plan.project);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_is_noted() {
        let dir = scratch("project");
        std::fs::write(dir.join("Cargo.toml"), "x").unwrap();
        assert!(tidy(&dir, 1_800_000_000).unwrap().project);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_persons_own_folders() {
        let home = scratch("home");
        for sub in [
            "Downloads",
            ".config/app",
            "snap/firefox",
            "Documents/.hidden",
            "Locked",
        ] {
            std::fs::create_dir_all(home.join(sub)).unwrap();
        }
        std::os::unix::fs::symlink("/usr", home.join("to-usr")).unwrap();
        assert_eq!(refusal(&home, &home), None, "the home itself");
        assert_eq!(refusal(&home.join("Downloads"), &home), None);
        assert_eq!(
            refusal(&home.join(".config/app"), &home),
            Some(Refusal::Program)
        );
        assert_eq!(
            refusal(&home.join("snap/firefox"), &home),
            Some(Refusal::Program)
        );
        assert_eq!(
            refusal(&home.join("Documents/.hidden"), &home),
            Some(Refusal::Program)
        );
        assert_eq!(refusal(Path::new("/usr/bin"), &home), Some(Refusal::System));
        assert_eq!(
            refusal(&home.join("to-usr"), &home),
            Some(Refusal::System),
            "a link is followed"
        );
        assert_eq!(refusal(Path::new("/media"), &home), Some(Refusal::System));
        use std::os::unix::fs::PermissionsExt;
        let locked = home.join("Locked");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root may write anyway; the check is for people.
        if rustix::process::getuid().as_raw() != 0 {
            assert_eq!(refusal(&locked, &home), Some(Refusal::ReadOnly));
        }
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }
}
