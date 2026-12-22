# ADR 0028: A document two people work on stays one file

- Status: accepted (product owner, 2026-12-21)
- Phase: 15 (P15-T11 to P15-T14)
- Amends: ADR 0017 (conflicts: "keep both" was the default)

## Context

Documents in OneDrive open in the office programs on the computer
(LibreOffice and others). Steward has no editor of its own, and the owner
decided it gets none. No official source was found for live editing between
those programs and Microsoft Word. When two people changed a file at once,
Steward kept two files, which people then had to merge by hand.

The owner asked for the file to be blocked while it is in use, and for no
second file and no question when both changed it all the same.

## Decision

1. **A document is locked while it is open here.** When an office program's
   lock file appears beside it, Steward checks the item out (`checkout`). When
   it is closed and what was saved is sent, it is checked in, or the check-out
   is discarded if nothing changed, so that no empty version appears. A
   setting turns this off.
2. **No lock is left behind.** The lock is noted in the state database before
   it is asked for, so a crash cannot hide one. Signing out and ending the
   service unlock everything, within a few seconds.
3. **What someone else is using waits.** Microsoft Graph has no way to ask
   whether a file is open. It shows when a check-out or a change is refused
   (423). The change stays on the computer, is said to wait, not to have
   failed, and is tried again at each pass. View Online is offered, where
   people can edit together.
4. **Both changed it: one file.** OneDrive's version stays, and this
   computer's goes into the same file's version history: it is sent, and
   OneDrive's is put back on top. Both steps carry the version they replace,
   so nobody's change in between is lost. Use Mine puts this computer's
   version on top.
5. **Two files only when there is no other way:** no version history, two
   files that only share a name, or a folder. It can be chosen in
   Preferences.
6. **Offline, a document opens read-only,** when it is opened from Steward,
   because it cannot be locked. Edit Anyway makes it writable. It becomes
   writable again when OneDrive answers.

Settings that said `keep-both` now mean one file: it was the default, and a
default cannot be told from a choice.

## Limits

- Others cannot change a document while it is only being read here, and stay
  locked out while the computer sleeps with it open.
- A program without lock files is not noticed (ADR 0027).
- Opened from another file manager while offline, a document is writable.
- Settling a clash sends two versions, and OneDrive's appears in the history
  as saved by this account.
- A crash halfway through is settled at the next pass, and can add versions
  to the history. None is lost.
- **HUMAN:** how a check-out behaves while Word has the file open, whether a
  personal OneDrive allows it, and which versions SharePoint keeps were tested
  only on the fake server. Where a check-out is refused, Steward goes on
  without it.
