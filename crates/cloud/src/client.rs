// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Talking to Microsoft Graph: authenticated requests with retries,
//! token refresh, uploads and downloads. Blocking; the daemon runs it on
//! worker threads.
//!
//! Security rules (ADR 0017):
//! - HTTPS only. The bearer token is attached only to requests for the
//!   Graph host; pre-authenticated URLs (upload sessions, download
//!   redirects, preview images) are fetched without it.
//! - Redirects are never followed automatically, so a token can never be
//!   carried to another host; a download's redirect is fetched by hand,
//!   without the token.
//! - Tokens, codes and pre-authenticated URLs never appear in errors or
//!   logs.
//! - `STEWARD_GRAPH_BASE` and `STEWARD_LOGIN_BASE` point it at the fake
//!   server in the end-to-end tests; they exist only in test builds.

use std::io::{Read, Write};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Value, json};

use crate::auth::{self, Tokens};
use crate::backoff;
use crate::graph::{self, DeltaPage, DriveItem};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// An HTTP status with Microsoft's message.
    Status(u16, String),
    Network(String),
    /// Signed out, or the sign-in no longer works: ask again.
    SignIn(String),
    Cancelled,
    /// The file being sent is no longer the one the upload began with.
    Changed,
}

/// What a refusal because of someone else's lock (423) reads as.
pub const IN_USE: &str = "in use by someone else";

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Status(423, _) => write!(f, "{IN_USE}"),
            Error::Status(code, message) => write!(f, "{message} ({code})"),
            Error::Network(message) => write!(f, "network: {message}"),
            Error::SignIn(message) => write!(f, "sign-in needed: {message}"),
            Error::Cancelled => write!(f, "cancelled"),
            Error::Changed => write!(f, "the file changed while it was being sent"),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Test builds may talk to the fake server over plain HTTP on localhost.
const TESTING: bool = cfg!(feature = "e2e");

fn override_or(name: &str, default: &str) -> String {
    if TESTING && let Ok(value) = std::env::var(name) {
        return value;
    }
    default.to_string()
}

pub fn graph_base() -> String {
    override_or("STEWARD_GRAPH_BASE", graph::BASE)
}

/// Microsoft's sign-in address: the directory set at build time
/// (`STEWARD_ONEDRIVE_TENANT`: a tenant id for a single-tenant
/// registration), or `common`.
pub fn login_base() -> String {
    login_base_for(None)
}

/// The sign-in address for an account: its own directory when it signed in
/// with the user's own app registration (a tenant id or domain), otherwise
/// the build's. Anything but a plain id becomes `common` (auth::authority_for).
pub fn login_base_for(tenant: Option<&str>) -> String {
    let tenant = tenant
        .filter(|t| !t.is_empty())
        .or(option_env!("STEWARD_ONEDRIVE_TENANT"))
        .unwrap_or("common");
    override_or("STEWARD_LOGIN_BASE", &auth::authority_for(tenant))
}

/// `scheme://host[:port]` of a URL, lower-cased.
fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    if host.is_empty() || host.contains('@') {
        return None;
    }
    Some(format!(
        "{}://{}",
        scheme.to_ascii_lowercase(),
        host.to_ascii_lowercase()
    ))
}

/// Whether a URL may be fetched at all: HTTPS (or, in test builds, the
/// fake server on localhost).
fn allowed(url: &str) -> bool {
    match origin(url) {
        Some(o) if o.starts_with("https://") => true,
        Some(o) => {
            TESTING && (o.starts_with("http://127.0.0.1") || o.starts_with("http://localhost"))
        }
        None => false,
    }
}

/// Whether the bearer token may go to this URL: only to the Graph host.
fn may_carry_token(url: &str) -> bool {
    allowed(url) && origin(url).is_some() && origin(url) == origin(&graph_base())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .http_status_as_error(false)
        .https_only(!TESTING)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .user_agent(concat!("Steward/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn retry_after(response: &ureq::http::Response<ureq::Body>) -> Option<u64> {
    response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok())
}

fn network_kind(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Timeout(_) => "timed out".into(),
        ureq::Error::HostNotFound => "no connection (host not found)".into(),
        ureq::Error::ConnectionFailed => "no connection".into(),
        ureq::Error::Io(e) => format!("connection: {}", e.kind()),
        ureq::Error::Tls(_) => "secure connection failed".into(),
        _ => "request failed".into(),
    }
}

