// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `file://` URIs (RFC 8089) for results and inputs.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// `/home/me/a b.mp3` → `file:///home/me/a%20b.mp3`. Bytes, not characters,
/// so names that are not UTF-8 survive.
pub fn from_path(path: &Path) -> String {
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The reverse of [`from_path`]. Plain paths pass through.
pub fn to_path(text: &str) -> Option<PathBuf> {
    let Some(rest) = text.strip_prefix("file://") else {
        return text.starts_with('/').then(|| PathBuf::from(text));
    };
    // "file:///path" or "file://localhost/path".
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_odd_names() {
        let p = Path::new("/home/me/Ünïcode #1 & 50%.mp3");
        let uri = from_path(p);
        assert!(uri.starts_with("file:///home/me/%C3%9C"));
        assert!(!uri.contains(' ') && !uri.contains('#'));
        assert_eq!(to_path(&uri).as_deref(), Some(p));
        let raw = PathBuf::from(OsString::from_vec(b"/tmp/\xff.bin".to_vec()));
        assert_eq!(to_path(&from_path(&raw)), Some(raw));
    }

    #[test]
    fn accepts_plain_paths_and_localhost() {
        assert_eq!(to_path("/a/b"), Some(PathBuf::from("/a/b")));
        assert_eq!(to_path("file://localhost/a"), Some(PathBuf::from("/a")));
        assert_eq!(to_path("file://server/a"), None);
        assert_eq!(to_path("relative"), None);
        assert_eq!(to_path("file:///bad%zz"), None);
    }
}
