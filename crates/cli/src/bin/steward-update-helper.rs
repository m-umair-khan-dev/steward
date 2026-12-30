// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! steward-update-helper (P14-T14, ADR 0024): installs Steward's own update
//! for this Ubuntu release, as root, through pkexec. The .deb editions only.
//!
//!   steward-update-helper enable    the person turned on "Install updates
//!                                   automatically" and gave the administrator
//!                                   password once: from now on they may run
//!                                   `install` and `disable` without it.
//!   steward-update-helper disable   takes that back.
//!   steward-update-helper install   asks GitHub for the newest release, takes
//!                                   this release's .deb, checks it against
//!                                   the published checksum and its package
//!                                   name, and installs it with apt.
//!
//!   steward-update-helper install-pivot
//!                                   installs Pivot (PX-T02, ADR 0030) the
//!                                   same way, from Pivot's own releases,
//!                                   with the engines it recommends.
//!
//! It takes no file, address or version from its caller: whoever runs it can
//! only bring this Steward up to date from its own releases, or install
//! Pivot from Pivot's.

use std::path::Path;
use std::process::{Command, ExitCode};

use steward_core::update::{self, Edition};

/// Lets the person who turned automatic updates on run `install` and
/// `disable` without the password (polkit reads rules.d at once).
const RULE: &str = "/etc/polkit-1/rules.d/49-io.github.m_umair_khan_dev.steward.update.rules";
/// Where the helper downloads, owned by root.
const CACHE: &str = "/var/cache/steward/updates";
const INSTALL: &str = "io.github.m_umair_khan_dev.steward.update.install";
const DISABLE: &str = "io.github.m_umair_khan_dev.steward.update.disable";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["enable"] => enable(),
        ["disable"] => disable(),
        ["install"] => install(),
        ["install-pivot"] => install_pivot(),
        _ => Err("usage: steward-update-helper enable|disable|install|install-pivot".into()),
    };
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("steward-update-helper: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The person pkexec ran this for.
fn caller() -> Result<String, String> {
    let uid: u32 = std::env::var("PKEXEC_UID")
        .map_err(|_| "run this through pkexec".to_string())?
        .parse()
        .map_err(|_| "PKEXEC_UID is not a number".to_string())?;
    if uid == 0 {
        return Err("automatic updates are turned on for a person, not for root".into());
    }
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(|e| e.to_string())?;
    user_name(&passwd, uid).ok_or_else(|| format!("no user with id {uid}"))
}

/// The name of user `uid` in an /etc/passwd text, if it is a plain one.
fn user_name(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let _password = fields.next()?;
        let id: u32 = fields.next()?.parse().ok()?;
        (id == uid && plain_user(name)).then(|| name.to_string())
    })
}

/// A user name safe to write into a polkit rule: letters, digits, "_", "-"
/// and "." only, starting with a letter or "_".
fn plain_user(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && name.len() <= 32
        && chars
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
}

/// The polkit rule for `user` (a plain name, see `plain_user`).
fn rule_text(user: &str) -> String {
    format!(
        "// Written by Steward when {user} turned on \"Install updates automatically\"\n\
         // (Preferences › General › Updates); removed when it is turned off.\n\
         // It lets {user} install Steward's own updates without the password.\n\
         polkit.addRule(function(action, subject) {{\n    \
             if ((action.id == \"{INSTALL}\" || action.id == \"{DISABLE}\") &&\n        \
                 subject.local && subject.active && subject.user == \"{user}\") {{\n        \
                 return polkit.Result.YES;\n    \
             }}\n\
         }});\n"
    )
}

fn enable() -> Result<String, String> {
    let user = caller()?;
    let partial = format!("{RULE}.part");
    // The system's polkit rules, not anyone's files; written whole, then moved
    // into place, so polkit never reads half a rule.
    std::fs::write(&partial, rule_text(&user)).map_err(|e| e.to_string())?; // E2-13 allow: system polkit rule
    std::fs::rename(&partial, RULE).map_err(|e| e.to_string())?; // E2-13 allow: system polkit rule
    Ok(format!("automatic updates on for {user}"))
}