fn error_message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| body.chars().take(200).collect())
}

/// Trades a code or refresh token for tokens at a sign-in address
/// (`login_base_for`).
pub fn token_request(login: &str, body: &str, now: i64) -> Result<Tokens> {
    let url = format!("{login}/token");
    if !allowed(&url) {
        return Err(Error::Network("refused: not an HTTPS address".into()));
    }
    let mut response = agent()
        .post(&url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body)
        .map_err(|e| Error::Network(network_kind(&e)))?;
    let text = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .map_err(|e| Error::Network(network_kind(&e)))?;
    Tokens::from_response(&text, now).map_err(Error::SignIn)
}

fn escaped(name: &str) -> String {
    percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// What an upload becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A new version of an item, only if it is still the version `etag`.
    Item { id: String, etag: Option<String> },
    /// A new item: refused (409) if the name is taken by now.
    New { parent: String, name: String },
}

impl Target {
    fn address(&self, drive_id: &str) -> String {
        match self {
            Target::Item { id, .. } => format!("/drives/{drive_id}/items/{id}"),
            Target::New { parent, name } => {
                format!("/drives/{drive_id}/items/{parent}:/{}:", escaped(name))
            }
        }
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        match self {
            Target::Item { etag: Some(e), .. } => vec![("If-Match", e.clone())],
            _ => Vec::new(),
        }
    }
}

/// A Graph client for one account.
pub struct Client {
    agent: ureq::Agent,
    client_id: String,
    /// The sign-in address its tokens are refreshed at.
    login: String,
    tokens: Mutex<Tokens>,
    /// Called with a rotated refresh token, to save it in the keyring.
    on_refresh: Box<dyn Fn(&str) + Send + Sync>,
    now: fn() -> i64,
    /// KB/s caps; 0 is unlimited.
    pub upload_limit: u32,
    pub download_limit: u32,
}

/// A request body.
enum Body<'a> {
    None,
    Json(Value),
    Bytes(&'a [u8], Option<String>),
}

impl Client {
    pub fn new(
        client_id: String,
        tokens: Tokens,
        on_refresh: Box<dyn Fn(&str) + Send + Sync>,
        now: fn() -> i64,
    ) -> Self {
        Self {
            agent: agent(),
            client_id,
            login: login_base(),
            tokens: Mutex::new(tokens),
            on_refresh,
            now,
            upload_limit: 0,
            download_limit: 0,
        }
    }

    /// Refreshes at this directory's sign-in address (an account that uses
    /// its own app registration in its own directory).
    pub fn with_tenant(mut self, tenant: Option<&str>) -> Self {
        self.login = login_base_for(tenant);
        self
    }

    fn access_token(&self, force: bool) -> Result<String> {
        let mut tokens = self.tokens.lock().expect("not poisoned");
        let now = (self.now)();
        if force || tokens.needs_refresh(now) {
            let refresh = tokens
                .refresh
                .clone()
                .ok_or_else(|| Error::SignIn("no refresh token".into()))?;
            let body = auth::refresh_request(&self.client_id, &refresh);
            let fresh = token_request(&self.login, &body, now)?;
            if let Some(rotated) = &fresh.refresh {
                (self.on_refresh)(rotated);
            }
            *tokens = Tokens {
                refresh: fresh.refresh.clone().or(Some(refresh)),
                ..fresh
            };
        }
        Ok(tokens.access.clone())
    }

