# ADR 0023: Check for Updates, per edition, from GitHub releases (P14-T05)

- Status: accepted
- Phase: 14

## The question

Steward ships as five editions: a .deb for each of Ubuntu 24.04, 26.04 and
26.10, a Flatpak, and a snap. Only the snap updates itself (snapd refreshes
every snap about four times a day). People with a .deb or the Flatpak from
the GitHub release learn of a new version only by visiting the site.

The owner asked for Steward to check for updates itself: daily by default,
weekly, monthly or never; each edition offered only its own file; the check
in the main menu and in Preferences; a dialog in Steward's own style.

## Decision

- **Where:** the repository's latest GitHub release
  (`api.github.com/repos/m-umair-khan-dev/steward/releases/latest`). Drafts,
  pre-releases and tags that aren't a version are ignored. No server of our
  own, in line with PRIVACY.md.
- **Which edition this is:** fixed at build time by `STEWARD_EDITION`
  (`ubuntu-24.04`, `ubuntu-26.04`, `ubuntu-26.10`, `flatpak`, `snap`), set by
  each packaging script. At run time a Flatpak or snap sandbox wins over the
  label. A build without a label (from source) doesn't check.
- **Which file:**
  - a .deb edition takes the release's `…ubuntu<its release>_amd64.deb` and
    nothing else, checked against `SHA256SUMS`;
  - the Flatpak takes `…_x86_64.flatpak`, checked against its `.sha256`;
  - the snap is told that the new version is on its way through the Snap
    Store; it downloads nothing.
  - If the release has no file for this edition, it isn't offered.
- **How often:** a setting, `update-check` (daily, weekly, monthly, never;
  default daily). The first check runs 45 seconds after start, then hourly
  Steward asks itself whether the interval has passed. A busy Steward (a
  running job) waits.
- **Never interrupting:** an automatic check that finds an update shows only
  a small "Update" button beside the main menu, and the menu item reads
  "Update to Steward 1.7.0…". The dialog opens only when the person asks.
  Research on update prompts (and GNOME's own Software) points the same way:
  a modal that appears by itself is dismissed without reading.
- **Installing:**
  - a .deb downloads to `~/.cache/steward/updates`, its checksum is checked,
    then `pkexec apt-get install -y <file>` asks for the password in the
    system's own dialog. App Center's handling of a local .deb varies between
    releases, so Steward doesn't depend on it.
  - the Flatpak downloads and is checked the same way, then opens in the
    system's software installer (GNOME Software on most systems).
  - After a .deb install, "Restart Steward" relaunches it once the old
    process has gone.
- **Skip This Version** hides the button until a newer version appears.
- **File changes and rule 10:** the download writes only into Steward's own
  cache folder, with an `E2-13 allow` note on each line, like the thumbnail
  cache. It never touches the person's files.

## Consequences

- One new request a day, to GitHub, with the user agent "Steward/<version>"
  and nothing else. PRIVACY.md and the site's privacy page list it.
- A new release must keep its asset names (`steward_<v>-1.ubuntu<rel>_amd64.deb`,
  `steward_<v>_x86_64.flatpak`, `SHA256SUMS`) or the matching editions won't
  be offered. The release workflow already names them that way.
- Tests point the checker at a local server (`STEWARD_UPDATE_URL`), choose
  the edition (`STEWARD_TEST_EDITION`) and replace the installer
  (`STEWARD_UPDATE_INSTALLER`). These are read only in builds with the e2e
  feature.
