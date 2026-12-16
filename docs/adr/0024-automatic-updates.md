# ADR 0024: Install updates automatically, with consent (P14-T14)

- Status: accepted
- Phase: 14

## The question

Check for Updates (ADR 0023) finds the new version for each edition, but a
person still has to press Download and Install, and the .deb then asks for
the administrator password every time. The owner asked for Steward to
update itself once the person agrees, changing only the Software Update
dialog (from the main menu) and Preferences › General › Updates.

## Decision

- **Consent:** a setting, `update-auto`, off by default. Turning on
  *Install updates automatically*, in Preferences or in the Software Update
  dialog, is the consent. Turning it off takes it back.
- **The .deb editions:** one administrator password, then silent (the
  owner's choice, 2026-12-16).
  - The package installs `/usr/libexec/steward-update-helper` and a polkit
    policy with three actions, picked by the helper's one argument:
    `enable` (always `auth_admin`), `install` and `disable`
    (`auth_admin_keep`).
  - Turning the setting on runs `pkexec steward-update-helper enable`.
    Ubuntu asks for the password once; the helper writes a rule to
    `/etc/polkit-1/rules.d/49-io.github.m_umair_khan_dev.steward.update.rules`
    that lets that person (by name, active local session only) run
    `install` and `disable` without it.
  - When a check finds a newer version, Steward runs
    `pkexec steward-update-helper install`. The helper takes **no file,
    address or version from Steward**: it asks GitHub for the newest
    release itself, takes this Ubuntu release's .deb, checks it against
    `SHA256SUMS`, checks that the package is `steward` at that version,
    and installs it with apt. Whoever runs it can only bring Steward up to
    date from its own releases.
  - Turning it off runs `disable`, which removes the rule; removing the
    package removes it too (postrm).
  - When it is done, the dialog and the quiet Update button offer
    Restart Steward.
- **The Flatpak:** one click in the software installer (the owner's
  choice). Installing a bundle from inside the sandbox would need the
  permission to run commands on the host (`org.freedesktop.Flatpak`), which
  would leave the sandbox open to anything that controls Steward. Instead,
  with the setting on, Steward downloads the `.flatpak` from the GitHub
  release and checks it against its `.sha256` by itself; the new state
  *ready* then waits for **Install Update**, which opens it in the software
  installer as before. Flathub is not used (ADR 0023).
- **The snap:** the Snap Store updates it; the setting is not shown.
- **Interface:** only the two places the owner named. The header's quiet
  Update button already exists; it now also shows when an automatic update
  is ready or installed.

## Consequences

- The rule grants one thing: installing Steward's newest release from its
  own GitHub releases. A malicious local program running as that person
  could trigger an update, but not choose what is installed.
- Trust in an update rests on GitHub's TLS and the release's checksums, as
  for a manual update (ADR 0023). Signed releases would be the next step.
- Tests: the helper's checks are unit tests (user names, the rule, version
  parsing). E14-19 runs the app with a stand-in for `pkexec
  steward-update-helper` (`STEWARD_UPDATE_HELPER`, test builds only): consent
  first, then a silent install; a refused password keeps it off; turning it
  off calls `disable`; the Flatpak gets ready and waits for one click.
- HUMAN: on a real Ubuntu 24.04 desktop, check the password question
  appears once and later updates install without it.
