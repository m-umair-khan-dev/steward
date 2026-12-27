# Phase 7: Developer and content tools (complete on 26.10)

| ID | Task | Status | Notes |
|---|---|---|---|
| P7-S1 | Spike: Git library | done | gix 0.90, read-only (status, sha1) |
| P7-T01 | Git chip | done | E7-01, E7-02 |
| P7-T02 | Open In | done | E7-03 |
| P7-T03 | Path-bar commands | done | E7-03 |
| P7-T04 | core::agents | done | ADR 0013; E7-04 |
| P7-T05 | Local servers with Stop | done | E7-05 |
| P7-T06 | AI Agents view | done | E7-04, E7-05 |
| P7-T07 | Markdown view | done | E7-06. Remote images (inline, reference and `<img>`) are removed before QML renders; local images only from the document's folder |
| P7-T08 | Bookmarks | done | E7-07. `ureq` (rustls) fetches title and picture, bounded in time and size; the Preferences switch turns it off. Four views; paste, drop, Add Link (Ctrl+Shift+L) |
| P7-T09 | Content search | done | E7-08, E7-09. The indexer reads text in `bwrap` (ADR 0005 profile) by running itself as `steward-indexer extract FILE`; 20 s limit; Home only, plus the `content-folders` setting (no Preferences UI for it yet). `poppler-utils` added to the image and to Recommends; `bubblewrap` added to Depends |
| P7-T10 | `steward` command-line tool | done | E7-10. Commands live in `steward_core::cli`; `steward` forwards them to the running window (or runs them at start-up); `steward-cli` does the same without Qt and starts `steward` when none runs (not packaged). Desktop action "Add Link". Man page updated |
| P7-T11 | Customisable shortcuts | done | E7-11. Changes are kept in the `shortcuts` setting (a{sas}) over the built-in table; Preferences › Shortcuts records a key (app shortcuts pause meanwhile), clears one, restores defaults, and refuses a key already in use with a message. A filter field finds a shortcut |

Notes:
- Scenario change (rule 7), E7-06: the check that "a remote image causes no
  request" looks at image syntax in the preview text, because a reference
  definition line (`[r]: http://…`) stays in the text as a link target and
  loads nothing; the test server's request log is the real proof.
- Scenario change (rule 7), E1-18: the scenario now takes up to four frames
  during the flight and needs one that differs from both the start and the
  end, instead of a single frame. One screenshot takes about a fifth of the
  0.7 s flight, so on a loaded machine the single frame sometimes landed at
  take-off (differences 0.56 to 0.97 against the 1.0 threshold). What it
  checks is unchanged: motion over several frames, not a jump.
- Fix found by the gate: when the index changed while search was open, the
  query ran again and the selection jumped back to the first result, so
  Enter could open a different file than the one chosen (E3-04 failed under
  load). A re-run now keeps the chosen result.
- Product owner's request (2026-11-22), outside DESIGN's task list: colour
  options. Style "System" takes Ubuntu's accent colour (GNOME 47+
  `accent-color`, or the Yaru variant on 24.04), live; Light and Dark offer
  Steward's own colours (purple, blue, teal, green, orange, rose, graphite),
  each with a light and a dark shade; folders follow the colour.
- 2026-11-21: the product owner deleted all Docker images and volumes to free
  disk space; the dev image and fixture were rebuilt.
