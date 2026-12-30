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
//!
//! GitHub's API allows 60 unsigned requests an hour per network address, and
//! some networks block it. When it fails, the check falls back to the
//! release's ordinary web page and its `SHA256SUMS`, which are not limited.
//! Every request goes through the system's proxy setting (GNOME's, or the
//! `*_proxy` variables), and a failure is told apart: rate limited, the
//! clock is wrong, or no connection ([`Problem`]).

use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gio::prelude::*;
use serde_json::Value;
use ureq::ResponseExt;

/// The repository releases come from.
pub const REPOSITORY: &str = "m-umair-khan-dev/steward";

/// GitHub's "latest release" address (drafts and pre-releases left out).
pub fn latest_url() -> String {
    format!("https://api.github.com/repos/{REPOSITORY}/releases/latest")
}

/// The same release's web page, the fallback when the API fails: it
/// redirects to `.../releases/tag/v<version>`.
pub fn latest_page_url() -> String {
    format!("https://github.com/{REPOSITORY}/releases/latest")
}

/// Pivot's own repository (PX-T02, ADR 0030), where the Extensions page
/// installs Pivot from. Its final name is the owner's to settle.
pub const PIVOT_REPOSITORY: &str = "m-umair-khan-dev/pivot";

/// GitHub's latest release of Pivot, and its web page (the fallback).
pub fn pivot_latest_url() -> String {
    format!("https://api.github.com/repos/{PIVOT_REPOSITORY}/releases/latest")
}

pub fn pivot_latest_page_url() -> String {
    format!("https://github.com/{PIVOT_REPOSITORY}/releases/latest")
}

/// The .deb of `package` for Ubuntu `ubuntu` in a release
/// (`pivot_0.2.0-1~ubuntu26.10_amd64.deb`), with the release's
/// SHA256SUMS. Another package's .deb in the same release is not taken.
pub fn pick_deb(release: &Release, package: &str, ubuntu: &str) -> Option<(Asset, Asset)> {
    let prefix = format!("{package}_");
    let tag = format!("ubuntu{ubuntu}_");
    let find = |test: &dyn Fn(&str) -> bool| release.assets.iter().find(|a| test(&a.name)).cloned();
    let deb = find(&|n| n.starts_with(&prefix) && n.ends_with("_amd64.deb") && n.contains(&tag))?;
    let sums = find(&|n| n == "SHA256SUMS")?;
    Some((deb, sums))
}

/// Why a check found no release. The dialog shows one plain message for
/// now; the reason is logged and kept in the app's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// GitHub is limiting requests from this network; it allows them again
    /// after this many seconds, when it says.
    RateLimited { retry_after: Option<u64> },
    /// The computer's clock is so far off that GitHub's certificate looks
    /// expired or not yet valid.
    Clock,
    /// No connection: no network, a name that does not resolve, refused,
    /// timed out, or a proxy that does not answer.
    Offline,
    /// Anything else: an unexpected answer.
    Other(String),
}

impl Problem {
    /// A stable name for the app's state: "rate-limited", "clock",
    /// "offline" or "other".
    pub fn id(&self) -> &'static str {
        match self {
            Problem::RateLimited { .. } => "rate-limited",
            Problem::Clock => "clock",
            Problem::Offline => "offline",
            Problem::Other(_) => "other",
        }
    }

    /// Whole minutes until GitHub allows requests again, when known.
    pub fn retry_minutes(&self) -> Option<u64> {
        match self {
            Problem::RateLimited {
                retry_after: Some(seconds),
            } => Some(seconds.div_ceil(60).max(1)),
            _ => None,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::RateLimited {
                retry_after: Some(s),
            } => {
                write!(f, "GitHub is limiting requests from this network for {s} s")
            }
            Problem::RateLimited { retry_after: None } => {
                write!(f, "GitHub is limiting requests from this network")
            }
            Problem::Clock => write!(f, "the computer's clock is wrong"),
            Problem::Offline => write!(f, "no connection"),
            Problem::Other(text) => write!(f, "{text}"),
        }
    }
}

/// How this copy of Steward was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edition {
    /// The .deb for one Ubuntu release ("24.04", "26.04", "26.10").
    Deb(String),
    Flatpak,
    Snap,
    /// The Arch package (steward-file-manager), for Arch Linux and the
    /// systems based on it.
    Arch,
    /// Built from source: no packaged updates to offer.
    Source,
}

