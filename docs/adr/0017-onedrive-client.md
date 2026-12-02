# ADR 0017: A native OneDrive client in Steward

- Status: accepted (product owner, 2026-12-02)
- Phase: 12

## Context

The product owner wants OneDrive in Steward the way Windows has it: a sync
engine that keeps a local folder in step with OneDrive, and File Explorer
style integration (states on files, a status flyout, sharing, version
history). Existing Linux clients are separate programs in other languages;
the request is a client inside Steward.

Linux has no Cloud Files API (Windows' placeholder and hydration service),
so on-demand files need Steward's own file system (FUSE), and full sync is
the mode that works in every package.

## Decision

1. **A new crate and daemon, `steward-cloud`**, in Rust, like
   `steward-indexer`: it syncs when the window is closed, runs at idle
   priority under the same CPU cap, and talks to the app over D-Bus
   (`io.github.m_umair_khan_dev.steward.Cloud1`).
2. **Microsoft Graph only** (`graph.microsoft.com`), signed in with OAuth 2.0
   authorization code plus PKCE as a public client; the refresh token lives
   in the GNOME Keyring (Secret Service), never in a file. This is Steward's
   second outbound feature (after bookmark previews) and is off until an
   account is added.
3. **Sync decisions** follow a three-way comparison (OneDrive's change list,
   the disk, the last agreed state), the table in
   `steward_cloud::reconcile`. Edits are never lost: an edit beats a delete,
   both edits keep both copies (the local one renamed with the computer's
   name, as Windows does), a cloud deletion moves the local copy to the
   desktop Trash, and a large deletion pauses to ask.
4. **Rule 10 exception, narrowly.** The engine changes files only inside its
   own sync folder, through a dedicated `ops::sync` entry point: the same
   safety rules (no overwrite without a check, Trash instead of delete), but
   kept out of the user's Undo history. The E2-13 static check allows that
   entry point and nothing else.
5. **Modes:** full sync (default; every package), on demand through FUSE
   (the .deb; the snap only if the store grants `fuse-support`), and browse
   online only.
6. **Out of scope** (no API for third-party clients): Personal Vault, Office
   co-authoring and merge, ransomware detection and whole-OneDrive restore,
   the OneDrive recycle bin, Copilot and photo AI.
7. **Tests never use a real account:** a fake Graph server in the end-to-end
   harness, like the existing fake system tools.

## Consequences

- **HUMAN:** Steward needs a Microsoft Entra application registration
  (client ID, publisher verification) before anyone can sign in. Until then
  the client ID is a setting and sign-in is not offered.
- The snap needs store requests for `fuse-support` (on demand) and
  `password-manager-service` (keyring); the Flatpak uses the Secret portal
  and has no on-demand mode.
- The privacy notes and README must name the new connection.
- Phase 12 is split into eight sub-phases (foundations, full sync, Steward
  integration, selective sync and folder backup, sharing and versions, on
  demand, SharePoint and several accounts, hardening).
