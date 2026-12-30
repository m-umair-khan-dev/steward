# ADR 0030: Install Pivot from Preferences › Extensions (PX-T02)

- Status: accepted
- Phase: PX (Pivot as a Steward extension)

## The question

Pivot, the converter, becomes a program of its own that Steward uses once
it is installed and turned on (Preferences › Extensions). The owner asked
for the Extensions page to install Pivot when it is missing, and for the
safety of doing that to be weighed. Installing a program as root from
inside a file manager is the riskiest thing Steward would do, so it must
not become a way to install anything else.

## Decision

- **The .deb editions:** the Install Pivot button runs
  `pkexec /usr/libexec/steward-update-helper install-pivot`, the helper
  that already installs Steward's own updates (ADR 0024).
  - **The administrator password every time.** Its own polkit action,
    `io.github.m_umair_khan_dev.steward.extension.install`, is
    `auth_admin`; the rule written for automatic updates does not name it.
  - **Nothing comes from Steward.** The verb takes no argument: the helper
    asks GitHub for the newest release of Pivot's own repository
    (`update::PIVOT_REPOSITORY`), takes the `pivot_…~ubuntu<release>_amd64.deb`
    for this Ubuntu and nothing else, checks it against the release's
    `SHA256SUMS`, checks that the package is `pivot` at the release's
    version, and only then installs it with apt.
  - **With Recommends.** Pivot's engines (FFmpeg, vips, Poppler, qpdf,
    Ghostscript, Pandoc, LibreOffice, ExifTool…) are its Recommends, so
    people who never heard of them get a Pivot that converts. Steward's own
    updates stay `--no-install-recommends`.
- **The Flatpak, the snap and builds from source:** Get Pivot opens Pivot's
  release page. Installing a package from inside a sandbox would need the
  permission to run commands on the host, which would open the sandbox to
  anything that controls Steward (as in ADR 0024).
- **What the page shows:** Pivot built into this Steward (the `pivot` build
  feature) has the switch; Pivot installed on its own is recognised by its
  D-Bus service file; missing shows the button, then what the install is
  doing, then whether it failed.

## Consequences

- A local program running as the person can start the install, but it
  cannot choose what is installed, and the password is asked each time.
- Trust rests on GitHub's TLS and the release's checksums, as for Steward's
  own updates. Signed releases would be the next step for both.
- Pivot's repository does not exist yet; its name is the owner's to settle
  (the constant changes with it). Until then the helper finds no release
  and the card says the install did not work.
- Its releases must publish `SHA256SUMS` beside the .debs, as Steward's do.
