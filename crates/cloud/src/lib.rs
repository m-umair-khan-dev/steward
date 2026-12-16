// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Steward's OneDrive client (ADR 0017, Phase 12).
//!
//! The pure parts (names, sync decisions, sign-in, Graph types, upload
//! planning, retry timing, quickXorHash) and the parts that talk to the
//! world: the keyring, Microsoft Graph, the state database and the sync
//! engine. The `steward-cloud` daemon runs the engine per account.

pub mod auth;
pub mod backoff;
pub mod client;
pub mod config;
pub mod engine;
pub mod graph;
pub mod names;
pub mod ondemand;
pub mod quickxor;
pub mod reconcile;
pub mod secrets;
pub mod signin;
pub mod store;
pub mod time;