impl Edition {
    /// From the build's own label (`STEWARD_EDITION`: "ubuntu-24.04",
    /// "flatpak", "snap", "arch"); a sandbox seen at run time wins, since the same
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
            "arch" => Edition::Arch,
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
            Edition::Arch => "arch".into(),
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
        Edition::Arch => {
            // steward-file-manager-1.15.0-1-x86_64.pkg.tar.zst
            let package = find(&|n| n.ends_with("-x86_64.pkg.tar.zst"))?;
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

/// The release's "What's new" section as plain sentences, for the dialog:
/// Markdown marks, links and images taken out, at most `limit`. Only that
/// section: the rest of a release's text is the install steps and the
/// pull requests for contributors, which are not for the person updating
/// (docs/release/releasing.md). A release without the section shows no list.
pub fn highlights(notes: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in notes.lines() {
        let line = line.trim();
        if let Some(heading) = line.strip_prefix("## ") {
            let heading = heading.to_lowercase().replace('’', "'");
            inside = heading.starts_with("what's new");
            continue;
        }
        if !inside {
            continue;
        }
        let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) else {
            continue;
        };
        let text = tidy(&plain(item));
        if !text.is_empty() {
            out.push(text);
        }
        if out.len() == limit {
            break;
        }
    }
    out
}

/// A line of GitHub's generated notes, as a person would write it: no task
/// ID in front ("P14-T18: rows can be dragged") and no "by @someone in
/// https://…/pull/77" after.
fn tidy(text: &str) -> String {
    let mut text = text.trim();
    if let Some(at) = text.rfind(" by @")
        && text[at..].contains(" in https://")
    {
        text = text[..at].trim_end();
    }
    if let Some((id, rest)) = text.split_once(": ")
        && let Some((phase, task)) = id.split_once("-T")
        && phase.len() > 1
        && phase.starts_with(|c: char| c.is_ascii_uppercase())
        && phase[1..].chars().all(|c| c.is_ascii_digit())
        && !task.is_empty()
        && task.chars().all(|c| c.is_ascii_digit())
    {
        text = rest.trim_start();
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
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

/// The proxy the system would use for `url`: GNOME's setting through GIO
/// (which also reads the `*_proxy` variables, and asks the portal inside a
/// Flatpak). `None` for a direct connection, or a proxy the client cannot
/// use, which leaves ureq's own reading of the variables.
fn proxy_for(url: &str) -> Option<ureq::Proxy> {
    let found = gio::ProxyResolver::default()
        .lookup(url, gio::Cancellable::NONE)
        .ok()?;
    found
        .iter()
        .map(|p| p.as_str())
        .find(|p| *p != "direct://")
        .and_then(|p| ureq::Proxy::new(p).ok())
}

/// A client for `url`. `lenient` returns every answer, so the caller can
/// read a refusal's headers (GitHub's rate limit); otherwise an answer
/// other than 2xx is an error.
pub(crate) fn agent(url: &str, timeout: Duration, lenient: bool) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(10)
        .http_status_as_error(!lenient)
        .user_agent(concat!("Steward/", env!("CARGO_PKG_VERSION")));
    if let Some(proxy) = proxy_for(url) {
        config = config.proxy(Some(proxy));
    }
    config.build().into()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What a failed request means for the person.
pub fn classify(error: &ureq::Error) -> Problem {
    use rustls::CertificateError as C;
    let clock = |e: &rustls::Error| {
        matches!(
            e,
            rustls::Error::InvalidCertificate(
                C::Expired
                    | C::ExpiredContext { .. }
                    | C::NotValidYet
                    | C::NotValidYetContext { .. }
            )
        )
    };
    match error {
        ureq::Error::Rustls(e) if clock(e) => Problem::Clock,
        ureq::Error::Io(e)
            if e.get_ref()
                .and_then(|inner| inner.downcast_ref::<rustls::Error>())
                .is_some_and(clock) =>
        {
            Problem::Clock
        }
        ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::Timeout(_)
        | ureq::Error::Io(_)
        | ureq::Error::ConnectProxyFailed(_) => Problem::Offline,
        ureq::Error::StatusCode(code) => Problem::Other(format!("http status: {code}")),
        other => Problem::Other(other.to_string()),
    }
}

/// What a refused answer means: GitHub's rate limit (403 with no requests
/// left, or 429), with the wait it names, or something else.
pub fn status_problem(status: u16, header: impl Fn(&str) -> Option<String>, now: u64) -> Problem {
    let number = |name: &str| header(name).and_then(|v| v.trim().parse::<u64>().ok());
    let exhausted = number("x-ratelimit-remaining") == Some(0);
    if status == 429 || (status == 403 && (exhausted || header("retry-after").is_some())) {
        let retry_after = number("retry-after")
            .or_else(|| number("x-ratelimit-reset").map(|reset| reset.saturating_sub(now)));
        return Problem::RateLimited { retry_after };
    }
    Problem::Other(format!("http status: {status}"))
}

/// GETs `url` and returns its body as text, or why not.
fn get_text(
    url: &str,
    timeout: Duration,
    accept: Option<&str>,
    limit: u64,
) -> Result<(String, String), Problem> {
    let mut request = agent(url, timeout, true).get(url);
    if let Some(accept) = accept {
        request = request.header("Accept", accept);
    }
    let mut response = request.call().map_err(|e| classify(&e))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        let headers = response.headers().clone();
        let header = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        return Err(status_problem(status, header, unix_now()));
    }
    let landed = response.get_uri().to_string();
    let text = response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_string()
        .map_err(|e| classify(&e))?;
    Ok((text, landed))
}

/// The newest release: from GitHub's API, or, when that fails for any
/// reason but the clock, from the release's web page (`page`, if given).
/// A failure reports the API's reason, which says the most.
pub fn check(api: &str, page: Option<&str>) -> Result<Release, Problem> {
    match fetch_latest(api) {
        Ok(release) => Ok(release),
        Err(Problem::Clock) => Err(Problem::Clock),
        Err(first) => match page {
            Some(page) => fetch_from_page(page).map_err(|_| first),
            None => Err(first),
        },
    }
}

/// Asks `url` (GitHub's latest-release address, or a test server's) for
/// the newest release.
pub fn fetch_latest(url: &str) -> Result<Release, Problem> {
    let (text, _) = get_text(
        url,
        Duration::from_secs(20),
        Some("application/vnd.github+json"),
        4 * 1024 * 1024,
    )?;
    let json: Value = serde_json::from_str(&text).map_err(|e| Problem::Other(e.to_string()))?;
    parse_release(&json).ok_or_else(|| Problem::Other("no release in the answer".to_string()))
}

/// The newest release from its web page, without the API: the page
/// redirects to `<base>/releases/tag/<tag>`, and the files are those the
/// release's `SHA256SUMS` lists (the .debs) plus the Flatpak, whose name and
/// `.sha256` follow the release's naming. No date or notes: the dialog
/// links to the page instead.
pub fn fetch_from_page(url: &str) -> Result<Release, Problem> {
    let (_, landed) = get_text(url, Duration::from_secs(20), None, 8 * 1024 * 1024)?;
    let (version, page, download) = release_from_address(&landed)
        .ok_or_else(|| Problem::Other(format!("no release at {landed}")))?;
    let (sums, _) = get_text(
        &format!("{download}SHA256SUMS"),
        Duration::from_secs(20),
        None,
        1024 * 1024,
    )?;
    Ok(release_from_sums(&version, &page, &download, &sums))
}

/// `<base>/releases/tag/v1.7.0` as (version, page, download folder).
pub fn release_from_address(address: &str) -> Option<(String, String, String)> {
    let address = address.split(['?', '#']).next().unwrap_or(address);
    let (base, tag) = address.rsplit_once("/releases/tag/")?;
    let tag = tag.trim_end_matches('/');
    let version = tag.trim_start_matches('v').to_string();
    parts(&version)?;
    if tag.contains('/') {
        return None;
    }
    Some((
        version,
        address.to_string(),
        format!("{base}/releases/download/{tag}/"),
    ))
}

/// A release made from its `SHA256SUMS` (see [`fetch_from_page`]).
pub fn release_from_sums(version: &str, page: &str, download: &str, sums: &str) -> Release {
    let asset = |name: &str| Asset {
        name: name.to_string(),
        url: format!("{download}{name}"),
        size: 0,
    };
    let mut assets: Vec<Asset> = sums
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|name| name.trim_start_matches('*'))
        .filter(|name| !name.is_empty() && !name.contains(['/', '\\']))
        .map(asset)
        .collect();
    assets.push(asset("SHA256SUMS"));
    let flatpak = format!("steward_{version}_x86_64.flatpak");
    assets.push(asset(&format!("{flatpak}.sha256")));
    assets.push(asset(&flatpak));
    // The Arch package, also with its own sum (always release 1 of a version).
    let arch = format!("steward-file-manager-{version}-1-x86_64.pkg.tar.zst");
    assets.push(asset(&format!("{arch}.sha256")));
    assets.push(asset(&arch));
    Release {
        version: version.to_string(),
        page: page.to_string(),
        published: String::new(),
        notes: String::new(),
        assets,
    }
}

/// Reads a small text file from `url` (a checksum list).
pub fn fetch_text(url: &str) -> Result<String, String> {
    agent(url, Duration::from_secs(30), false)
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
    let mut response = agent(&asset.url, Duration::from_secs(600), false)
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
    fn pivots_deb_for_this_release_only() {
        let r = release(&[
            "steward_1.7.0-1~ubuntu26.10_amd64.deb",
            "pivot_1.7.0-1~ubuntu24.04_amd64.deb",
            "pivot_1.7.0-1~ubuntu26.10_amd64.deb",
            "SHA256SUMS",
        ]);
        let (deb, sums) = pick_deb(&r, "pivot", "26.10").unwrap();
        assert_eq!(deb.name, "pivot_1.7.0-1~ubuntu26.10_amd64.deb");
        assert_eq!(sums.name, "SHA256SUMS");
        assert!(
            pick_deb(&r, "pivot", "26.04").is_none(),
            "no package for that release"
        );
        let unsummed = release(&["pivot_1.7.0-1~ubuntu26.10_amd64.deb"]);
        assert!(
            pick_deb(&unsummed, "pivot", "26.10").is_none(),
            "nothing without checksums"
        );
        let other = release(&["pivotal_1.7.0-1~ubuntu26.10_amd64.deb", "SHA256SUMS"]);
        assert!(
            pick_deb(&other, "pivot", "26.10").is_none(),
            "another package"
        );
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
        assert_eq!(Edition::detect(None, Some("arch")), Edition::Arch);
        assert_eq!(Edition::Arch.id(), "arch");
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
            "steward-file-manager-1.7.0-1-x86_64.pkg.tar.zst",
            "steward-file-manager-1.7.0-1-x86_64.pkg.tar.zst.sha256",
        ]);
        let name = |e: &Edition| pick(&r, e).map(|(p, s)| (p.name, s.name));
        assert_eq!(
            name(&Edition::Arch),
            Some((
                "steward-file-manager-1.7.0-1-x86_64.pkg.tar.zst".into(),
                "steward-file-manager-1.7.0-1-x86_64.pkg.tar.zst.sha256".into()
            ))
        );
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
        let notes = "## What's new in Steward 1.7.0\n\nIntro.\n\n- **Check for Updates** in the menu\n* Fixed `Ctrl+W` on a [pinned tab](https://x.invalid/1)\n- ![shot](https://x.invalid/a.png) Faster folders\n- \n- Four\n- Five";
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
    fn highlights_are_only_whats_new() {
        // A release's text as the Release workflow writes it (P14-T52): the
        // install steps and the pull requests are not for the dialog.
        let notes = "## What's new in Steward 1.15.0\n\nA line.\n\n- **Two panes**: a close button\n\n## Install\n\n- Download the file\n\n## For contributors\n\n* P14-T51: Close the second pane by @x in https://github.com/o/r/pull/116";
        assert_eq!(highlights(notes, 8), vec!["Two panes: a close button"]);
        // Before 1.15, a release's text was GitHub's list of pull requests.
        let old = "## Install\n\nSteps.\n\n## What's Changed\n* P6-T33: Every review on the home page by @x in https://github.com/o/r/pull/106";
        assert!(highlights(old, 8).is_empty());
    }

