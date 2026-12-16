// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Signing in: the system browser opens Microsoft's page; the answer comes
//! back to a one-time listener on this computer (RFC 8252, "loopback
//! redirect").
//!
//! Security:
//! - The listener binds 127.0.0.1 only, on a port the system picks, and
//!   closes after the first valid answer or after five minutes.
//! - PKCE (S256) and a random `state`: an answer meant for another request,
//!   or stolen on the way, is useless.
//! - A request is read up to 8 KiB and must be `GET /?…`; anything else
//!   gets a 404 and the listener keeps waiting.
//! - Steward never sees the password: it is typed into Microsoft's page in
//!   the user's own browser.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use crate::auth::{self, Pkce, Tokens};
use crate::client::{self, Error};

/// How long the browser has to come back.
pub const WAIT: Duration = Duration::from_secs(5 * 60);

/// The application (client) id registered with Microsoft Entra. Set at
/// build time (`STEWARD_ONEDRIVE_CLIENT_ID`); test builds may set it at run
/// time for the fake server.
pub fn client_id() -> Option<String> {
    if cfg!(feature = "e2e")
        && let Ok(id) = std::env::var("STEWARD_ONEDRIVE_CLIENT_ID")
    {
        // Empty: a test of a build without its own registration.
        return (!id.is_empty()).then_some(id);
    }
    option_env!("STEWARD_ONEDRIVE_CLIENT_ID")
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// An application registration to sign in with: the build's own (the
/// default, when the build has one), or the user's own, for people and
/// companies who prefer their own Microsoft Entra registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub client_id: String,
    /// The directory, for a single-tenant registration (an id or a domain);
    /// None signs in through `common` (or the build's directory).
    pub tenant: Option<String>,
}

impl Registration {
    /// The build's registration, if it has one.
    pub fn built_in() -> Option<Self> {
        client_id().map(|client_id| Self {
            client_id,
            tenant: None,
        })
    }

    /// The user's own, checked: the client id must be a GUID; the tenant,
    /// if given, a GUID, a domain, or one of Microsoft's names.
    pub fn own(client_id: &str, tenant: &str) -> Result<Self, String> {
        let client_id = client_id.trim();
        let tenant = tenant.trim();
        if !valid_guid(client_id) {
            return Err(
                "the application (client) id must look like 1a2b3c4d-1a2b-1a2b-1a2b-1a2b3c4d5e6f"
                    .into(),
            );
        }
        if !tenant.is_empty() && !valid_tenant(tenant) {
            return Err(
                "the directory must be its id, a domain such as contoso.onmicrosoft.com, or empty"
                    .into(),
            );
        }
        Ok(Self {
            client_id: client_id.to_ascii_lowercase(),
            tenant: (!tenant.is_empty()).then(|| tenant.to_ascii_lowercase()),
        })
    }

    /// Microsoft's sign-in address for this registration.
    pub fn login(&self) -> String {
        client::login_base_for(self.tenant.as_deref())
    }
}

