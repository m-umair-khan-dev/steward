# UX rules for Steward's interface

Read this before you add or change anything a person sees in Steward. It
applies to human contributors and AI agents alike, next to the working rules
in [AGENTS.md](../AGENTS.md).

The rules come from a UX audit of Steward done in December 2026 (task
P14-T63, see [PROGRESS.md](PROGRESS.md)). It compared Steward with Apple's
Human Interface Guidelines, the GNOME HIG, WCAG 2.2 and Nielsen Norman
Group's heuristics. The audit found 20 problems (F1–F20) and fixed them as
tasks T1–T48. Each section below says which finding it comes from, so the
code comments that cite `UX_GUIDELINES Fn` or `Tn` can be traced back here.

## 1. The principles in short

1. **Show what's going on.** Every action gets a visible response: a
   change on screen, a progress bar, a toast. Nothing happens silently.
2. **People are in control.** Destructive actions can be undone, and the
   way to undo stays on screen long enough to reach.
3. **Prevent errors, then explain them.** Check input while it is typed,
   say what is wrong next to the field, and keep the field open.
4. **Never leave a dead end.** An empty, loading or error page says what
   happened and offers the next step.
5. **Recognition over recall.** Icon buttons have tooltips, commands are
   in menus as well as on keys, and names aren't cut off without a way to
   read them.
6. **Everyone can use it.** Keyboard, screen reader, magnifier, large
   text, high contrast and right-to-left languages all work. This is not
   optional and not behind a setting.
7. **Follow the platform.** On GNOME, behave like a GNOME app; a future
   macOS port follows Apple's conventions (section 9).
8. **One design system.** Sizes, spacing, radii and colours come from
   `Theme`, never from literals.

## 2. The design system (F10, T1–T5, T8)

All of it lives in [Theme.qml](../crates/app/qml/Theme.qml).

| Use | Token |
|---|---|
| Text sizes | `Theme.textCaption` 11, `textBody` 13, `textBodyLarge` 14, `textTitle` 17, `textHeadline` 20, `textDisplay` 22 |
| Any other font size | `Theme.px(n)` |
| Spacing | `Theme.space1`–`space6`: 4, 8, 12, 16, 24, 32 |
| Corner radius | `radiusSmall` 4, `radiusMedium` 8, `radiusLarge` 12, `radiusCard` 14, `radiusDialog` 18 |
| Colours | named roles (`Theme.muted`, `faint`, `accent`, `focusRing`, …); `Theme.fillInk(a)` for ink on a coloured fill |

- **Text follows the system's text size** (F1, WCAG 1.4.4). Every font size
  goes through a text role or `Theme.px()`, which scale with GNOME's Large
  Text. `tests/tools/check_qml_tokens.py` fails on a literal font size above
  10 px (part of `make lint`).
- **Test at 1.5× text.** `STEWARD_TEXT_SCALE=1.5` forces it. Nothing may
  overlap or be cut off without a tooltip.

## 3. Contrast (F9, F14, T39, T41)

- Body and secondary text: **4.5:1** or more against what's behind it.
  Large text, icons, control edges and the focus ring: **3:1** or more
  (WCAG 1.4.3, 1.4.11).
