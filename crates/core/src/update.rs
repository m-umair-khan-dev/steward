// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Update checks (P14-T05, ADR 0023): is there a newer Steward for *this*
//! installation?
//!
//! Each package knows its edition: the .deb for one Ubuntu release, the
//! Flatpak or the Snap. Steward asks GitHub for the newest release of its
//! own repository and looks for the file made for that edition: a 24.04
//! .deb is only ever offered the next 24.04 .deb. The Snap is offered no
//! file: the Snap Store updates it.
//!
//! Nothing is sent but the request itself (GitHub sees an address and the
//! "Steward/<version>" user agent). The download is checked against the
//! SHA-256 sum published with the release before it is offered to install.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

/// The repository releases come from.
pub const REPOSITORY: &str = "m-umair-khan-dev/steward";

/// GitHub's "latest release" address (drafts and pre-releases left out).
pub fn latest_url() -> String {
    format!("https://api.github.com/repos/{REPOSITORY}/releases/latest")
}

/// How this copy of Steward was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edition {
    /// The .deb for one Ubuntu release ("24.04", "26.04", "26.10").
    Deb(String),
    Flatpak,
    Snap,
    /// Built from source: no packaged updates to offer.
    Source,
}

impl Edition {
    /// From the build's own label (`STEWARD_EDITION`: "ubuntu-24.04",
    /// "flatpak", "snap"); a sandbox seen at run time wins, since the same
    /// binary could be repackaged.
    pub fn detect(sandbox: Option<crate::sandbox::Sandbox>, label: Option<&str>) -> Edition {
        use crate::sandbox::Sandbox;
        match sandbox {
            Some(Sandbox::Flatpak) => return Edition::Flatpak,
            Some(Sandbox::Snap) => return Edition::Snap,
            _ => {}
        }
        match label.unwrap_or("").trim() {
            "flatpak" => Edition::Flatpak,
            "snap" => Edition::Snap,
            other => match other.strip_prefix("ubuntu-") {
                Some(release) if is_release(release) => Edition::Deb(release.to_string()),
                _ => Edition::Source,
            },
        }
    }

    /// The label as the build writes it (and tests set it).
    pub fn id(&self) -> String {
        match self {
            Edition::Deb(release) => format!("ubuntu-{release}"),
            Edition::Flatpak => "flatpak".into(),
            Edition::Snap => "snap".into(),
            Edition::Source => "source".into(),
        }
    }
}

/// "24.04"-shaped: two numbers and a dot.
fn is_release(text: &str) -> bool {
    let mut parts = text.split('.');
    matches!((parts.next(), parts.next(), parts.next()),
             (Some(a), Some(b), None) if !a.is_empty() && !b.is_empty()
                 && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()))
}

/// The build's edition label, if packaging set one.
pub fn build_label() -> Option<&'static str> {
    option_env!("STEWARD_EDITION")
}

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// What GitHub says about a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub published: String,
    pub notes: String,
    pub assets: Vec<Asset>,
}

