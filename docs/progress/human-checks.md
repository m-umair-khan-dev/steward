# Blocked / waiting for a human

- **Phase 15, with a real business account:** save an Office file into a
  synced SharePoint library and check that it is sent once, with no conflict
  copy; edit it on the web while it is open in LibreOffice and check that
  the newer version arrives after LibreOffice is closed.
  Then for ADR 0028: open a document in LibreOffice and check that Word shows
  it as locked; open it in Word first and check that Steward says it is in
  use; change it on both sides and check the version history. Once more with
  a personal account.

- **P14-T80, a brand decision:** approve or change the mascot drafted in the
  fixture's `wallpaper-4.png` (Steward's folder icon with a face, its three sheets
  as a crest, holding a lantern; drawn by `mascot()` in
  `tests/tools/make_fixture_media.py`). Until then it appears only in that one
  wallpaper, never in the app or its icon.

- **P6-T17, done by the owner (2026-12-15):** the Reviews category exists and Sponsorships is ticked, so reviews and the Sponsor button work.

- Optional (ADR 0022's caveat): time the int8 model on a 2020 laptop
  without AVX-VNNI. No longer a gate for P13-T05.
- Optional (ADR 0021): on a real desktop with Snapper, run the command the
  Versions tab shows and check that the copies appear (the container check
  had no Snapper service, so the command was run with `--no-dbus`).

- Snap: every release reaches the edge channel from CI (1.12.0 is
  revision 14). Stable is still 1.3.2 (revision 4); promote when wanted:
  `snapcraft release steward 14 stable`.
- Now that this machine uses Docker Engine, run `make app` once and confirm
  the window opens on the desktop (ADR 0004).
- P1-T16: sign off the look against the reference captures.
- E1-17: check that pointing at the rail slides the sidebar out (pointer input
  is not automated).
- P2-T05: drag files between Steward and Files (Nautilus) both ways; Ctrl-drag
  copies; copy in one and paste in the other.
- Phase 3: index a real, large home; watch CPU, disk activity and battery
  behaviour (the indexer runs at nice 19; the systemd unit adds idle I/O).
- Phase 4: Tidy a copy of a real, messy Downloads folder and judge the
  result. Check a workspace item on a real external drive after unplugging
  and replugging (shown greyed with the drive's name while unplugged).
- Phase 5: on a real Ubuntu install, compare Smart Clean's sizes with `du`,
  compare About with Settings › System › About, and read every suggestion's
  reason for clarity. Check the sidebar's Installed count against
  `apt list --installed`, `snap list` and `flatpak list`.
- Phase 8, on real 24.04 and 26.04 desktops (P8-S1 was built on the
  fallbacks, ADR 0014):
  - turn on "Open the Shelf with a key" and press Ctrl+Alt+Space from
    another app; check it appears in Settings › Keyboard › Custom Shortcuts
    and goes away when turned off;
  - drag files from Files and from Steward into Holding and onto a pinned
    folder (Ctrl copies); drag a held file out into another app;
  - where GNOME places the Shelf window, and whether it should stay on top;
  - the tray icon in the top bar (needs the Ubuntu AppIndicator extension):
    click opens and closes the Shelf, middle click shows the window;
  - "Open at login": log out and in; Steward should start with no window;
  - Activities search: type a workspace's name; a link; a collection;
  - decide whether the portal route for the key is worth adding on 26.04,
    and decision O4 (is the Shell extension, P8-T05, in scope).
- Phase 9: load `browser-extension/extension` in Firefox (about:debugging)
  with the packaged Steward and save a page; sign it on addons.mozilla.org;
  publish in the Chrome Web Store and fill in its ID; decide whether to
  submit the Flatpak to Flathub (needs the public repository and app ID).
- Phase 7: try Open In with the terminals and editors actually installed;
  check the AI Agents numbers against a real machine's usage.
- Phase 6 (from DESIGN.md's HUMAN list):
  - trademark search for the name Steward (ADR 0016);
  - review the five translations, or mark them beta;
  - create the project signing key and store it as APT_SIGNING_KEY in CI;
  - choose hosting and DNS; set the repository URL in Cargo.toml and the
    placeholder addresses (maintainer, security, conduct, metainfo, the
    download page);
  - install from staging on real 24.04 and 26.04 machines and use it for a
    day;
  - one pass with the Orca screen reader;
  - measure launch and memory on real hardware (docs/performance/perf.md);
  - file the performance issues listed in docs/performance/perf.md.
- P9-T03 (more languages, hosted translation service) is on hold by the
  product owner's decision (2026-11-23).
- Website (P6-T10) resumed 2026-12-13 and is on GitHub Pages (ADR 0018).
  The apt repository it once described is still planned; the download page
  points at the .debs on GitHub Releases.
- 2026-11-23: this machine moved from Docker Desktop to Docker Engine
  (Ubuntu's docker.io) at the product owner's request: Docker Desktop's
  virtual disk had grown to 85 GB and never gave space back, and its 3.8 GB
  VM crashed under load. The Engine keeps data in /var/lib/docker; the user
  is in the `docker` group (effective after logging in again).
- **P14-T63, T64 and T69, after the release that carries them:**
  - Open the right-click menus, the ••• menu, Preferences, the Shelf and a few dialogs. Check that they open as quickly as before and look the same: shadows, blur, animations.
  - Turn on Orca (Super+Alt+S) and the screen magnifier. Press Tab through the toolbar, F6 between regions, and through a dialog. Check that each control is read and that the magnifier follows the focus.