    fn url(path_or_url: &str) -> String {
        if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
            path_or_url.to_string()
        } else {
            format!("{}{path_or_url}", graph_base())
        }
    }

    /// Sends a request with retries and one forced token refresh on 401.
    fn send(
        &self,
        method: &str,
        path_or_url: &str,
        body: Body<'_>,
        headers: &[(&str, String)],
        authenticated: bool,
    ) -> Result<ureq::http::Response<ureq::Body>> {
        let url = Self::url(path_or_url);
        if !allowed(&url) {
            return Err(Error::Network("refused: not an HTTPS address".into()));
        }
        if authenticated && !may_carry_token(&url) {
            return Err(Error::Network(
                "refused: sign-in is only sent to Microsoft Graph".into(),
            ));
        }
        let mut refreshed = false;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut builder = ureq::http::Request::builder().method(method).uri(&url);
            if authenticated {
                builder = builder.header(
                    "Authorization",
                    format!("Bearer {}", self.access_token(false)?),
                );
            }
            for (k, v) in headers {
                builder = builder.header(*k, v.as_str());
            }
            let result = match &body {
                Body::None => self.agent.run(
                    builder
                        .body(())
                        .map_err(|e| Error::Network(e.to_string()))?,
                ),
                Body::Json(value) => {
                    let text = value.to_string();
                    self.agent.run(
                        builder
                            .header("Content-Type", "application/json")
                            .body(text)
                            .map_err(|e| Error::Network(e.to_string()))?,
                    )
                }
                Body::Bytes(bytes, content_type) => {
                    if let Some(ct) = content_type {
                        builder = builder.header("Content-Type", ct.as_str());
                    }
                    self.agent.run(
                        builder
                            .body(bytes.to_vec())
                            .map_err(|e| Error::Network(e.to_string()))?,
                    )
                }
            };
            match result {
                Ok(mut response) => {
                    let status = response.status().as_u16();
                    if status == 401 && authenticated && !refreshed {
                        refreshed = true;
                        self.access_token(true)?;
                        continue;
                    }
                    if backoff::retryable(status) && attempt < backoff::MAX_ATTEMPTS {
                        std::thread::sleep(backoff::delay(attempt, retry_after(&response), 0.5));
                        continue;
                    }
                    if status >= 400 {
                        let text = response.body_mut().read_to_string().unwrap_or_default();
                        if status == 401 {
                            return Err(Error::SignIn(error_message(&text)));
                        }
                        return Err(Error::Status(status, error_message(&text)));
                    }
                    return Ok(response);
                }
                Err(_) if attempt < backoff::NETWORK_ATTEMPTS => {
                    std::thread::sleep(backoff::delay(attempt, None, 0.5));
                }
                // The error text can quote the URL (an upload session's URL
                // is a credential): report only its kind.
                Err(error) => return Err(Error::Network(network_kind(&error))),
            }
        }
    }

    fn json(
        &self,
        method: &str,
        path: &str,
        body: Body<'_>,
        headers: &[(&str, String)],
    ) -> Result<Value> {
        let mut response = self.send(method, path, body, headers, true)?;
        if response.status().as_u16() == 204 {
            return Ok(Value::Null);
        }
        let text = response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| Error::Network(e.to_string()))?;
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|e| Error::Network(format!("bad answer: {e}")))
    }

    /// Graph answers a content request with a redirect to a
    /// pre-authenticated download address: fetch it without the token.
    fn follow(
        &self,
        response: ureq::http::Response<ureq::Body>,
        headers: &[(&str, String)],
    ) -> Result<ureq::http::Response<ureq::Body>> {
        let mut response = response;
        for _ in 0..5 {
            if !response.status().is_redirection() {
                return Ok(response);
            }
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error::Network("a redirect without an address".into()))?
                .to_string();
            response = self.send("GET", &location, Body::None, headers, false)?;
        }
        Err(Error::Network("too many redirects".into()))
    }

    /// Sets the modification time OneDrive keeps for an item (uploads keep
    /// the file's own time, so both sides agree).
    pub fn set_mtime(&self, drive_id: &str, item_id: &str, mtime: i64) -> Result<DriveItem> {
        let body =
            json!({ "fileSystemInfo": { "lastModifiedDateTime": crate::time::format(mtime) } });
        Self::item(self.json(
            "PATCH",
            &format!("/drives/{drive_id}/items/{item_id}"),
            Body::Json(body),
            &[],
        )?)
    }

    pub fn get(&self, path: &str) -> Result<Value> {
        self.json("GET", path, Body::None, &[])
    }

    /// One item as it is now.
    pub fn item_by_id(&self, drive_id: &str, item_id: &str) -> Result<DriveItem> {
        Self::item(self.get(&format!("/drives/{drive_id}/items/{item_id}"))?)
    }

    /// The item with this name in a folder, if there is one.
    pub fn item_by_name(
        &self,
        drive_id: &str,
        parent_id: &str,
        name: &str,
    ) -> Result<Option<DriveItem>> {
        match self.get(&format!(
            "/drives/{drive_id}/items/{parent_id}:/{}",
            escaped(name)
        )) {
            Ok(value) => Self::item(value).map(Some),
            Err(Error::Status(404, _)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn item(value: Value) -> Result<DriveItem> {
        serde_json::from_value(value).map_err(|e| Error::Network(format!("bad item: {e}")))
    }

    // --- account ----------------------------------------------------------------------------

    /// `/me`: display name and email.
    pub fn me(&self) -> Result<Value> {
        self.get("/me")
    }

    /// The account's drive: id, type (personal or business) and quota.
    pub fn my_drive(&self) -> Result<Value> {
        self.get("/me/drive")
    }

    pub fn drive(&self, drive_id: &str) -> Result<Value> {
        self.get(&format!("/drives/{drive_id}"))
    }

    // --- changes ----------------------------------------------------------------------------

    pub fn delta_page(&self, url: &str) -> Result<DeltaPage> {
        let value = self.get(url)?;
        serde_json::from_value(value).map_err(|e| Error::Network(format!("bad change list: {e}")))
    }

    /// Every change since `saved` (or everything), and the link for next time.
    /// A `410 Gone` means the saved link expired: the caller starts over.
    pub fn delta_all(
        &self,
        drive_id: &str,
        saved: Option<&str>,
    ) -> Result<(Vec<DriveItem>, String)> {
        let mut url = match saved {
            Some(link) => link.to_string(),
            None => format!("{}/drives/{drive_id}/root/delta", graph_base()),
        };
        let mut items = Vec::new();
        loop {
            let page = self.delta_page(&url)?;
            items.extend(page.value);
            if let Some(next) = page.next_link {
                url = next;
            } else {
                return Ok((items, page.delta_link.unwrap_or_default()));
            }
        }
    }

    // --- items ------------------------------------------------------------------------------

    pub fn children(&self, drive_id: &str, item_id: &str) -> Result<Vec<DriveItem>> {
        let mut url = format!("/drives/{drive_id}/items/{item_id}/children?$top=500");
        let mut out = Vec::new();
        loop {
            let value = self.get(&url)?;
            for v in value["value"].as_array().cloned().unwrap_or_default() {
                out.push(Self::item(v)?);
            }
            match value["@odata.nextLink"].as_str() {
                Some(next) => url = next.to_string(),
                None => return Ok(out),
            }
        }
    }

    pub fn create_folder(&self, drive_id: &str, parent_id: &str, name: &str) -> Result<DriveItem> {
        Self::item(self.json(
            "POST",
            &format!("/drives/{drive_id}/items/{parent_id}/children"),
            Body::Json(
                json!({ "name": name, "folder": {}, "@microsoft.graph.conflictBehavior": "fail" }),
            ),
            &[],
        )?)
    }

    /// Moves and/or renames; `if_match` is the eTag last seen.
    pub fn move_item(
        &self,
        drive_id: &str,
        item_id: &str,
        new_parent: Option<&str>,
        new_name: Option<&str>,
        if_match: Option<&str>,
    ) -> Result<DriveItem> {
        let mut body = json!({});
        if let Some(parent) = new_parent {
            body["parentReference"] = json!({ "id": parent });
        }
        if let Some(name) = new_name {
            body["name"] = json!(name);
        }
        let headers: Vec<(&str, String)> = if_match
            .map(|e| vec![("If-Match", e.to_string())])
            .unwrap_or_default();
        Self::item(self.json(
            "PATCH",
            &format!("/drives/{drive_id}/items/{item_id}"),
            Body::Json(body),
            &headers,
        )?)
    }

    /// Deletes (into OneDrive's recycle bin).
    pub fn delete(&self, drive_id: &str, item_id: &str, if_match: Option<&str>) -> Result<()> {
        let headers: Vec<(&str, String)> = if_match
            .map(|e| vec![("If-Match", e.to_string())])
            .unwrap_or_default();
        match self.json(
            "DELETE",
            &format!("/drives/{drive_id}/items/{item_id}"),
            Body::None,
            &headers,
        ) {
            Ok(_) | Err(Error::Status(404, _)) => Ok(()),
            Err(e) => Err(e),
        }
    }

    // --- transfers --------------------------------------------------------------------------

    fn pace(limit_kbps: u32, bytes: usize, started: std::time::Instant) {
        if limit_kbps == 0 {
            return;
        }
        let wanted = Duration::from_secs_f64(bytes as f64 / (f64::from(limit_kbps) * 1024.0));
        if let Some(rest) = wanted.checked_sub(started.elapsed()) {
            std::thread::sleep(rest);
        }
    }

    /// Downloads an item's content into `out` (optionally a byte range),
    /// checking `cancelled` between blocks. Returns the bytes written.
    pub fn download(
        &self,
        drive_id: &str,
        item_id: &str,
        range: Option<(u64, u64)>,
        out: &mut dyn Write,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<u64> {
        let headers: Vec<(&str, String)> = range
            .map(|(a, b)| vec![("Range", format!("bytes={a}-{b}"))])
            .unwrap_or_default();
        let mut response = self.follow(
            self.send(
                "GET",
                &format!("/drives/{drive_id}/items/{item_id}/content"),
                Body::None,
                &headers,
                true,
            )?,
            &headers,
        )?;
        let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
        let mut buf = vec![0u8; 256 * 1024];
        let mut total = 0u64;
        let started = std::time::Instant::now();
        loop {
            if cancelled() {
                return Err(Error::Cancelled);
            }
            let n = reader
                .read(&mut buf)
                .map_err(|e| Error::Network(e.to_string()))?;
            if n == 0 {
                return Ok(total);
            }
            out.write_all(&buf[..n])
                .map_err(|e| Error::Network(e.to_string()))?;
            total += n as u64;
            Self::pace(self.download_limit, total as usize, started);
        }
    }

    /// Uploads a small file (up to 4 MB) in one request.
    pub fn upload_small(&self, drive_id: &str, to: &Target, bytes: &[u8]) -> Result<DriveItem> {
        let mut path = format!("{}/content", to.address(drive_id));
        if let Target::New { .. } = to {
            path.push_str("?@microsoft.graph.conflictBehavior=fail");
        }
        Self::item(self.json(
            "PUT",
            &path,
            Body::Bytes(bytes, Some("application/octet-stream".into())),
            &to.headers(),
        )?)
    }

    /// Starts an upload session for a larger file; returns its address,
    /// which is a secret (whoever has it can upload).
    pub fn upload_session(&self, drive_id: &str, to: &Target) -> Result<String> {
        let taken = match to {
            Target::New { .. } => "fail",
            Target::Item { .. } => "replace",
        };
        let value = self.json(
            "POST",
            &format!("{}/createUploadSession", to.address(drive_id)),
            Body::Json(json!({ "item": { "@microsoft.graph.conflictBehavior": taken } })),
            &to.headers(),
        )?;
        value["uploadUrl"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| Error::Network("no upload URL".into()))
    }

    /// Drops an unfinished upload. A failure is no matter: OneDrive drops
    /// it by itself after some days.
    pub fn cancel_session(&self, session: &str) {
        if allowed(session) {
            let _ = self.send("DELETE", session, Body::None, &[], false);
        }
    }

    /// Sends a file through an upload session, piece by piece, from where
    /// the session left off. `read_at` fills a buffer from an offset.
    /// OneDrive has the file once the last piece arrives, so `unchanged` is
    /// asked just before that: pieces of two versions never become one file.
    pub fn upload_large(
        &self,
        session: &str,
        size: u64,
        read_at: &mut dyn FnMut(u64, &mut [u8]) -> std::io::Result<()>,
        unchanged: &dyn Fn() -> bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<DriveItem> {
        if !allowed(session) {
            return Err(Error::Network(
                "refused: the upload address is not HTTPS".into(),
            ));
        }
        // Where to continue: the session says which ranges it still needs.
        let status = self.send("GET", session, Body::None, &[], false);
        let mut next = 0u64;
        if let Ok(mut response) = status {
            let text = response.body_mut().read_to_string().unwrap_or_default();
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                next = value["nextExpectedRanges"][0]
                    .as_str()
                    .and_then(|r| r.split('-').next())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            }
        }
        let started = std::time::Instant::now();
        for (first, last) in graph::chunks(size) {
            if last < next {
                continue;
            }
            if cancelled() {
                return Err(Error::Cancelled);
            }
            let first = first.max(next);
            let mut buf = vec![0u8; (last - first + 1) as usize];
            read_at(first, &mut buf).map_err(|e| Error::Network(e.to_string()))?;
            if last + 1 == size && !unchanged() {
                return Err(Error::Changed);
            }
            let headers = vec![("Content-Range", graph::content_range(first, last, size))];
            let mut response =
                self.send("PUT", session, Body::Bytes(&buf, None), &headers, false)?;
            let code = response.status().as_u16();
            if code == 200 || code == 201 {
                let text = response.body_mut().read_to_string().unwrap_or_default();
                let value: Value = serde_json::from_str(&text)
                    .map_err(|e| Error::Network(format!("bad item: {e}")))?;
                return Self::item(value);
            }
            if code == 404 {
                // The session expired: the caller starts a new one.
                return Err(Error::Status(404, "the upload session expired".into()));
            }
            Self::pace(self.upload_limit, (last + 1) as usize, started);
        }
        Err(Error::Network("the upload ended without an item".into()))
    }

    // --- sharing, versions, previews, search ----------------------------------------------

    /// `kind`: view or edit; `scope`: anonymous or organization.
    pub fn create_link(
        &self,
        drive_id: &str,
        item_id: &str,
        kind: &str,
        scope: &str,
        expiration: Option<&str>,
        password: Option<&str>,
    ) -> Result<String> {
        let mut body = json!({ "type": kind, "scope": scope });
        if let Some(e) = expiration {
            body["expirationDateTime"] = json!(e);
        }
        if let Some(p) = password {
            body["password"] = json!(p);
        }
        let value = self.json(
            "POST",
            &format!("/drives/{drive_id}/items/{item_id}/createLink"),
            Body::Json(body),
            &[],
        )?;
        value["link"]["webUrl"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| Error::Network("no link in the answer".into()))
    }

    /// Shares with people by email (`role`: read or write).
    pub fn invite(
        &self,
        drive_id: &str,
        item_id: &str,
        emails: &[String],
        role: &str,
        message: &str,
    ) -> Result<()> {
        let recipients: Vec<Value> = emails.iter().map(|e| json!({ "email": e })).collect();
        self.json(
            "POST",
            &format!("/drives/{drive_id}/items/{item_id}/invite"),
            Body::Json(json!({
                "recipients": recipients, "roles": [role], "requireSignIn": true,
                "sendInvitation": true, "message": message
            })),
            &[],
        )?;
        Ok(())
    }

    pub fn permissions(&self, drive_id: &str, item_id: &str) -> Result<Value> {
        self.get(&format!("/drives/{drive_id}/items/{item_id}/permissions"))
    }

    pub fn remove_permission(
        &self,
        drive_id: &str,
        item_id: &str,
        permission_id: &str,
    ) -> Result<()> {
        self.json(
            "DELETE",
            &format!("/drives/{drive_id}/items/{item_id}/permissions/{permission_id}"),
            Body::None,
            &[],
        )?;
        Ok(())
    }

    fn lock_call(&self, drive_id: &str, item_id: &str, what: &str, body: Body) -> Result<()> {
        let address = format!("/drives/{drive_id}/items/{item_id}/{what}");
        self.send("POST", &address, body, &[], true)?;
        Ok(())
    }

    /// Locks a file for everyone else (423: someone is using it).
    pub fn check_out(&self, drive_id: &str, item_id: &str) -> Result<()> {
        self.lock_call(drive_id, item_id, "checkout", Body::None)
    }

    /// Unlocks it, and shows everyone what was sent meanwhile.
    pub fn check_in(&self, drive_id: &str, item_id: &str) -> Result<()> {
        let body = serde_json::json!({ "checkInAs": "published", "comment": "" });
        self.lock_call(drive_id, item_id, "checkin", Body::Json(body))
    }

    /// Unlocks it when nothing was sent meanwhile.
    pub fn discard_check_out(&self, drive_id: &str, item_id: &str) -> Result<()> {
        self.lock_call(drive_id, item_id, "discardCheckout", Body::None)
    }

    /// The ids of a file's versions, the current one first.
    pub fn version_ids(&self, drive_id: &str, item_id: &str) -> Result<Vec<String>> {
        let list = self.versions(drive_id, item_id)?;
        let ids = list["value"].as_array().into_iter().flatten();
        Ok(ids
            .filter_map(|v| v["id"].as_str().map(str::to_string))
            .collect())
    }

    pub fn versions(&self, drive_id: &str, item_id: &str) -> Result<Value> {
        self.get(&format!("/drives/{drive_id}/items/{item_id}/versions"))
    }

    pub fn restore_version(&self, drive_id: &str, item_id: &str, version_id: &str) -> Result<()> {
        self.json(
            "POST",
            &format!("/drives/{drive_id}/items/{item_id}/versions/{version_id}/restoreVersion"),
            Body::None,
            &[],
        )?;
        Ok(())
    }

    pub fn download_version(
        &self,
        drive_id: &str,
        item_id: &str,
        version_id: &str,
        out: &mut dyn Write,
    ) -> Result<u64> {
        let mut response = self.follow(
            self.send(
                "GET",
                &format!("/drives/{drive_id}/items/{item_id}/versions/{version_id}/content"),
                Body::None,
                &[],
                true,
            )?,
            &[],
        )?;
        let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
        std::io::copy(&mut reader, out).map_err(|e| Error::Network(e.to_string()))
    }

    /// A preview image (size: small, medium or large) as bytes.
    pub fn thumbnail(&self, drive_id: &str, item_id: &str, size: &str) -> Result<Vec<u8>> {
        let value = self.get(&format!(
            "/drives/{drive_id}/items/{item_id}/thumbnails/0/{size}"
        ))?;
        let url = value["url"]
            .as_str()
            .ok_or_else(|| Error::Network("no preview".into()))?
            .to_string();
        let mut response = self.send("GET", &url, Body::None, &[], false)?;
        response
            .body_mut()
            .with_config()
            .limit(16 * 1024 * 1024)
            .read_to_vec()
            .map_err(|e| Error::Network(e.to_string()))
    }

    pub fn search(&self, drive_id: &str, text: &str) -> Result<Vec<DriveItem>> {
        let quoted = text.replace('\'', "''");
        let encoded =
            percent_encoding::utf8_percent_encode(&quoted, percent_encoding::NON_ALPHANUMERIC);
        let value = self.get(&format!(
            "/drives/{drive_id}/root/search(q='{encoded}')?$top=50"
        ))?;
        value["value"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(Self::item)
            .collect()
    }

    pub fn shared_with_me(&self) -> Result<Vec<DriveItem>> {
        let value = self.get("/me/drive/sharedWithMe")?;
        value["value"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(Self::item)
            .collect()
    }

    /// Adds a folder someone shared to the user's own OneDrive (a shortcut).
    pub fn add_shortcut(
        &self,
        my_drive: &str,
        remote_drive: &str,
        remote_id: &str,
        name: &str,
    ) -> Result<DriveItem> {
        Self::item(self.json(
            "POST",
            &format!("/drives/{my_drive}/root/children"),
            Body::Json(json!({
                "name": name,
                "remoteItem": { "id": remote_id, "parentReference": { "driveId": remote_drive } },
                "@microsoft.graph.conflictBehavior": "rename"
            })),
            &[],
        )?)
    }

    /// SharePoint sites the user follows, and their document libraries.
    pub fn followed_sites(&self) -> Result<Value> {
        self.get("/me/followedSites")
    }

    pub fn site_drives(&self, site_id: &str) -> Result<Value> {
        self.get(&format!("/sites/{site_id}/drives"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_only_goes_to_graph_over_https() {
        assert!(may_carry_token("https://graph.microsoft.com/v1.0/me"));
        assert!(may_carry_token(
            "https://GRAPH.microsoft.com/v1.0/drives/x/root/delta?token=1"
        ));
        assert!(!may_carry_token("https://evil.example/v1.0/me"));
        assert!(!may_carry_token(
            "https://graph.microsoft.com.evil.example/x"
        ));
        assert!(!may_carry_token("https://user@graph.microsoft.com/x"));
        assert!(!may_carry_token("http://graph.microsoft.com/v1.0/me"));
        assert!(allowed("https://my.sharepoint.com/upload?x=1"));
        assert!(!allowed("ftp://example.com/x"));
        assert!(!allowed("file:///etc/passwd"));
    }
}