/// Reads GitHub's release JSON. `None` for drafts, pre-releases and
/// anything without a version-shaped tag.
pub fn parse_release(json: &Value) -> Option<Release> {
    if json["draft"].as_bool() == Some(true) || json["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = json["tag_name"].as_str()?;
    let version = tag.trim_start_matches('v').to_string();
    parts(&version)?;
    let assets = json["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Asset {
                        name: a["name"].as_str()?.to_string(),
                        url: a["browser_download_url"].as_str()?.to_string(),
                        size: a["size"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Release {
        version,
        page: json["html_url"].as_str().unwrap_or("").to_string(),
        published: json["published_at"]
            .as_str()
            .unwrap_or("")
            .get(..10)
            .unwrap_or("")
            .to_string(),
        notes: json["body"].as_str().unwrap_or("").to_string(),
        assets,
    })
}

/// "1.6.0" as numbers; a pre-release suffix ("1.7.0-rc1") is not a version
/// we offer.
fn parts(version: &str) -> Option<[u64; 3]> {
    if version.contains('-') || version.contains('+') {
        return None;
    }
    let mut out = [0u64; 3];
    let mut count = 0;
    for (i, part) in version.split('.').enumerate() {
        if i >= 3 {
            return None;
        }
        out[i] = part.parse().ok()?;
        count += 1;
    }
    (count >= 2).then_some(out)
}

/// Whether `latest` is newer than `current` ("1.10.0" > "1.9.2").
pub fn is_newer(current: &str, latest: &str) -> bool {
    let current = current.split(['-', '+']).next().unwrap_or(current);
    match (parts(current), parts(latest)) {
        (Some(a), Some(b)) => b > a,
        _ => false,
    }
}

/// The package for this edition in a release, and the file holding its
/// checksum. `None` when the release has nothing for this edition (the
/// Snap and source builds never get a file).
pub fn pick(release: &Release, edition: &Edition) -> Option<(Asset, Asset)> {
    let find = |test: &dyn Fn(&str) -> bool| release.assets.iter().find(|a| test(&a.name)).cloned();
    match edition {
        Edition::Deb(ubuntu) => {
            // steward_1.6.0-1.ubuntu24.04_amd64.deb (also "~ubuntu24.04").
            let tag = format!("ubuntu{ubuntu}_");
            let package = find(&|n| n.ends_with("_amd64.deb") && n.contains(&tag))?;
            let sums = find(&|n| n == "SHA256SUMS")?;
            Some((package, sums))
        }
        Edition::Flatpak => {
            let package = find(&|n| n.ends_with(".flatpak"))?;
            let sums_name = format!("{}.sha256", package.name);
            let sums = find(&|n| n == sums_name)?;
            Some((package, sums))
        }
        Edition::Snap | Edition::Source => None,
    }
}

/// The sum for `file` in a SHA256SUMS-style text ("<hex>  <name>" lines,
/// or a single sum for a `.sha256` file).
pub fn expected_sum(sums: &str, file: &str) -> Option<String> {
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let (Some(hex), name) = (fields.next(), fields.next()) else {
            continue;
        };
        let name = name.map(|n| n.trim_start_matches('*'));
        if hex.len() == 64
            && hex.chars().all(|c| c.is_ascii_hexdigit())
            && name.is_none_or(|n| n == file || n.ends_with(&format!("/{file}")))
        {
            return Some(hex.to_ascii_lowercase());
        }
    }
    None
}

/// SHA-256 of a file, lower-case hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256)
        .ok_or_else(|| std::io::Error::other("no SHA-256 in GLib"))?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        sum.update(&buffer[..read]);
    }
    Ok(sum.string().map(|s| s.to_string()).unwrap_or_default())
}

/// The release notes' bullet points as plain sentences, for the dialog:
/// Markdown marks, links and images taken out, at most `limit`.
pub fn highlights(notes: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    for line in notes.lines() {
        let line = line.trim();
        let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) else {
            continue;
        };
        let text = plain(item);
        if !text.is_empty() {
            out.push(text);
        }
        if out.len() == limit {
            break;
        }
    }
    out
}

