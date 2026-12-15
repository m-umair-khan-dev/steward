# ADR 0019: AI assistant gate, plain-language search and previous versions, all opt-in

- Status: accepted (product owner, 2026-12-14)
- Phase: 13

## Context

By 2028 most people will have an AI assistant that reads and changes their
files. Today such assistants reach files through tools like the filesystem
MCP server, limited only by a list of folders; research reports agents that
corrupt data, delete files and leak secrets. Windows 11 ships semantic file
search and AI actions in File Explorer; macOS Spotlight has actions and
filters. Ubuntu can keep snapshots (ZFS, or btrfs with Snapper or
Timeshift), but no desktop file manager shows a file's earlier versions.

Steward already has what these need: every change goes through
`steward-core::ops`, plans are shown before anything moves, and one Undo
reverses a batch. It also promises no account and no telemetry.

The product owner chose three features and ruled that **none is on by
default; each is turned on in Preferences**.

## Decision

1. **Opt-in, one switch each.** Preferences gets an **Optional Features**
   page with three switches, all off by default (settings
   `agents-enabled`, `smart-search`, `versions-enabled`). While a switch is
   off, nothing of that feature runs, listens, downloads or shows: no menu
   entries, no sidebar rows, no background work.

2. **Previous versions (first).** Steward reads snapshots the system already
   keeps; it never creates or deletes them (that needs root and belongs to
   the system's tools).
   - Sources: ZFS (`<dataset>/.zfs/snapshot/<name>/…`), Snapper on btrfs
     (`/.snapshots/<n>/snapshot/…` and `<subvolume>/.snapshots/…`) and
     Timeshift (`/timeshift/snapshots/<date>/localhost/…`), found from the
     mount table. Snapshots are only read.
   - A **Versions** tab in Properties lists the earlier copies of a file or
     folder with their dates and sizes, newest first, only where the
     content differs. Open a version read-only, or **Restore**: the
     current file goes to the Trash and the version is copied back, as one
     `ops` batch, so Undo puts things back as they were.
   - Where there are no snapshots, the tab says so and how to turn them on.
   - **[verify]** Snapper and Timeshift snapshot folders are readable by the
     user on stock 24.04, 26.04 and 26.10. *Fallback:* ZFS only, and say
     for btrfs that the snapshots need read access.

3. **Plain-language search (second).** Runs on the computer only.
   - **Step one, no model:** a query reader turns words like "pdf",
     "photos", "last week", "in March", "bigger than 10 MB", "from
     Downloads" into the index's own filters; the rest stays as words.
     Deterministic, translated, unit-tested.
   - **Step two, optional:** a small sentence-embedding model run on the
     CPU, downloaded only after the user agrees (size and source shown,
     checksum checked), stored under `~/.local/share/steward/models`,
     removed when the feature is turned off. The index keeps one vector
     per file's name and text.
   - **[verify]** A model of about 100 MB or less, under a free licence,
     runs fast enough on a 2020 laptop's CPU (spike P13-S1). *Fallback:*
     step one only.

4. **The safe gate for AI assistants (third).** `steward mcp` is a Model
   Context Protocol server (stdio) that an assistant is pointed at instead
   of a raw filesystem server.
   - Nothing is reachable until the user adds folders to the gate's list
     in Preferences; each folder is read-only unless marked "may change".
   - Reading: list, search (Steward's index), read text and metadata.
   - Changing: an assistant proposes; Steward shows the plan in its window
     (the Tidy plan's layout) and nothing moves until the user approves.
     Approved plans run through `ops`, and **each assistant session is one
     Undo**.
   - Never: permanent deletion (the Trash only), anything outside the
     list, following links out of it, hidden secrets (`.ssh`, `.gnupg`,
     keyrings, `.env` files) unless the user names them.
   - An **Assistant activity** page lists every request, allowed or
     refused, kept on the computer.
   - Steward cannot stop an assistant that has another way to the disk;
     the Preferences page says so plainly.

## Consequences

- Three settings and one Preferences page; every feature is invisible until
  switched on, so nothing changes for people who leave them off.
- Previous versions needs no new dependency. Smart search step two adds an
  inference runtime and a downloaded model (licence check in P13-S1). The
  gate adds an MCP implementation (JSON-RPC over stdio, written in Rust;
  no network).
- All changes still go through `steward-core::ops` (AGENTS.md rule 10), so
  E2-13's static check covers the new code too.
