// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! How long to wait before trying a request again. Microsoft Graph throttles
//! busy clients with `429 Too Many Requests` or `503 Service Unavailable`
//! and a `Retry-After` header; network errors get exponential back-off.

use std::time::Duration;

/// The longest wait between two attempts.
pub const MAX_WAIT: Duration = Duration::from_secs(5 * 60);
/// Attempts before an item is marked as failed (it is tried again later).
pub const MAX_ATTEMPTS: u32 = 8;
/// Attempts when OneDrive cannot be reached at all. Fewer, so the account
/// shows Offline within seconds, not minutes (documents opened offline
/// open read-only, ADR 0028); the pass is tried again later anyway.
pub const NETWORK_ATTEMPTS: u32 = 4;

/// Whether an HTTP status is worth retrying.
pub fn retryable(status: u16) -> bool {
    matches!(status, 408 | 429 | 500 | 502 | 503 | 504)
}

/// The wait before attempt number `attempt` (1 for the first retry).
/// `retry_after` is the server's `Retry-After` in seconds, which always
/// wins. `jitter` in 0.0..1.0 spreads clients out (add up to a quarter).
pub fn delay(attempt: u32, retry_after: Option<u64>, jitter: f64) -> Duration {
    if let Some(seconds) = retry_after {
        return Duration::from_secs(seconds).min(MAX_WAIT);
    }
    let base = Duration::from_secs(1u64 << attempt.saturating_sub(1).min(16));
    let spread = base.mul_f64(jitter.clamp(0.0, 1.0) * 0.25);
    (base + spread).min(MAX_WAIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreachable_onedrive_shows_within_seconds() {
        let waited: Duration = (1..NETWORK_ATTEMPTS).map(|a| delay(a, None, 1.0)).sum();
        assert!(waited < Duration::from_secs(10), "{waited:?}");
    }

    #[test]
    fn the_server_decides_when_it_says() {
        assert_eq!(delay(1, Some(17), 0.9), Duration::from_secs(17));
        assert_eq!(delay(3, Some(3600), 0.0), MAX_WAIT, "capped");
    }

    #[test]
    fn otherwise_it_doubles_up_to_the_cap() {
        assert_eq!(delay(1, None, 0.0), Duration::from_secs(1));
        assert_eq!(delay(2, None, 0.0), Duration::from_secs(2));
        assert_eq!(delay(5, None, 0.0), Duration::from_secs(16));
        assert_eq!(delay(30, None, 0.0), MAX_WAIT);
        assert_eq!(
            delay(3, None, 1.0),
            Duration::from_secs(5),
            "4 s plus a quarter"
        );
    }

    #[test]
    fn only_temporary_failures_are_retried() {
        for status in [429, 503, 500, 504] {
            assert!(retryable(status), "{status}");
        }
        for status in [400, 401, 403, 404, 409, 412] {
            assert!(!retryable(status), "{status}");
        }
    }
}