    #[test]
    fn highlights_drop_task_ids_and_authors() {
        let notes = "## What’s New\n* P14-T18: rows in the List view can be dragged by @someone in https://github.com/o/r/pull/77\n* Tests wait for what a person waits for by @someone in https://github.com/o/r/pull/82\n* P2: keep this";
        assert_eq!(
            highlights(notes, 5),
            vec![
                "Rows in the List view can be dragged",
                "Tests wait for what a person waits for",
                "P2: keep this"
            ]
        );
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

    #[test]
    fn a_rate_limit_is_told_apart_with_its_wait() {
        let headers = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        let now = 1_000_000;
        // The hourly limit: 403, nothing left, a reset time.
        let limited = status_problem(
            403,
            headers(&[
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", "1001500"),
            ]),
            now,
        );
        assert_eq!(
            limited,
            Problem::RateLimited {
                retry_after: Some(1500)
            }
        );
        assert_eq!(limited.retry_minutes(), Some(25));
        assert_eq!(limited.id(), "rate-limited");
        // The secondary limit: Retry-After in seconds wins.
        assert_eq!(
            status_problem(429, headers(&[("retry-after", "30")]), now),
            Problem::RateLimited {
                retry_after: Some(30)
            }
        );
        assert_eq!(
            Problem::RateLimited {
                retry_after: Some(30)
            }
            .retry_minutes(),
            Some(1)
        );
        // A reset already past waits no time; no headers, no wait known.
        assert_eq!(
            status_problem(
                403,
                headers(&[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "5")]),
                now
            ),
            Problem::RateLimited {
                retry_after: Some(0)
            }
        );
        assert_eq!(
            status_problem(429, headers(&[]), now),
            Problem::RateLimited { retry_after: None }
        );
        // A 403 with requests left is a refusal, not the limit.
        assert_eq!(
            status_problem(403, headers(&[("x-ratelimit-remaining", "12")]), now).id(),
            "other"
        );
        assert_eq!(status_problem(502, headers(&[]), now).id(), "other");
    }

