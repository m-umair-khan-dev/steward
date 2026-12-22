# ADR 0027: OneDrive never loses an edit

- Status: accepted
- Phase: 15 (P15-T01 to P15-T10)
- Amends: ADR 0017 (the decision table, its safety rules)

## Context

An audit of the OneDrive client at release 1.14.0 (2026-12-21) ran the real
daemon against the fake Graph server and found ways to lose or damage files.
The worst: an edit was marked as synced, though never sent, when the file was
renamed on the other side; pieces of two versions were joined in one upload;
the files of a folder that could not be read were deleted from OneDrive.
ADR 0017 already promised that edits are never lost. This one says how.

## Decision

1. **Where a file is and what is in it are separate questions.** Each side
   can move and edit an item at once. `reconcile::decide` first settles the
   place, then the content; edits on both sides are a conflict whatever
   happened to the name. A move never updates the recorded size and time, so
   an unsent edit still shows as one.
2. **Not known is not deleted.** What cannot be read, and a link standing
   where a synced item was, says nothing about that item. OneDrive's changes
   to it wait. An emptied sync folder asks first, however few files it had.
3. **A folder is deleted whole only if nothing in it changed on the other
   side.** Otherwise it stays with what changed, and the rest is deleted
   item by item. Before a folder is deleted in OneDrive, its change list is
   read once more.
4. **The question about many deletions counts files, names them, and its
   answer covers only those.** Later deletions ask again.
5. **An upload is one version of a file.** A session is tied to the file's
   size, inode, times (with nanoseconds) and to the version it replaces; the
   file is checked again before the last piece. A new file is never written
   over one that took its name. When OneDrive refuses (409, 412), the two
   contents are compared first: equal ones are no conflict, which is also
   how a lost answer is recognised.
6. **OneDrive may alter a file on arrival.** OneDrive for Business and
   SharePoint are reported to write details into Office files. For those,
   and for any file altered in the same way twice, both hashes are kept and
   the file counts as in step. Anything else is damage, and is sent again.
7. **An open document is left alone.** Office programs keep a lock file
   beside it (`.~lock.name#`, `~$name`). While it is there, a newer version
   waits, and so does the folder it is in. A lock from before the computer
   started is ignored. Without this the program would save its older version
   over the newer one.
8. **Turning folder backup off deletes nothing.** The folders go home, and
   the copies in OneDrive stay there and are not synced any more.
9. **Each step is recorded at once, and there is no journal of intentions.**
   After a crash between a change and its record, the next pass finds the
   same place and the same content on both sides and only records it. A
   journal would add a second truth to keep right and would recover nothing
   more; a scenario (E15-20) kills the daemon at every such point. Unfinished
   upload sessions are kept, and go on after a restart. Before a conflicting
   file is set aside, its record lets go of it, so that the copy is not taken
   for the user's own rename after a crash.
10. **The state database is upgraded in place.** It is never dropped, and one
    from a newer Steward is refused.

## Limits

- A program that writes no lock file is not noticed as having a file open.
- Two items that swap names in OneDrive wait until one gets a third name.
- After a crash during an upload to OneDrive for Business, an Office file
  altered on arrival can end up as two copies. Neither version is lost.
- How SharePoint alters files, and Graph's answers in the cases above, were
  tested only on the fake server. **HUMAN:** check with a real business
  account.
