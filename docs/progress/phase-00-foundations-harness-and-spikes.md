# Phase 0: Foundations, harness and spikes (complete)

| ID | Task | Status | Notes |
|---|---|---|---|
| P0-T01 | Repository skeleton | done | |
| P0-T02 | Cargo workspace | done | |
| P0-T03 | Docker images, Compose, Makefile | done | Images for 24.04, 26.04, 26.10 |
| P0-T04 | Hello window | done | |
| P0-T05 | Fixture home and guard | done | 13 generator tests |
| P0-T06 | Headless runner and end-to-end harness | done | Real key presses work (ADR 0003) |
| P0-T07 | CI workflow | done | Runs on GitHub on every pull request and push to main: the full gate on 26.10 and the .deb for 24.04, 26.04 and 26.10; `gate` is the required check on main (docs/release/releasing.md). GitHub's Ubuntu 24.04 runners block unprivileged user namespaces, which bwrap needs (thumbnails, search inside files: E1-09, E1-15, E7-08, E7-09 failed there); the workflow turns that AppArmor restriction off on the runner. The first GitHub runs also found: E2-03/E2-04 moved on before Ctrl+C took effect (they now wait for it, as E2-06 does); and Store::open could fail with "database is locked" when two processes opened a new app.db at once, because SQLite does not wait through busy_timeout for the WAL switch (220 of 300 local runs of the store race test failed; now it retries, 0 of 300). fixture_agreement's the_listing_follows_changes_on_disk then failed on GitHub: a file lookup that finished after a rename put the old name back in the listing; the folder model now drops lookups overtaken by a newer change to the same name (2 of 60 runs failed under load before, 0 of 200 after). E2-10 then failed the same way as E2-03 (the paste went to the folder before the copy had registered, so no "Could not" toast); every Ctrl+C/Ctrl+X in E2-05, E2-07, E2-10, E2-11 and E2-12 now waits for canPaste, and E2-12 waits for the paste before stopping the app |
| P0-S1 | Spike: library versions | done | ADR 0001 |
| P0-S2 | Spike: headless compositor | done | ADR 0002: mutter default, weston fallback |
| P0-S3 | Spike: accessibility tree and input | done | ADR 0003: both work |
| P0-S4 | Spike: GUI from the container | done | ADR 0004: Broadway on Docker Desktop |
| P0-S5 | Spike: bwrap in containers | done | ADR 0005: works without a fresh /proc |
| P0-S6 | Spike: Trash and monitors | done | ADR 0006: work on tmpfs |

Gate results on 26.10: lint ok; 6 Rust and 13 fixture tests pass; end-to-end
E0-01 to E0-05 plus the key-press harness test pass. The same also passed on
24.04 before ADR 0007.

Scenario fix recorded under rule 7: E0-02 first targeted a "Close" button by
role "button" (AT-SPI calls it "push button" on 24.04) and without a scope (the
window has its own "Close"). It now targets `within="About"`, and the helper
treats role names that changed between releases as the same.
