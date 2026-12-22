# ADR 0017: A native OneDrive client in Steward

- Status: accepted (product owner, 2026-12-02); amended by ADR 0027 and ADR 0028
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

## Implementation notes (Phase 12, 2026-12-02)

**Security.** The product owner asked for tight security; these are the rules
the code follows, each enforced where noted.

- *Tokens.* The refresh token lives only in the GNOME Keyring (Secret
  Service over GIO D-Bus, `secrets.rs`); access tokens only in memory. The
  file fallback used by tests (`STEWARD_CLOUD_SECRETS_FILE`, mode 0600) is
  compiled only with the `e2e` feature: a release build cannot be told to
  keep a token in a file.
- *Network.* HTTPS only (`ureq` with `https_only`); the bearer token is
  attached only to requests for the Graph host (`may_carry_token`, unit
  tested against look-alike hosts and `user@host`); redirects are never
  followed automatically, and a download's redirect is fetched by hand
  without the token. Error texts never quote URLs (upload-session URLs are
  credentials). The Graph and sign-in addresses can be overridden only in
  `e2e` builds (the fake server).
- *Sign-in.* OAuth 2.0 authorization code with PKCE (S256) and a random
  `state`; the loopback listener binds 127.0.0.1 on a system-chosen port,
  reads at most 8 KiB per request, refuses forged answers and closes after
  the first valid one or five minutes. The password is typed only into
  Microsoft's page in the user's browser.
- *Paths.* Names from OneDrive are checked before they become paths (no
  `/`, NUL, `.`, `..`, or the engine's temporary names); every change goes
  through `ops::sync`, which refuses paths outside the sync folder and
  through links inside it. Paths given over D-Bus must lie inside an
  account's folder; ids given over D-Bus must be plain (`plain_id`) before
  they go into a Graph address, so a crafted id cannot reach another
  endpoint with the user's token. Sync folders must be plain folders inside
  Home, not Home itself, not hidden top-level folders, not through links,
  and not nested in another account's folder.
- *Data.* Downloads land whole and are checked against quickXorHash;
  uploads are checked against the hash OneDrive reports. A local file is
  replaced only if it is still the version last seen. Deletions from
  OneDrive go to the desktop Trash; many at once wait for the user. A
  missing or emptied sync folder is never taken as "delete everything".
- *Files on disk.* The settings file, the state database, the test token
  file and everything the daemon creates are private to the user (0600,
  umask 077 in the daemon, `UMask=0077` and systemd hardening in the user
  unit). The FUSE view is mounted without `allow_other`, with `nodev` and
  `nosuid`.
- *Privacy.* The daemon is started only when an account exists or the user
  asks to add one; until then nothing contacts Microsoft.

**Tidy in OneDrive folders** (product owner, 2026-12-02): Tidy moves files
for real, and in a OneDrive folder those moves would sync to every device.
There it is refused with an explanation and the folder is grouped by Kind,
which is only a view.

**Online-only files** are never read by Steward itself: thumbnails, Peek
(which shows OneDrive's preview instead) and search inside files check the
`user.steward.cloud` attribute the FUSE view sets.

**Left out for now.** The contents of shortcuts to folders shared with the
user live in the owner's drive; they are listed and opened, not synced.
The snap needs new store reviews (a D-Bus slot for the client, network,
and the password-manager-service interface) before the client can ship
there (HUMAN). Flatpak gets full sync and online only, not files on demand.