/// 8-4-4-4-12 hexadecimal digits.
pub fn valid_guid(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A directory: a GUID, a domain (letters, digits, hyphens, dots, with a
/// dot), or `organizations` / `consumers` / `common`.
pub fn valid_tenant(text: &str) -> bool {
    valid_guid(text)
        || matches!(text, "common" | "organizations" | "consumers")
        || (text.contains('.')
            && text.len() <= 253
            && !text.starts_with('.')
            && !text.ends_with('.')
            && !text.contains("..")
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'))
}

const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Steward</title>\
<body style=\"font:16px system-ui;margin:3em\"><h1>Signed in</h1>\
<p>You can close this tab and go back to Steward.</p>";
const FAILED_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Steward</title>\
<body style=\"font:16px system-ui;margin:3em\"><h1>Sign-in did not finish</h1>\
<p>Go back to Steward and try again.</p>";

fn reply(stream: &mut TcpStream, status: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// The request line's target from one connection (`/?code=…`), if it is a
/// plain GET within the size limit.
fn read_target(stream: &mut TcpStream) -> Option<String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let mut reader = BufReader::new(stream.take(8 * 1024));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?.to_string();
    // Drain the headers (bounded by `take`).
    let mut header = String::new();
    while reader.read_line(&mut header).ok()? > 2 {
        header.clear();
    }
    Some(target)
}

/// A sign-in in progress.
pub struct Pending {
    listener: TcpListener,
    pub redirect: String,
    pub url: String,
    state: String,
    pkce: Pkce,
    client_id: String,
    login: String,
}

/// Starts a sign-in: opens the listener and returns the address the
/// browser should open. `hint` pre-fills the email (adding an account).
pub fn start(registration: &Registration, hint: Option<&str>) -> Result<Pending, Error> {
    let client_id = registration.client_id.as_str();
    let login = registration.login();
    let listener =
        TcpListener::bind(("127.0.0.1", 0)).map_err(|e| Error::Network(e.to_string()))?;
    let port = listener
        .local_addr()
        .map_err(|e| Error::Network(e.to_string()))?
        .port();
    let redirect = format!("http://localhost:{port}");
    let state = auth::new_state();
    let pkce = Pkce::new();
    let mut url = auth::authorize_url(client_id, &redirect, &state, &pkce).replacen(
        auth::AUTHORITY,
        &login,
        1,
    );
    url.push_str("&prompt=select_account");
    if let Some(h) = hint {
        url.push_str("&login_hint=");
        url.push_str(
            &percent_encoding::utf8_percent_encode(h, percent_encoding::NON_ALPHANUMERIC)
                .to_string(),
        );
    }
    Ok(Pending {
        listener,
        redirect,
        url,
        state,
        pkce,
        client_id: client_id.to_string(),
        login,
    })
}

impl Pending {
    /// Waits for the browser's answer and trades the code for tokens.
    /// `cancelled` is checked about every 200 ms.
    pub fn finish(self, cancelled: &dyn Fn() -> bool, now: fn() -> i64) -> Result<Tokens, Error> {
        self.listener
            .set_nonblocking(true)
            .map_err(|e| Error::Network(e.to_string()))?;
        let deadline = Instant::now() + WAIT;
        while Instant::now() < deadline {
            if cancelled() {
                return Err(Error::Cancelled);
            }
            let (mut stream, peer) = match self.listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }
                Err(e) => return Err(Error::Network(e.to_string())),
            };
            if !peer.ip().is_loopback() {
                continue;
            }
            let _ = stream.set_nonblocking(false);
            let Some(target) = read_target(&mut stream) else {
                reply(&mut stream, "400 Bad Request", FAILED_PAGE);
                continue;
            };
            let Some(query) = target.strip_prefix("/?") else {
                reply(&mut stream, "404 Not Found", "");
                continue;
            };
            match auth::code_from_redirect(query, &self.state) {
                Ok(code) => {
                    let body =
                        auth::code_request(&self.client_id, &self.redirect, &code, &self.pkce);
                    let result = client::token_request(&self.login, &body, now());
                    let page = if result.is_ok() {
                        DONE_PAGE
                    } else {
                        FAILED_PAGE
                    };
                    reply(&mut stream, "200 OK", page);
                    return result;
                }
                // A stray or forged request: refuse it, keep waiting.
                Err(message) if message.contains("does not match") => {
                    reply(&mut stream, "400 Bad Request", FAILED_PAGE);
                }
                Err(message) => {
                    reply(&mut stream, "200 OK", FAILED_PAGE);
                    return Err(Error::SignIn(message));
                }
            }
        }
        Err(Error::SignIn(
            "the browser did not come back in time".into(),
        ))
    }
}

/// Opens the sign-in page in the user's browser.
pub fn open_browser(url: &str) -> Result<(), String> {
    gio::AppInfo::launch_default_for_uri(url, gio::AppLaunchContext::NONE)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listener_is_loopback_only_and_refuses_forged_answers() {
        let reg = Registration {
            client_id: "client".into(),
            tenant: None,
        };
        let pending = start(&reg, None).unwrap();
        assert!(pending.listener.local_addr().unwrap().ip().is_loopback());
        assert!(pending.url.contains("code_challenge_method=S256"));
        let port = pending.listener.local_addr().unwrap().port();
        let state = pending.state.clone();
        let forged = std::thread::spawn(move || {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                s,
                "GET /?code=x&state=not-{state} HTTP/1.1\r\nHost: localhost\r\n\r\n"
            )
            .unwrap();
            let mut answer = String::new();
            let _ = s.read_to_string(&mut answer);
            answer
        });
        let started = Instant::now();
        let stop = move || started.elapsed() > Duration::from_secs(2);
        assert_eq!(pending.finish(&stop, || 0), Err(Error::Cancelled));
        assert!(forged.join().unwrap().starts_with("HTTP/1.1 400"));
    }
}

#[cfg(test)]
mod registration_tests {
    use super::*;

    #[test]
    fn own_registrations_are_checked() {
        let ok = Registration::own(" 0A1B2C3D-4e5f-4a6b-8c7d-9e0f1a2b3c4d ", "").unwrap();
        assert_eq!(ok.client_id, "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d");
        assert_eq!(ok.tenant, None);
        let t = Registration::own(
            "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
            "Contoso.onmicrosoft.com",
        )
        .unwrap();
        assert_eq!(t.tenant.as_deref(), Some("contoso.onmicrosoft.com"));
        assert!(Registration::own("0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d", "organizations").is_ok());
        for bad in [
            "",
            "not-a-guid",
            "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4",
            "0a1b2c3d_4e5f_4a6b_8c7d_9e0f1a2b3c4d",
        ] {
            assert!(Registration::own(bad, "").is_err(), "{bad:?}");
        }
        for bad in ["../x", "a b.com", ".com", "contoso", "x..com", "c?.com"] {
            assert!(
                Registration::own("0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d", bad).is_err(),
                "{bad:?}"
            );
        }
    }
}
