---
title: Previous versions
description: Open or restore an earlier copy of a file from the system's snapshots.
order: 7.5
section: Everyday
---

If your computer already keeps snapshots, Steward can show you earlier copies of a file or folder and bring one back. It works with ZFS snapshots and, on btrfs, with Snapper or Timeshift. Steward only reads snapshots: it never makes or deletes one.

This is off until you turn it on in **Preferences › Optional › Previous versions**.

## See the earlier copies

Select a file or folder, open **Properties** (<kbd>Alt+Enter</kbd>) and choose **Versions**. Earlier copies are listed newest first, with the date of the snapshot and the size. A copy that is the same as the one before it is shown only once.

- **Open** shows the copy where it is, inside the snapshot. Snapshots are read-only, so nothing you do there changes it.
- **Restore** puts the copy back. The current file goes to the Trash first, so nothing is lost, and the restored copy keeps its old dates.

One <kbd>Ctrl+Z</kbd> reverses a restore: the restored copy goes to the Trash and the file you had comes back from it.

## Snapper and Timeshift

- **Snapper** keeps its snapshots readable by the administrator only, until it is told otherwise. If that is the case, the Versions tab says so and shows the one command to run in a terminal, such as `sudo snapper -c home set-config ALLOW_USERS=you SYNC_ACL=yes`. After that, your earlier copies appear.
- **Timeshift** copies appear while the disk that holds them is mounted. That is always true when Timeshift saves to the system disk. A separate backup disk counts once you open it in Steward. By default Timeshift leaves out the contents of home folders, so for your own files include them in Timeshift's settings, or use Snapper or ZFS.

## No snapshots?

If the disk keeps none, the Versions tab says so and explains how to turn them on for the kind of disk you have. Making snapshots is the system's job; Steward only reads them.
