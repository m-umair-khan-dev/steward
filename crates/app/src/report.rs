// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! "Report a Bug" (P6-T13): a dialog explains that reports are written on
//! GitHub, then opens the issue tracker in the browser with the Steward
//! version and Ubuntu release filled in (issue #11: the menu item used to
//! open the browser with no sign in Steward). Nothing is sent until the
//! person submits the report themselves.

/// The Steward version and the system, as the report starts with them,
/// and where the log is (P11-T20), so it can be attached.
pub fn details() -> String {
    let mut text = format!(
        "Steward: {}\nSystem: {}",
        env!("CARGO_PKG_VERSION"),
        release()
    );
    if let Some(log) = steward_core::log::app_log_path() {
        text.push_str(&format!("\nLog: {}", crate::paths::display_path(&log)));
    }
    text
}

fn release() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "unknown".into())
}

/// The new-issue address, with a title and body to fill in.
pub fn issue_url() -> String {
    let release = release();
    let body = format!(
        "**Steward:** {}\n**System:** {release}\n\n**What I did:**\n\n**What I expected:**\n\n**What happened:**\n\n**Log:** attach steward.log from Report a Bug › Show Log, if you can.\n",
        env!("CARGO_PKG_VERSION")
    );
    format!(
        "{}/issues/new?body={}",
        env!("CARGO_PKG_REPOSITORY"),
        escape(&body)
    )
}

/// Opens `url` in the browser; false if no browser could be started.
pub fn open(url: &str) -> bool {
    match gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>) {
        Ok(()) => true,
        Err(error) => {
            glib::g_warning!("steward", "could not open the issue tracker: {error}");
            false
        }
    }
}

/// Percent-encodes everything but unreserved characters (RFC 3986).
fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