/// Markdown to plain text: `**bold**`, `code`, `[text](url)`, `![alt](url)`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(['[', '!']) {
        let (before, from) = rest.split_at(start);
        out.push_str(before);
        let image = from.starts_with("![");
        let body = if let Some(body) = from.strip_prefix("![") {
            body
        } else if let Some(body) = from.strip_prefix('[') {
            body
        } else {
            out.push('!');
            rest = &from[1..];
            continue;
        };
        match (body.find("]("), body.find(')')) {
            (Some(close), Some(end)) if close < end => {
                if !image {
                    out.push_str(&body[..close]);
                }
                rest = &body[end + 1..];
            }
            _ => {
                out.push_str(&from[..1]);
                rest = &from[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "")
        .replace("__", "")
        .replace('`', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// --- the network ------------------------------------------------------------------

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(10)
        .user_agent(concat!("Steward/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Asks `url` (GitHub's latest-release address, or a test server's) for
/// the newest release.
pub fn fetch_latest(url: &str) -> Result<Release, String> {
    let mut response = agent(Duration::from_secs(20))
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let text = response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    parse_release(&json).ok_or_else(|| "no release in the answer".to_string())
}

/// Reads a small text file from `url` (a checksum list).
pub fn fetch_text(url: &str) -> Result<String, String> {
    agent(Duration::from_secs(30))
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())
}

/// Where downloaded updates wait: the app's own cache, never the person's
/// folders.
pub fn download_dir() -> PathBuf {
    glib::user_cache_dir().join("steward").join("updates")
}

/// Downloads `asset` into `folder` and checks it against `sums`. `progress`
/// is told (bytes so far, total) as it goes. Returns the file's path.
pub fn download(
    asset: &Asset,
    sums: &Asset,
    folder: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let expected = expected_sum(&fetch_text(&sums.url)?, &asset.name)
        .ok_or_else(|| format!("no checksum for {}", asset.name))?;
    // The app's own cache folder, not the person's files.
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?; // E2-13 allow: Steward's cache
    // The name comes from the release: a plain file name, never a path.
    if asset.name.is_empty() || asset.name.starts_with('.') || asset.name.contains(['/', '\\']) {
        return Err(format!("not a file name: {}", asset.name));
    }
    let path = folder.join(&asset.name);
    // It downloads under a temporary name and gets its own only once its
    // checksum matches, so a broken download is never mistaken for the update.
    let partial = folder.join(format!("{}.part", asset.name));
    let mut response = agent(Duration::from_secs(600))
        .get(&asset.url)
        .call()
        .map_err(|e| e.to_string())?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(asset.size);
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(512 * 1024 * 1024)
        .reader();
    let mut file = std::fs::File::create(&partial).map_err(|e| e.to_string())?; // E2-13 allow: Steward's cache
    let mut buffer = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
        done += read as u64;
        progress(done, total.max(done));
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let actual = sha256_file(&partial).map_err(|e| e.to_string())?;
    if actual != expected {
        let _ = std::fs::remove_file(&partial); // E2-13 allow: Steward's cache
        return Err(format!(
            "the download does not match its checksum ({actual})"
        ));
    }
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())?; // E2-13 allow: Steward's cache
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sandbox::Sandbox;
    use serde_json::json;

    fn release(names: &[&str]) -> Release {
        parse_release(&json!({
            "tag_name": "v1.7.0", "html_url": "https://example.invalid/r", "published_at": "2026-12-20T10:00:00Z",
            "body": "Notes", "draft": false, "prerelease": false,
            "assets": names.iter().map(|n| json!({"name": n, "browser_download_url": format!("https://example.invalid/{n}"), "size": 10})).collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    #[test]
    fn editions() {
        assert_eq!(
            Edition::detect(None, Some("ubuntu-24.04")),
            Edition::Deb("24.04".into())
        );
        assert_eq!(
            Edition::detect(None, Some("ubuntu-26.10")),
            Edition::Deb("26.10".into())
        );
        assert_eq!(Edition::detect(None, Some("flatpak")), Edition::Flatpak);
        assert_eq!(
            Edition::detect(Some(Sandbox::Flatpak), Some("ubuntu-24.04")),
            Edition::Flatpak
        );
        assert_eq!(Edition::detect(Some(Sandbox::Snap), None), Edition::Snap);
        assert_eq!(Edition::detect(None, None), Edition::Source);
        assert_eq!(Edition::detect(None, Some("ubuntu-noble")), Edition::Source);
        assert_eq!(Edition::Deb("24.04".into()).id(), "ubuntu-24.04");
    }

    #[test]
    fn versions() {
        assert!(is_newer("1.6.0", "1.7.0"));
        assert!(is_newer("1.9.2", "1.10.0"));
        assert!(is_newer("1.6.0", "2.0"));
        assert!(!is_newer("1.6.0", "1.6.0"));
        assert!(!is_newer("1.7.0", "1.6.9"));
        assert!(!is_newer("1.6.0", "1.7.0-rc1"));
        assert!(is_newer("1.6.0-1", "1.6.1"));
        assert!(!is_newer("1.6.0", "banana"));
    }

    #[test]
    fn drafts_and_prereleases_are_not_offered() {
        assert!(parse_release(&json!({"tag_name": "v2.0.0", "draft": true})).is_none());
        assert!(parse_release(&json!({"tag_name": "v2.0.0", "prerelease": true})).is_none());
        assert!(parse_release(&json!({"tag_name": "nightly"})).is_none());
        let r = release(&[]);
        assert_eq!(
            (r.version.as_str(), r.published.as_str()),
            ("1.7.0", "2026-12-20")
        );
    }

    #[test]
    fn each_edition_gets_its_own_file() {
        let r = release(&[
            "SHA256SUMS",
            "steward_1.7.0-1.ubuntu24.04_amd64.deb",
            "steward_1.7.0-1.ubuntu26.04_amd64.deb",
            "steward_1.7.0-1.ubuntu26.10_amd64.deb",
            "steward_1.7.0_x86_64.flatpak",
            "steward_1.7.0_x86_64.flatpak.sha256",
            "steward_1.7.0_amd64.snap",
        ]);
        let name = |e: &Edition| pick(&r, e).map(|(p, s)| (p.name, s.name));
        assert_eq!(
            name(&Edition::Deb("24.04".into())),
            Some((
                "steward_1.7.0-1.ubuntu24.04_amd64.deb".into(),
                "SHA256SUMS".into()
            ))
        );
        assert_eq!(
            name(&Edition::Deb("26.10".into())).unwrap().0,
            "steward_1.7.0-1.ubuntu26.10_amd64.deb"
        );
        assert_eq!(
            name(&Edition::Flatpak),
            Some((
                "steward_1.7.0_x86_64.flatpak".into(),
                "steward_1.7.0_x86_64.flatpak.sha256".into()
            ))
        );
        assert_eq!(name(&Edition::Snap), None);
        assert_eq!(name(&Edition::Source), None);
        // A release without a file for 22.04 offers 22.04 nothing.
        assert_eq!(name(&Edition::Deb("22.04".into())), None);
        // No checksum, no offer.
        let bare = release(&["steward_1.7.0-1.ubuntu24.04_amd64.deb"]);
        assert_eq!(pick(&bare, &Edition::Deb("24.04".into())), None);
    }

    #[test]
    fn highlights_are_plain_text() {
        let notes = "## Steward 1.7.0\n\nIntro.\n\n- **Check for Updates** in the menu\n* Fixed `Ctrl+W` on a [pinned tab](https://x.invalid/1)\n- ![shot](https://x.invalid/a.png) Faster folders\n- \n- Four\n- Five";
        assert_eq!(
            highlights(notes, 4),
            vec![
                "Check for Updates in the menu",
                "Fixed Ctrl+W on a pinned tab",
                "Faster folders",
                "Four"
            ]
        );
        assert!(highlights("No list here.", 5).is_empty());
    }

    #[test]
    fn checksums() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let sums = format!("{a}  steward_1.7.0-1.ubuntu24.04_amd64.deb\n{b} *other.deb\n");
        assert_eq!(
            expected_sum(&sums, "steward_1.7.0-1.ubuntu24.04_amd64.deb"),
            Some(a)
        );
        assert_eq!(expected_sum(&sums, "other.deb"), Some("b".repeat(64)));
        assert_eq!(expected_sum(&sums, "missing.deb"), None);
        let single = format!("{}\n", "c".repeat(64));
        assert_eq!(
            expected_sum(&single, "anything.flatpak"),
            Some("c".repeat(64))
        );
        let dir = std::env::temp_dir().join(format!("steward-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(
            sha256_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