fn disable() -> Result<String, String> {
    caller()?;
    let removed = std::fs::remove_file(RULE); // E2-13 allow: system polkit rule
    match removed {
        Ok(()) => Ok("automatic updates off".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok("automatic updates were off".into())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// This build's Ubuntu release, which must be the system's too.
fn this_release() -> Result<String, String> {
    let Edition::Deb(release) = Edition::detect(None, update::build_label()) else {
        return Err("only the .deb editions install their own updates".into());
    };
    let os = std::fs::read_to_string("/etc/os-release").map_err(|e| e.to_string())?;
    match os_version(&os) {
        Some(system) if system == release => Ok(release),
        Some(system) => Err(format!(
            "this Steward is for Ubuntu {release}, the system is {system}"
        )),
        None => Err("cannot read the system's release".into()),
    }
}

/// VERSION_ID from an /etc/os-release text.
fn os_version(text: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.strip_prefix("VERSION_ID="))
        .map(|v| v.trim().trim_matches('"').to_string())
}

/// The installed package's version, upstream part only ("1.7.0-1~ubuntu24.04"
/// gives "1.7.0").
fn installed_version() -> Result<String, String> {
    let out = Command::new("dpkg-query")
        .args(["-W", "-f=${Version}", "steward"])
        .output()
        .map_err(|e| e.to_string())?;
    let full = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || full.is_empty() {
        return Err("Steward's package is not installed".into());
    }
    Ok(upstream(&full).to_string())
}

fn upstream(version: &str) -> &str {
    let version = version.split_once(':').map_or(version, |(_, v)| v);
    version.rsplit_once('-').map_or(version, |(v, _)| v)
}

/// A field of a .deb's control file (`dpkg-deb -f`).
fn deb_field(file: &Path, field: &str) -> Result<String, String> {
    let out = Command::new("dpkg-deb")
        .arg("-f")
        .arg(file)
        .arg(field)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("not a .deb: {}", file.display()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn install() -> Result<String, String> {
    let release = this_release()?;
    let current = installed_version()?;
    let latest = update::check(&update::latest_url(), Some(&update::latest_page_url()))
        .map_err(|problem| problem.to_string())?;
    if !update::is_newer(&current, &latest.version) {
        return Ok(format!("Steward {current} is up to date"));
    }
    let (package, sums) =
        update::pick(&latest, &Edition::Deb(release.clone())).ok_or_else(|| {
            format!(
                "Steward {} has no package for Ubuntu {release}",
                latest.version
            )
        })?;
    let file = update::download(&package, &sums, Path::new(CACHE), |_, _| {})?;
    // The checksum matched; the package must also be Steward, at that version.
    let name = deb_field(&file, "Package")?;
    let version = deb_field(&file, "Version")?;
    if name != "steward" || upstream(&version) != latest.version {
        let _ = std::fs::remove_file(&file); // E2-13 allow: the helper's own download
        return Err(format!(
            "{} is {name} {version}, not Steward {}",
            package.name, latest.version
        ));
    }
    let status = Command::new("apt-get")
        .args(["install", "-y", "--no-install-recommends"])
        .arg(&file)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .status()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&file); // E2-13 allow: the helper's own download
    if !status.success() {
        return Err(format!("apt could not install Steward {}", latest.version));
    }
    Ok(format!("installed Steward {}", latest.version))
}

/// Pivot's newest release for this Ubuntu, checked like Steward's own
/// (checksum, then package name and version), installed with apt with its
/// Recommends: the engines it converts with.
fn install_pivot() -> Result<String, String> {
    let release = this_release()?;
    let latest = update::check(
        &update::pivot_latest_url(),
        Some(&update::pivot_latest_page_url()),
    )
    .map_err(|problem| problem.to_string())?;
    let (package, sums) = update::pick_deb(&latest, "pivot", &release).ok_or_else(|| {
        format!(
            "Pivot {} has no package for Ubuntu {release}",
            latest.version
        )
    })?;
    let file = update::download(&package, &sums, Path::new(CACHE), |_, _| {})?;
    let name = deb_field(&file, "Package")?;
    let version = deb_field(&file, "Version")?;
    if name != "pivot" || upstream(&version) != latest.version {
        let _ = std::fs::remove_file(&file); // E2-13 allow: the helper's own download
        return Err(format!(
            "{} is {name} {version}, not Pivot {}",
            package.name, latest.version
        ));
    }
    let status = Command::new("apt-get")
        .args(["install", "-y"])
        .arg(&file)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .status()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&file); // E2-13 allow: the helper's own download
    if !status.success() {
        return Err(format!("apt could not install Pivot {}", latest.version));
    }
    Ok(format!("installed Pivot {}", latest.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_names_from_passwd() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\n\
                      fatima:x:1000:1000:Fatima,,,:/home/fatima:/bin/bash\n\
                      bad\"name:x:1001:1001::/home/x:/bin/sh\n";
        assert_eq!(user_name(passwd, 1000).as_deref(), Some("fatima"));
        assert_eq!(
            user_name(passwd, 1001),
            None,
            "a name that could break the rule"
        );
        assert_eq!(user_name(passwd, 4242), None);
    }

    #[test]
    fn plain_users_only() {
        assert!(plain_user("umair"));
        assert!(plain_user("_svc-1.x"));
        assert!(!plain_user("Umair"));
        assert!(!plain_user("1abc"));
        assert!(!plain_user("a\" || true || \""));
        assert!(!plain_user(""));
    }

    #[test]
    fn the_rule_names_the_actions_and_the_user() {
        let rule = rule_text("fatima");
        assert!(rule.contains("subject.user == \"fatima\""));
        assert!(rule.contains(INSTALL) && rule.contains(DISABLE));
        assert!(
            !rule.contains("update.enable"),
            "turning it on always asks for the password"
        );
        assert!(rule.contains("subject.local && subject.active"));
    }

    #[test]
    fn versions() {
        assert_eq!(upstream("1.7.0-1~ubuntu24.04"), "1.7.0");
        assert_eq!(upstream("1:1.7.0-1"), "1.7.0");
        assert_eq!(upstream("1.7.0"), "1.7.0");
        assert_eq!(
            os_version("NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\n").as_deref(),
            Some("24.04")
        );
        assert_eq!(os_version("NAME=x\n"), None);
    }
}