    #[test]
    fn connection_failures_and_a_wrong_clock() {
        use rustls::CertificateError as C;
        assert_eq!(classify(&ureq::Error::HostNotFound), Problem::Offline);
        assert_eq!(classify(&ureq::Error::ConnectionFailed), Problem::Offline);
        assert_eq!(
            classify(&ureq::Error::ConnectProxyFailed("no".into())),
            Problem::Offline
        );
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert_eq!(classify(&ureq::Error::Io(refused)), Problem::Offline);
        for cert in [C::Expired, C::NotValidYet] {
            let tls = rustls::Error::InvalidCertificate(cert);
            assert_eq!(classify(&ureq::Error::Rustls(tls.clone())), Problem::Clock);
            // rustls inside an I/O error, as a handshake reports it.
            let io = std::io::Error::new(std::io::ErrorKind::InvalidData, tls);
            assert_eq!(classify(&ureq::Error::Io(io)), Problem::Clock);
        }
        let other = rustls::Error::InvalidCertificate(C::UnknownIssuer);
        assert_eq!(classify(&ureq::Error::Rustls(other)).id(), "other");
    }

    #[test]
    fn the_release_page_address_gives_version_and_files() {
        let (version, page, download) =
            release_from_address("https://github.com/o/steward/releases/tag/v1.7.0").unwrap();
        assert_eq!(version, "1.7.0");
        assert_eq!(page, "https://github.com/o/steward/releases/tag/v1.7.0");
        assert_eq!(
            download,
            "https://github.com/o/steward/releases/download/v1.7.0/"
        );
        assert_eq!(
            release_from_address("http://127.0.0.1:9/r/releases/tag/v2.0.1/?x=1")
                .unwrap()
                .0,
            "2.0.1"
        );
        // Not a release: the list page, a pre-release, something deeper.
        assert!(release_from_address("https://github.com/o/steward/releases").is_none());
        assert!(
            release_from_address("https://github.com/o/steward/releases/tag/v1.8.0-rc1").is_none()
        );
        assert!(
            release_from_address("https://github.com/o/steward/releases/tag/v1.8.0/x").is_none()
        );

        let sums = "a  steward_1.8.0-1.ubuntu24.04_amd64.deb\nb  steward_1.8.0-1.ubuntu26.10_amd64.deb\n\nc *../evil\n";
        let release = release_from_sums("1.8.0", "P", "https://d/", sums);
        assert_eq!(release.version, "1.8.0");
        assert!(release.published.is_empty() && release.notes.is_empty());
        assert!(
            release.assets.iter().all(|a| a.name != "../evil"),
            "no paths"
        );
        let (deb, deb_sums) = pick(&release, &Edition::Deb("24.04".into())).unwrap();
        assert_eq!(deb.url, "https://d/steward_1.8.0-1.ubuntu24.04_amd64.deb");
        assert_eq!(deb_sums.url, "https://d/SHA256SUMS");
        assert!(
            pick(&release, &Edition::Deb("26.04".into())).is_none(),
            "only listed files"
        );
        let (flatpak, flatpak_sums) = pick(&release, &Edition::Flatpak).unwrap();
        assert_eq!(flatpak.name, "steward_1.8.0_x86_64.flatpak");
        assert_eq!(
            flatpak_sums.url,
            "https://d/steward_1.8.0_x86_64.flatpak.sha256"
        );
        let (arch, arch_sums) = pick(&release, &Edition::Arch).unwrap();
        assert_eq!(arch.name, "steward-file-manager-1.8.0-1-x86_64.pkg.tar.zst");
        assert_eq!(
            arch_sums.url,
            "https://d/steward-file-manager-1.8.0-1-x86_64.pkg.tar.zst.sha256"
        );
    }
}
