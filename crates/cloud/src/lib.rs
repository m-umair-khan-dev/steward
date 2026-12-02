//! Steward's OneDrive client (ADR 0017, Phase 12).
//!
//! This crate holds the parts that need no network and no window: the
//! rules OneDrive puts on names and paths, the sync decisions, sign-in
//! (OAuth 2.0 with PKCE), the Microsoft Graph types, upload planning,
//! retry timing and OneDrive's quickXorHash. The `steward-cloud` daemon
//! (Phase 12.2) builds the sync engine on them.

pub mod auth;
pub mod backoff;
pub mod graph;
pub mod names;
pub mod quickxor;
pub mod reconcile;