- Don't pick a grey by eye. Use `Theme.ensureContrast(colour, against,
  ratio)`, which moves the colour's lightness until it passes, and
  `Theme.contrast(a, b)` to check. Text on a coloured fill (folder cards,
  badges) is checked against that fill in light and dark.
- **Stronger contrast** (Preferences › Appearance, key `ui-strict-contrast`,
  off by default) raises secondary text to 7:1 (WCAG AAA), and control
  edges and the focus ring to 4.5:1. It turns on by itself while High
  Contrast is on in GNOME's Settings › Accessibility. Then the switch shows
  on, can't be changed, and says why. New colours must respect
  `Theme.strictContrast` / `Theme.textMinimum`.
- `tests/theme/test_theme_contrast.py` checks the theme's roles. Add a
  case when you add a role.

## 4. Keyboard (F2, T6–T10)

- **Every control can be reached and used from the keyboard.** Tab moves
  between controls, F6 between the window's regions (sidebar, path bar,
  content), Escape returns. Space and Enter press the focused button.
- **Focus is visible.** Put a `FocusRing {}` inside every focusable
  control. It shows only for keyboard focus, because buttons don't take
  focus on click.
- Every user command is a named `GAction` (AGENTS rule 11) with a
  shortcut where it makes sense, and the shortcut is shown in menus and
  tooltips.

## 5. Screen readers and other assistive tools (F3, F4, F20, T11–T16)

- Every interactive item has `Accessible.name` and the right
  `Accessible.role`. Icon-only buttons also get a tooltip with the same
  words (F3).
- Items in a grid or list are selectable list items and say whether
  they are selected (F4). Changes in selection are announced.
- **Something fully transparent isn't in the accessibility tree.** Qt
  drops items with opacity 0. So if a control only appears on hover, voice
  control and screen readers can't find it until then. Steward handles
  this with `Theme.assistive`. It is true while a screen reader, magnifier
  or on-screen keyboard is on in GNOME's settings
  (`org.gnome.desktop.a11y.applications`). A hover-only control must then
  stay visible, as the folder ⓘ button does (F20). `STEWARD_ASSISTIVE=1`
  forces it for tests.
- Qt sends focus events to Orca, so moving keyboard focus is heard
  (scenario E14-51). Check by hand with Orca (Super+Alt+S) when you add a
  new kind of control.

## 6. Feedback, states and forms (F5–F8, T17–T28)

- **Undo toasts wait for the user.** The toast stays while the pointer is
  on it or its button has keyboard focus, and shows the shortcut (F7, WCAG
  2.2.1).
- **Empty, loading and error pages offer the next step** (F5). An empty
  folder offers New Folder where one can be made, but not in the Trash or a
  read-only folder (T28). Empty folders say "Empty", not "0 items" (F18).
- **Validate names as they're typed** and explain the problem under the
  field, which stays open (F6). Never close a dialog on bad input.
- **Long-running jobs show progress** with what is being done, not only a
  spinner (T22).
- **Names wrap to two lines** with a tooltip for the full name, instead of
  being cut to one line (F8, F15).
- Items that appear in a folder fade in; only really new ones, and not
  when animations are off (T25).

## 7. Layout, motion and right-to-left (F11, F12, T29–T35)

- **Smallest window: 480 × 294.** Check that the header, path bar and rail
  still fit.
- **Right-to-left works.** Qt mirrors anchors and Rows, but **not an
  explicit `x`**. Use anchors (`anchors.left` with `anchors.leftMargin`) or,
  where you must compute positions, mirror them: `x: rtl ? total - x - w : x`
  (see `flip()` in [FolderList.qml](../crates/app/qml/FolderList.qml)).
  Arrows such as Back and Forward turn round. `STEWARD_RTL=1` forces
  right-to-left for testing.
- **Motion respects the system.** Wrap animations in
  `enabled: Theme.motion`. It is off when GNOME's animations are off, and
  in test builds unless `STEWARD_MOTION=1`.
- **Small dialogs open as popovers** beside the button that opened them
  (`Sheet { popover: true }`). Big or blocking ones stay centred (T37).
- Effects and APIs newer than Qt 6.4 are probed at run time with a
  fallback (AGENTS rule 13, `STEWARD_LEGACY_FX=1`).

## 8. Layout switches (T41–T48)

Major visual changes from the audit can be turned off in Preferences ›
Appearance › Layout, one switch each. The section starts folded, because
few people need it; a disclosure header (a chevron that points to the end
when closed and down when open, as in the sidebar's Locations and the Tips
groups) opens it, by mouse, Space, Enter or a screen reader's Press, and
says "Expanded" or "Collapsed". Folded switches leave the Tab order.

| Key | Change |
|---|---|
| `ui-popovers` | Small dialogs as popovers |
| `ui-wrap-names` | Names on two lines |
| `ui-quiet-folders` | Folder cards say "Empty"; the ⓘ shows on hover, selection or focus |
| `ui-home-in-path` | "Home" with a house icon in the path |
| `ui-short-status` | Shorter status bar |
| `ui-group-label` | A "Group" label on the grouping control (off by default) |

Outside the Layout section, in Appearance:

| Key | Change |
|---|---|
| `ui-expand-kinds` | With Group by Kind, a kind folder opens its files below its row instead of filtering the view; a second click closes it. Off by default. The open folder reads as selected and says "Expanded" |
| `folder-sizes` | Show sizes on folders: each folder card, kind folders included, shows how much its contents take up under the item count. Off by default; the size stays in Properties and the preview. A screen reader reads the size only when it is shown |

The rule for new work:

- A **major visual change** that some people may not want gets a switch
  like these, on by default unless the product owner decides otherwise
  (`ui-group-label`, `ui-expand-kinds` and `folder-sizes` are off). A change in how
  something works, not only how it looks, goes in Appearance, outside the
  folded Layout section, so people can find it.
- **Hide what few people need behind a disclosure** (progressive
  disclosure), never behind a setting that is hard to find. The header
  stays in the Tab order, has a `FocusRing`, and is placed with anchors so
  it mirrors in right-to-left.
- **Accessibility fixes never get a switch.** Focus, contrast,
  screen-reader names and keyboard access are always on, because turning
  them off only harms the people who need them.
- Keep Preferences short. Add a switch only for a real change in how the
  window looks or works, not for small styling choices.

## 9. Writing

- Plain, short words; say what happens, not how it works inside.
- Sentence case for labels and titles. Buttons say what they do
  ("Move to Trash", not "OK").
- Every string goes through gettext (`p.t()` in QML) and is translated in
  all five languages before merging (AGENTS rule 11).

## 10. How to check your change

1. `make lint` (includes the font-size check) and `make test` (includes
   the contrast tests).
2. The UX scenarios in [tests/e2e/test_p14_ux.py](../tests/e2e/test_p14_ux.py)
   (E14-33 to E14-56): `make e2e k=test_p14_ux`. Add a scenario for a new
   behaviour.
3. Look at screenshots at the default size, at 480 × 294, at 1.5× text,
   in dark mode and in right-to-left.
4. For a new kind of control: Tab to it, use it with Space or Enter, and
   listen to it with Orca.
5. For the website: `make site-test` runs E6-14 (`site/tests/display.spec.ts`),
   every page on 35 screens from a 344 px folded phone to 4K, upright and
   on their side, iPhones and iPads in WebKit, and what a browser window
   really gets on a laptop (a 14" 1080p screen at 150 % is 1280 × 585;
   at 125 %, 1366 × 768, zoomed in and out). It fails when a page runs
   off the side, the header's links wrap, the header's height is not the
   one in `--header-h`, body text is under 16 px, a line runs past reading length,
   a picture has too few pixels for the screen's density, or a control on a
   touch screen is under 24 px with no room around it (WCAG 2.5.8).
   `DISPLAY_SHOTS=1` saves each page on each screen to look through.
   Screenshots go through `Shot.astro` (WebP at two widths, `srcset`, and a
   `sizes` that says how wide the picture is drawn); a new raster picture
   needs twice the pixels it is drawn at.
6. Website layout rules (P14-T83). Size things from the space the
   browser has, not from the screen's name: zoom and Windows' scaling
   change it, and a laptop is wide but short.
   - Anything that must be seen whole (the Try page's window) fits the
     height below the header (`innerHeight` less `--header-h`), worked out
     again on `resize`, which also fires on zoom.
   - Sticky parts and jump targets sit below `var(--header-h)`, never a
     fixed rem. The header publishes it, and 0 when it scrolls away
     (windows under 500 px tall).
   - The header measures itself: it drops its icons, then tightens, then
     gives the links their own row, whichever first fits. Never add a
     fixed breakpoint for it.
   - When stacking leaves the window under 72 % of the width (a wide, short
     laptop), the Try page puts the tour and buttons in a column beside it.
     Under 700 px with a mouse, or under 1152 px on touch, it shows large
     buttons in place of hotspots. Below 600 px wide the window scrolls
     rather than shrink past its controls.
   - Pictures are picked again after a zoom: the sharper `@2x` set once the
     window is drawn with more pixels than the 1x capture has.
   - Layout code must not wait only for an animation frame: hidden tabs,
     and headless WebKit in the test container, never draw one. Pair
     `requestAnimationFrame` with a short timer (LiveDemo's `fit()`).
   - Every place the tour points at is whole in its picture (a test checks
     it). A capture scrolls a control into view first (`into_view` in
     `tests/tools/capture_demo.py`), and warns about any link cut off at
     the window's edge.

## 11. Still open

- **T38.** Trim Preferences of settings few people use. This needs a
  product decision, and ideally usage data or user feedback.
- **T40.** macOS port: hide extensions by default, show shortcuts only
  in the main menus, ⌘ as the modifier, Apple's modifier order (⌃⌥⇧⌘).
  See [porting.md](porting.md).
- **Testing with real people.** The audit was an expert review. The
  biggest changes (popovers, two-line names, the quieter folder cards)
  should be checked with five to eight users. The accessibility work
  should also be checked with people who use a screen reader, magnifier or
  voice control.

## 12. References

- Apple Human Interface Guidelines:
  https://developer.apple.com/design/human-interface-guidelines
- GNOME Human Interface Guidelines: https://developer.gnome.org/hig/
- WCAG 2.2: https://www.w3.org/TR/WCAG22/
- Nielsen Norman Group, 10 usability heuristics:
  https://www.nngroup.com/articles/ten-usability-heuristics/
- Qt accessibility for QML:
  https://doc.qt.io/qt-6/accessible-qtquick.html
