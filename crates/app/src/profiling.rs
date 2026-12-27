// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//! Lets Qt's QML profiler attach (cpp/profiling.cpp), for `make qml-profile`
//! (P14-T69). Built only with the `observe` feature, never in release
//! packages.

#![allow(unsafe_code)] // cxx bridges need `unsafe extern "C++"`.

#[cxx::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("steward/profiling.h");
        /// Allows the QML debug services; before the QGuiApplication.
        fn qml_debugging_allow();
        /// Listens on 127.0.0.1:port and waits there for the profiler.
        fn qml_debugging_listen(port: u16) -> bool;
    }
}

/// The port from `STEWARD_QML_PROFILE`, if it holds one.
pub fn port() -> Option<u16> {
    std::env::var("STEWARD_QML_PROFILE")
        .ok()
        .and_then(|v| v.parse().ok())
}
