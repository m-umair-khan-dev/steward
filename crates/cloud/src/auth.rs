// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Signing in to Microsoft (OAuth 2.0 authorization code flow with PKCE,
//! for a public desktop client). The browser shows Microsoft's own sign-in
//! page; Steward never sees the password. It receives a code on a local
//! redirect (`http://localhost:PORT`), trades it for tokens, and keeps the
//! refresh token in the GNOME Keyring (Phase 12.1, `secrets`).
//!
//! This module builds the requests and reads the answers; sending them is
//! the daemon's job.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use ring::rand::{SecureRandom, SystemRandom};

/// One endpoint for personal and work or school accounts.
pub const AUTHORITY: &str = "https://login.microsoftonline.com/common/oauth2/v2.0";

/// The sign-in address for one directory: `common` (personal and work or
/// school accounts) or a tenant id (only that organisation's accounts, for
/// an application registered as single tenant).
pub fn authority_for(tenant: &str) -> String {
    let tenant = if tenant.is_empty()
        || !tenant
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        "common"
    } else {
        tenant
    };
    format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0")
}

/// What Steward asks for: files, who you are, staying signed in, and the
/// SharePoint sites you follow (to list their libraries).
pub const SCOPES: &[&str] = &[
    "Files.ReadWrite.All",
    "User.Read",
    "offline_access",
    "Sites.Read.All",
];

/// Characters left as they are in a query value (RFC 3986 unreserved).
const QUERY: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn encode(value: &str) -> String {
    utf8_percent_encode(value, QUERY).to_string()
}

fn random_text(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    SystemRandom::new()
        .fill(&mut buf)
        .expect("the system random generator works");
    URL_SAFE_NO_PAD.encode(buf)
}

/// A PKCE pair: the verifier stays here, the challenge goes in the sign-in
/// address. Only whoever holds the verifier can redeem the code.
#[derive(Debug, Clone)]
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    /// A new random pair (32 random bytes: a 43-character verifier).
    pub fn new() -> Self {
        Self::from_verifier(random_text(32))
    }

    /// The pair for a given verifier (S256: base64url of its SHA-256).
    pub fn from_verifier(verifier: String) -> Self {
        let digest = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(digest.as_ref());
        Self {
            verifier,
            challenge,
        }
    }
}

impl Default for Pkce {
    fn default() -> Self {
        Self::new()
    }
}

/// A random value that comes back with the code, so a code meant for
/// another request is refused.
pub fn new_state() -> String {
    random_text(16)
}

/// The address the browser opens to sign in.
pub fn authorize_url(client_id: &str, redirect: &str, state: &str, pkce: &Pkce) -> String {
    format!(
        "{AUTHORITY}/authorize?client_id={}&response_type=code&redirect_uri={}&response_mode=query\
         &scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        encode(client_id),
        encode(redirect),
        encode(&SCOPES.join(" ")),
        encode(state),
        encode(&pkce.challenge),
    )
}

/// The code from the redirect's query (`?code=…&state=…`), if the state
/// matches; an error with Microsoft's message if sign-in was refused.
pub fn code_from_redirect(query: &str, expected_state: &str) -> Result<String, String> {
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for pair in query.trim_start_matches('?').split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = percent_encoding::percent_decode_str(&value.replace('+', " "))
            .decode_utf8_lossy()
            .into_owned();
        match key {
            "code" => code = Some(value),
            "state" => state = Some(value),
            "error_description" => error = Some(value),
            "error" if error.is_none() => error = Some(value),
            _ => {}
        }
    }
    if let Some(error) = error {
        return Err(error);
    }
    if state.as_deref() != Some(expected_state) {
        return Err("the sign-in answer does not match this request".into());
    }
    code.ok_or_else(|| "the sign-in answer has no code".into())
}

/// The form body that trades a code for tokens (POST `{AUTHORITY}/token`).
pub fn code_request(client_id: &str, redirect: &str, code: &str, pkce: &Pkce) -> String {
    format!(
        "client_id={}&grant_type=authorization_code&code={}&redirect_uri={}&code_verifier={}&scope={}",
        encode(client_id),
        encode(code),
        encode(redirect),
        encode(&pkce.verifier),
        encode(&SCOPES.join(" ")),
    )
}

