# Phase 4: Smart Downloads, Dual pane and Workspaces (complete on 26.10)

Gate on Ubuntu 26.10, 2026-11-20: `make check` green. Lint ok; 82 Rust tests
and 13 fixture tests pass; end-to-end E0-01 to E4-14 (64 scenarios) pass.

| ID | Task | Status | Notes |
|---|---|---|---|
| P4-T01 | `core::plan`, fake clock `STEWARD_FAKE_NOW` | done | L1 |
| P4-T02 | Tidy planner | done | L1 against the manifest |
| P4-T03 | Tidy plan dialog and run; one Undo; Ctrl+Shift+O | done | E4-01 to E4-05 |
| P4-T04 | `core::dupes` with a hash cache | done | L2 with planted duplicates |
| P4-T05 | Downloads panel: space by kind, suggestions (`PackageDb`) | done | E4-06, E4-07 |
| P4-T06 | Preference: which folder is Downloads | done | E4-08 |
| P4-T07 | Dual pane | done | E4-09, E4-10 |
| P4-T08 | Workspaces: model, sidebar, page, add by menu or drop | done | E4-11 |
| P4-T09 | Workspace resilience: inode, Locate…, unplugged, Alt+1–9 | done | E4-12, E4-13 |
| P4-T10 | Folder symbols and colours, attributes with a database fallback | done | E4-14 |

Decisions and findings:
- Index schema 2 (rebuilt by itself): a size index for duplicate candidates
  and the filesystem and inode of each entry for re-finding workspace items.
- Folder-symbol rules run in this order: chosen, special folders, projects
  (.git or a build file), name words, majority kind. Name words come before
  the majority kind because E4-14 wants "Invoices" (three PDFs) to show the
  receipt symbol and a mostly-PDF folder the PDF symbol.
- The fixture plants no Git repository; E4-14 creates `.git` in "School" so
  the rule is shown to work on contents, not names.
- E4-11's second volume is `/dev/shm`, a separate tmpfs in the container.
- Test environment: the e2e container's `/tmp` now allows running programs
  (Docker's tmpfs default is noexec), so tests can put stand-ins such as
  `dpkg-query` on PATH as DESIGN.md §10.2 intends.

Bugs found and fixed:
- Return in the rename field also reached the folder view (Qt's TextInput
  passes Return on after "accepted") and opened the item just renamed. Seen
  as "No app could open notes.txt" in E2-01 since Phase 2; E2-01 now checks.
- The workspace banner rendered dark grey: the colour helper did not accept
  colour names.
