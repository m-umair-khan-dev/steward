// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The folder model under a burst of changes (P14-T66): a copy or an
//! extraction into the open folder. The listing must end up exactly what is
//! on disk, and the changes must reach the window in batches, not one by
//! one (each change made the window sort the whole folder again: 3,000 new
//! files in a folder of 10,000 kept it from responding for over 5 s).

use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gio::prelude::*;
use steward_core::{FileEntry, FolderModel, LoadState};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("steward-burst-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs the model's async work on a private main context until `done` holds.
fn run_until(ctx: &glib::MainContext, timeout: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !done() {
        assert!(Instant::now() < deadline, "timed out");
        ctx.iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn listed(model: &FolderModel) -> BTreeSet<String> {
    let store = model.store();
    (0..store.n_items())
        .map(|i| {
            store
                .item(i)
                .and_downcast::<FileEntry>()
                .unwrap()
                .name()
                .to_string()
        })
        .collect()
}

fn on_disk(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

fn load(ctx: &glib::MainContext, dir: &Path) -> FolderModel {
    let model = FolderModel::new();
    model.load(&gio::File::for_path(dir));
    run_until(ctx, Duration::from_secs(10), || {
        model.state() != LoadState::Loading
    });
    assert_eq!(model.state(), LoadState::Ready);
    model
}

#[test]
fn a_burst_of_changes_ends_with_the_listing_matching_the_disk() {
    let dir = folder("match");
    for i in 0..2000 {
        std::fs::write(dir.join(format!("old{i}.txt")), "x").unwrap();
    }
    let ctx = glib::MainContext::new();
    ctx.with_thread_default(|| {
        let model = load(&ctx, &dir);
        assert_eq!(listed(&model).len(), 2000);

        for i in 0..1000 {
            std::fs::write(dir.join(format!("new{i}.txt")), "y").unwrap();
        }
        for i in 0..100 {
            std::fs::remove_file(dir.join(format!("old{i}.txt"))).unwrap();
        }
        for i in 100..150 {
            std::fs::rename(
                dir.join(format!("old{i}.txt")),
                dir.join(format!("renamed{i}.txt")),
            )
            .unwrap();
        }
        // A file that comes and goes within the burst is not left behind.
        std::fs::write(dir.join("brief.tmp"), "z").unwrap();
        std::fs::remove_file(dir.join("brief.tmp")).unwrap();

        let disk = on_disk(&dir);
        run_until(&ctx, Duration::from_secs(20), || listed(&model) == disk);
        // And it stays that way once the monitor is quiet.
        let settle = Instant::now() + Duration::from_millis(500);
        run_until(&ctx, Duration::from_secs(5), || Instant::now() > settle);
        assert_eq!(listed(&model), disk);
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_burst_reaches_the_window_in_batches() {
    let dir = folder("batches");
    for i in 0..2000 {
        std::fs::write(dir.join(format!("old{i}.txt")), "x").unwrap();
    }
    let ctx = glib::MainContext::new();
    ctx.with_thread_default(|| {
        let model = load(&ctx, &dir);
        let signals = Rc::new(Cell::new(0u32));
        let counter = signals.clone();
        model
            .store()
            .connect_items_changed(move |_, _, _, _| counter.set(counter.get() + 1));

        for i in 0..1000 {
            std::fs::write(dir.join(format!("new{i}.txt")), "y").unwrap();
        }
        let disk = on_disk(&dir);
        let started = Instant::now();
        run_until(&ctx, Duration::from_secs(20), || listed(&model) == disk);
        eprintln!(
            "{} list changes for 1,000 new files; listing current after {:?}",
            signals.get(),
            started.elapsed()
        );
        // One change at a time sent 1,000 signals (and as many sorts of the
        // window). In batches of at most one per 100 ms it is a few dozen
        // even on a slow machine.
        assert!(
            signals.get() < 100,
            "{} list changes for 1,000 new files",
            signals.get()
        );
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lone_change_is_applied_without_waiting() {
    let dir = folder("lone");
    let ctx = glib::MainContext::new();
    ctx.with_thread_default(|| {
        let model = load(&ctx, &dir);
        let started = Instant::now();
        std::fs::write(dir.join("one.txt"), "x").unwrap();
        run_until(&ctx, Duration::from_secs(5), || {
            listed(&model).contains("one.txt")
        });
        // No batching delay for a single change (the monitor itself and
        // the lookup take a few milliseconds).
        assert!(
            started.elapsed() < Duration::from_millis(1500),
            "took {:?}",
            started.elapsed()
        );
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
