# ADR 0021: Snapper and Timeshift on a real btrfs disk

- Status: accepted
- Phase: 13 (the [verify] item of P13-T02, ADR 0019)

## Context

ADR 0019 assumed that the user can read Snapper's and Timeshift's
snapshots. Its fallback, if they can't: "ZFS only, and say for btrfs that
the snapshots need read access". The scenarios use stand-in folders, so this
had not been checked against the real tools.

## How it was checked (2026-12-15)

- A privileged Ubuntu 26.10 container with a real loop-back btrfs disk, set
  out as Ubuntu's installer does (`@home` mounted as the home volume), and
  the distribution's Snapper 0.10.6 and Timeshift 25.12.4.
- Snapshots made with the real tools. Each check ran as an ordinary user,
  through a small program that calls `steward_core::versions::find`.

## What was found

- **Snapper, stock config: not readable.** `create-config` makes
  `.snapshots` `drwxr-x--- root root`. The user can't list it, so Steward
  found nothing and wrongly said the disk keeps no snapshots.
- **Snapper with `ALLOW_USERS=<user> SYNC_ACL=yes`: readable.** Snapper
  puts an ACL on `.snapshots`. Steward then listed the earlier copy, with
  the time read from `info.xml`.
- **Timeshift, rsync mode: readable while mounted.**
  - Timeshift mounts the backup disk at `/run/timeshift/<pid>/backup` only
    while it runs. Steward looked at `/run/timeshift/backup`, the old path.
  - The snapshot folders are `drwxr-xr-x`, and users' files keep their own
    owners. With the backup disk opened (mounted under `/media`), Steward
    found the earlier copy.
  - When Timeshift saves to the system disk, `/timeshift` is always there.
  - By default Timeshift leaves out the contents of home folders. Its
    copies are mainly of system files unless the user includes home in
    Timeshift's settings.
- **Timeshift, btrfs mode: not tested.** It needs the system itself on an
  `@` subvolume. Its snapshots live at the top of the volume, which stock
  Ubuntu doesn't mount, so they are visible only while Timeshift has it
  mounted.

## Decision

The stated fallback would drop Snapper entirely, yet Snapper works once the
user is allowed. So Snapper stays, and Steward says exactly how to allow the
user. Dropping it would remove a working feature.

- **Snapper.** If `.snapshots` exists but can't be listed, the Versions tab
  says: "Only the administrator can read these snapshots". It shows the
  command to run once:
  - `sudo snapper -c <config> set-config ALLOW_USERS=<user> SYNC_ACL=yes`;
  - `<config>` comes from the config whose `SUBVOLUME` is that mount, in
    `/etc/snapper/configs`;
  - `versions::Found::locked` carries it.
- **Timeshift.** Steward looks for `timeshift/snapshots` and
  `timeshift-btrfs/snapshots` on every mounted local disk:
  - this covers the system disk, Timeshift's own mount while it runs, and a
    backup disk the user has opened;
  - local means ext2/3/4, btrfs, xfs, f2fs and jfs;
  - network and automount filesystems are never looked into.
- The guide explains both points, and that Timeshift leaves out home
  folders by default.

Unit tests cover the config lookup, the root-only case and Timeshift on any
local disk. The container check is repeatable with the scripts recorded in
PROGRESS.