/// The form body that gets a new access token from the refresh token.
pub fn refresh_request(client_id: &str, refresh_token: &str) -> String {
    format!(
        "client_id={}&grant_type=refresh_token&refresh_token={}&scope={}",
        encode(client_id),
        encode(refresh_token),
        encode(&SCOPES.join(" ")),
    )
}

/// Tokens from the token endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    pub access: String,
    /// Microsoft may rotate it: keep the newest.
    pub refresh: Option<String>,
    /// Seconds since the epoch when `access` stops working.
    pub expires_at: i64,
}

impl Tokens {
    /// Reads a token response received at `now` (seconds since the epoch).
    /// Errors carry Microsoft's description.
    pub fn from_response(json: &str, now: i64) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| format!("not a token response: {e}"))?;
        if let Some(error) = value
            .get("error_description")
            .or_else(|| value.get("error"))
        {
            return Err(error.as_str().unwrap_or("sign-in failed").to_string());
        }
        let access = value["access_token"]
            .as_str()
            .ok_or("the token response has no access token")?
            .to_string();
        let lifetime = value["expires_in"].as_i64().unwrap_or(3600);
        Ok(Self {
            access,
            refresh: value["refresh_token"].as_str().map(str::to_string),
            expires_at: now + lifetime,
        })
    }

    /// Whether to refresh before using it (a minute's margin).
    pub fn needs_refresh(&self, now: i64) -> bool {
        now + 60 >= self.expires_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_follows_rfc_7636() {
        // The example from RFC 7636, appendix B.
        let pkce = Pkce::from_verifier("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into());
        assert_eq!(
            pkce.challenge,
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let random = Pkce::new();
        assert_eq!(random.verifier.len(), 43);
        assert_ne!(random.verifier, Pkce::new().verifier);
    }

    #[test]
    fn the_sign_in_address_carries_everything() {
        let pkce = Pkce::from_verifier("v".into());
        let url = authorize_url("app-id", "http://localhost:8400", "st", &pkce);
        assert!(url.starts_with("https://login.microsoftonline.com/common/oauth2/v2.0/authorize?"));
        assert!(url.contains("client_id=app-id"));
        assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A8400"));
        assert!(
            url.contains("scope=Files.ReadWrite.All%20User.Read%20offline_access%20Sites.Read.All")
        );
        assert_eq!(
            authority_for("contoso.onmicrosoft.com"),
            "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0"
        );
        assert_eq!(authority_for(""), AUTHORITY);
        assert_eq!(
            authority_for("../evil"),
            AUTHORITY,
            "nothing but a plain tenant id"
        );
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains(&format!("code_challenge={}", pkce.challenge)));
        assert!(url.contains("state=st"));
    }

    #[test]
    fn redirects_are_checked() {
        assert_eq!(
            code_from_redirect("?code=abc%2Bd&state=s1", "s1"),
            Ok("abc+d".into())
        );
        assert!(
            code_from_redirect("code=abc&state=other", "s1").is_err(),
            "wrong state"
        );
        assert_eq!(
            code_from_redirect(
                "error=access_denied&error_description=The+user+cancelled",
                "s1"
            ),
            Err("The user cancelled".into())
        );
    }

    #[test]
    fn token_requests_and_responses() {
        let pkce = Pkce::from_verifier("ver".into());
        let body = code_request("id", "http://localhost:1", "c0de", &pkce);
        assert!(body.contains("grant_type=authorization_code"));
        assert!(body.contains("code_verifier=ver"));
        assert!(refresh_request("id", "r/t").contains("refresh_token=r%2Ft"));

        let tokens = Tokens::from_response(
            r#"{"access_token":"A","refresh_token":"R","expires_in":3599}"#,
            1000,
        )
        .unwrap();
        assert_eq!(tokens.expires_at, 4599);
        assert_eq!(tokens.refresh.as_deref(), Some("R"));
        assert!(!tokens.needs_refresh(1000));
        assert!(tokens.needs_refresh(4550));
        assert_eq!(
            Tokens::from_response(
                r#"{"error":"invalid_grant","error_description":"Expired"}"#,
                0
            ),
            Err("Expired".into())
        );
    }
}
