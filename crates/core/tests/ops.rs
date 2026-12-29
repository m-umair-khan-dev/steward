// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! L2 tests for the operations engine (P2-T01, P2-T02) on a real filesystem.

use std::collections::VecDeque;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gio::prelude::*;

use steward_core::ops::{
    Answer, Choice, Context, FailReason, Outcome, Report, Request, Trash, Worker,
};
use steward_core::store::Store;

struct Place {
    root: PathBuf,
}

impl Place {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("steward-ops-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home")).unwrap();
        Self { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.home().join(rel)
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    fn worker(&self) -> Worker {
        Worker::new(
            Store::open(&self.root.join("app.db")).unwrap(),
            Trash::new(self.root.join("home/.local/share/Trash")),
        )
    }

    fn trash(&self) -> Trash {
        Trash::new(self.root.join("home/.local/share/Trash"))
    }

    /// Every path under home (except the Trash) with its contents.
    fn snapshot(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        walk(&self.home(), &self.home(), &mut out);
        out.sort();
        out
    }
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let rel = path.strip_prefix(base).unwrap().display().to_string();
        if rel.starts_with(".local") {
            continue;
        }
        let meta = path.symlink_metadata().unwrap();
        if meta.file_type().is_symlink() {
            out.push((
                rel,
                format!("-> {}", std::fs::read_link(&path).unwrap().display()),
            ));
        } else if meta.is_dir() {
            out.push((rel.clone(), "/".into()));
            walk(base, &path, out);
        } else {
            out.push((rel, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[derive(Default)]
struct Ctx {
    answers: VecDeque<Answer>,
    asked: Vec<String>,
    cancel: gio::Cancellable,
    cancel_after_bytes: Option<u64>,
    progress_calls: usize,
}

impl Context for Ctx {
    fn progress(
        &mut self,
        bytes: u64,
        _total: u64,
        _items: u64,
        _total_items: u64,
        _current: &str,
    ) {
        self.progress_calls += 1;
        if self.cancel_after_bytes.is_some_and(|limit| bytes >= limit) {
            self.cancel.cancel();
        }
    }
    fn ask(&mut self, name: &str, _folder: &Path) -> Answer {
        self.asked.push(name.to_string());
        self.answers.pop_front().expect("an answer for the clash")
    }
    fn cancellable(&self) -> &gio::Cancellable {
        &self.cancel
    }
}

fn run(worker: &Worker, request: Request) -> Report {
    worker.run(&request, "test", &mut Ctx::default())
}

fn answer(choice: Choice) -> Answer {
    Answer {
        choice,
        apply_to_all: false,
    }
}

fn state(worker: &Worker, batch: i64) -> String {
    worker.store.batch(batch).unwrap().unwrap().state
}

// --- each operation -------------------------------------------------------------

#[test]
fn new_folder_and_rename_then_undo_both() {
    let place = Place::new("e2-01");
    let file = place.write("a.txt", "A");
    let worker = place.worker();
    let before = place.snapshot();

    let made = run(
        &worker,
        Request::NewFolder {
            parent: place.home(),
            name: "untitled folder".into(),
        },
    );
    assert_eq!(made.created, vec![place.path("untitled folder")]);
    assert!(place.path("untitled folder").is_dir());
    // A second one gets a free name.
    let again = run(
        &worker,
        Request::NewFolder {
            parent: place.home(),
            name: "untitled folder".into(),
        },
    );
    assert_eq!(again.created, vec![place.path("untitled folder (2)")]);

    run(
        &worker,
        Request::Rename {
            source: file,
            name: "b.txt".into(),
        },
    );
    assert!(place.path("b.txt").exists() && !place.path("a.txt").exists());

    for _ in 0..3 {
        let undo = run(&worker, Request::Undo);
        assert_eq!(undo.outcome, Outcome::Undo);
        assert!(undo.failed.is_empty(), "{:?}", undo.failed);
    }
    assert_eq!(place.snapshot(), before);
}

#[test]
fn rename_refuses_a_taken_name_and_bad_names() {
    let place = Place::new("rename-taken");
    let a = place.write("a.txt", "A");
    place.write("b.txt", "B");
    let worker = place.worker();
    let report = run(
        &worker,
        Request::Rename {
            source: a.clone(),
            name: "b.txt".into(),
        },
    );
    assert_eq!(report.failed[0].reason, FailReason::NameTaken);
    assert_eq!(std::fs::read_to_string(place.path("b.txt")).unwrap(), "B");
    let bad = run(
        &worker,
        Request::Rename {
            source: a,
            name: "../x".into(),
        },
    );
    assert_eq!(bad.failed.len(), 1);
    assert!(
        worker.store.batches().unwrap().is_empty(),
        "failed batches are not kept"
    );
}

#[test]
fn trash_three_files_then_undo_restores_paths_and_times() {
    let place = Place::new("e2-02");
    let worker = place.worker();
    let files: Vec<PathBuf> = ["x.txt", "y.txt", "sub/z.txt"]
        .iter()
        .map(|n| place.write(n, n))
        .collect();
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for f in &files {
        std::fs::File::options()
            .write(true)
            .open(f)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    let before = place.snapshot();

    let report = run(
        &worker,
        Request::Trash {
            sources: files.clone(),
        },
    );
    assert_eq!(report.done, 3);
    assert!(files.iter().all(|f| !f.exists()));
    let items = place.trash().list();
    assert_eq!(items.len(), 3);
    assert!(items.iter().all(|i| files.contains(&i.original)));

    let undo = run(&worker, Request::Undo);
    assert!(undo.failed.is_empty());
    assert_eq!(place.snapshot(), before);
    for f in &files {
        assert_eq!(
            f.metadata().unwrap().modified().unwrap(),
            old,
            "{f:?} keeps its time"
        );
    }
    assert!(place.trash().list().is_empty());
}

#[test]
fn trashing_the_same_name_twice_keeps_both_in_the_trash() {
    let place = Place::new("trash-twice");
    let worker = place.worker();
    run(
        &worker,
        Request::Trash {
            sources: vec![place.write("a.txt", "1")],
        },
    );
    run(
        &worker,
        Request::Trash {
            sources: vec![place.write("a.txt", "2")],
        },
    );
    let items = place.trash().list();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|i| i.original == place.path("a.txt")));
    // Undo puts back the second; the first cannot come back over it.
    run(&worker, Request::Undo);
    assert_eq!(std::fs::read_to_string(place.path("a.txt")).unwrap(), "2");
    let blocked = run(&worker, Request::Undo);
    assert_eq!(blocked.failed[0].reason, FailReason::NameTaken);
    assert_eq!(std::fs::read_to_string(place.path("a.txt")).unwrap(), "2");
}

#[test]
fn copy_two_files_then_undo_removes_only_the_copies() {
    let place = Place::new("e2-03");
    let worker = place.worker();
    let a = place.write("src/a.txt", "A");
    let b = place.write("src/b.txt", "B");
    std::fs::create_dir(place.path("dst")).unwrap();
    place.write("dst/keep.txt", "K");
    let before = place.snapshot();

    let report = run(
        &worker,
        Request::Copy {
            sources: vec![a.clone(), b.clone()],
            dest: place.path("dst"),
        },
    );
    assert_eq!(report.done, 2);
    assert_eq!(
        std::fs::read_to_string(place.path("dst/a.txt")).unwrap(),
        "A"
    );
    assert!(a.exists() && b.exists());

    run(&worker, Request::Undo);
    assert_eq!(place.snapshot(), before);
    // Redo makes the copies again.
    let redo = run(&worker, Request::Redo);
    assert_eq!(redo.outcome, Outcome::Redo);
    assert!(place.path("dst/a.txt").exists() && place.path("dst/b.txt").exists());
}

#[test]
fn copying_a_folder_copies_everything_and_links_as_links() {
    let place = Place::new("copy-tree");
    let worker = place.worker();
    place.write("tree/one.txt", "1");
    place.write("tree/deep/two.txt", "2");
    std::os::unix::fs::symlink("one.txt", place.path("tree/link")).unwrap();
    std::fs::create_dir(place.path("out")).unwrap();
    run(
        &worker,
        Request::Copy {
            sources: vec![place.path("tree")],
            dest: place.path("out"),
        },
    );
    assert_eq!(
        std::fs::read_to_string(place.path("out/tree/deep/two.txt")).unwrap(),
        "2"
    );
    let link = place.path("out/tree/link");
    assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_link(link).unwrap(), Path::new("one.txt"));
}

#[test]
fn cut_and_paste_then_undo_moves_back() {
    let place = Place::new("e2-04");
    let worker = place.worker();
    let a = place.write("src/a.txt", "A");
    let dir = place.write("src/folder/inner.txt", "I");
    std::fs::create_dir(place.path("dst")).unwrap();
    let before = place.snapshot();
    let inode = a.metadata().unwrap().ino();

    run(
        &worker,
        Request::Move {
            sources: vec![a.clone(), dir.parent().unwrap().into()],
            dest: place.path("dst"),
        },
    );
    assert!(!a.exists() && place.path("dst/a.txt").exists());
    assert_eq!(
        place.path("dst/a.txt").metadata().unwrap().ino(),
        inode,
        "a rename, not a copy"
    );
    assert!(place.path("dst/folder/inner.txt").exists());

    run(&worker, Request::Undo);
    assert_eq!(place.snapshot(), before);
}

#[test]
fn a_folder_cannot_move_into_itself() {
    let place = Place::new("into-itself");
    let worker = place.worker();
    place.write("f/inner/x.txt", "x");
    let report = run(
        &worker,
        Request::Move {
            sources: vec![place.path("f")],
            dest: place.path("f/inner"),
        },
    );
    assert_eq!(report.failed.len(), 1);
    assert!(place.path("f/inner/x.txt").exists());
}

#[test]
fn duplicate_keeps_both() {
    let place = Place::new("duplicate");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    let report = run(&worker, Request::Duplicate { sources: vec![a] });
    assert_eq!(report.created, vec![place.path("a (2).txt")]);
    // Pasting a copy into the same folder also keeps both, without asking.
    let mut ctx = Ctx::default();
    worker.run(
        &Request::Copy {
            sources: vec![place.path("a.txt")],
            dest: place.home(),
        },
        "t",
        &mut ctx,
    );
    assert!(ctx.asked.is_empty());
    assert!(place.path("a (3).txt").exists());
}

// --- clashes (E2-05) ---------------------------------------------------------------

#[test]
fn clash_keep_both_replace_and_skip() {
    let place = Place::new("e2-05");
    let worker = place.worker();
    let src = place.write("src/report.pdf", "new");
    place.write("dst/report.pdf", "old");
    let dest = place.path("dst");

    let mut ctx = Ctx {
        answers: [answer(Choice::Skip)].into(),
        ..Default::default()
    };
    let skip = worker.run(
        &Request::Copy {
            sources: vec![src.clone()],
            dest: dest.clone(),
        },
        "t",
        &mut ctx,
    );
    assert_eq!((skip.done, skip.skipped), (0, 1));
    assert_eq!(
        std::fs::read_to_string(dest.join("report.pdf")).unwrap(),
        "old"
    );

    let mut ctx = Ctx {
        answers: [answer(Choice::KeepBoth)].into(),
        ..Default::default()
    };
    worker.run(
        &Request::Copy {
            sources: vec![src.clone()],
            dest: dest.clone(),
        },
        "t",
        &mut ctx,
    );
    assert_eq!(
        std::fs::read_to_string(dest.join("report (2).pdf")).unwrap(),
        "new"
    );
    assert_eq!(
        std::fs::read_to_string(dest.join("report.pdf")).unwrap(),
        "old"
    );

    let mut ctx = Ctx {
        answers: [answer(Choice::Replace)].into(),
        ..Default::default()
    };
    worker.run(
        &Request::Copy {
            sources: vec![src.clone()],
            dest: dest.clone(),
        },
        "t",
        &mut ctx,
    );
    assert_eq!(
        std::fs::read_to_string(dest.join("report.pdf")).unwrap(),
        "new"
    );
    let trashed = place.trash().list();
    assert_eq!(trashed.len(), 1, "the replaced file went to the Trash");

    // Undo of Replace: the new copy leaves, the old file comes back.
    run(&worker, Request::Undo);
    assert_eq!(
        std::fs::read_to_string(dest.join("report.pdf")).unwrap(),
        "old"
    );
}

#[test]
fn apply_to_all_asks_once() {
    let place = Place::new("apply-all");
    let worker = place.worker();
    let sources: Vec<PathBuf> = (0..3)
        .map(|i| place.write(&format!("src/{i}.txt"), "n"))
        .collect();
    for i in 0..3 {
        place.write(&format!("dst/{i}.txt"), "o");
    }
    let mut ctx = Ctx {
        answers: [Answer {
            choice: Choice::Skip,
            apply_to_all: true,
        }]
        .into(),
        ..Default::default()
    };
    let report = worker.run(
        &Request::Copy {
            sources,
            dest: place.path("dst"),
        },
        "t",
        &mut ctx,
    );
    assert_eq!(ctx.asked.len(), 1);
    assert_eq!(report.skipped, 3);
}

// --- undo rules (E2-06 and friends) -------------------------------------------------

#[test]
fn undo_never_overwrites_and_ends_partial() {
    let place = Place::new("e2-06");
    let worker = place.worker();
    let a = place.write("a.txt", "mine");
    let b = place.write("b.txt", "b");
    std::fs::create_dir(place.path("dst")).unwrap();
    let report = run(
        &worker,
        Request::Move {
            sources: vec![a.clone(), b.clone()],
            dest: place.path("dst"),
        },
    );
    let batch = report.batch.unwrap();
    std::fs::write(&a, "someone else's").unwrap();

    let undo = run(&worker, Request::Undo);
    assert_eq!(undo.failed.len(), 1);
    assert_eq!(undo.failed[0].path, a);
    assert_eq!(undo.failed[0].reason, FailReason::NameTaken);
    assert_eq!(
        std::fs::read_to_string(&a).unwrap(),
        "someone else's",
        "nothing overwritten"
    );
    assert_eq!(
        std::fs::read_to_string(place.path("dst/a.txt")).unwrap(),
        "mine",
        "left where it was"
    );
    assert!(b.exists(), "the other file came back");
    assert_eq!(state(&worker, batch), "partial");
}

#[test]
fn undo_reports_items_that_are_gone() {
    let place = Place::new("gone");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    run(
        &worker,
        Request::Rename {
            source: a,
            name: "b.txt".into(),
        },
    );
    std::fs::remove_file(place.path("b.txt")).unwrap();
    let undo = run(&worker, Request::Undo);
    assert_eq!(undo.failed[0].reason, FailReason::Gone);
}

#[test]
fn redo_chain_and_a_new_action_ends_it() {
    let place = Place::new("redo");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    run(
        &worker,
        Request::Rename {
            source: a,
            name: "b.txt".into(),
        },
    );
    run(
        &worker,
        Request::Rename {
            source: place.path("b.txt"),
            name: "c.txt".into(),
        },
    );
    run(&worker, Request::Undo);
    run(&worker, Request::Undo);
    assert!(place.path("a.txt").exists());
    run(&worker, Request::Redo);
    assert!(
        place.path("b.txt").exists(),
        "redo repeats the oldest undone first"
    );
    run(&worker, Request::Redo);
    assert!(place.path("c.txt").exists());
    run(&worker, Request::Undo);
    run(
        &worker,
        Request::NewFolder {
            parent: place.home(),
            name: "n".into(),
        },
    );
    let none = run(&worker, Request::Redo);
    assert_eq!(none.done, 0, "a new action ends the redo chain");
    assert!(place.path("b.txt").exists());
}

#[test]
fn undoing_the_action_that_ended_the_redo_chain_does_not_bring_it_back() {
    // Found by the E14-03 model with random examples: New folder, Undo,
    // Trash a file, Undo, Redo made the folder again instead of trashing.
    let place = Place::new("redo-ended");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    run(
        &worker,
        Request::NewFolder {
            parent: place.home(),
            name: "n".into(),
        },
    );
    run(&worker, Request::Undo);
    assert!(!place.path("n").exists());
    run(
        &worker,
        Request::Trash {
            sources: vec![a.clone()],
        },
    );
    run(&worker, Request::Undo);
    assert!(a.exists(), "undo put the file back");
    let redo = run(&worker, Request::Redo);
    assert_eq!(redo.done, 1);
    assert!(!a.exists(), "redo trashes the file again");
    assert!(
        !place.path("n").exists(),
        "the older undone folder stays gone"
    );
    let none = run(&worker, Request::Redo);
    assert_eq!(none.done, 0, "nothing more to redo");
}

#[test]
fn undo_survives_reopening_the_journal() {
    let place = Place::new("e2-12");
    let a = place.write("a.txt", "A");
    std::fs::create_dir(place.path("dst")).unwrap();
    run(
        &place.worker(),
        Request::Move {
            sources: vec![a.clone()],
            dest: place.path("dst"),
        },
    );
    let reopened = place.worker();
    run(&reopened, Request::Undo);
    assert!(a.exists());
}

#[test]
fn the_journal_keeps_fifty_batches() {
    let place = Place::new("keep");
    let worker = place.worker();
    for i in 0..55 {
        run(
            &worker,
            Request::NewFolder {
                parent: place.home(),
                name: format!("f{i}"),
            },
        );
    }
    assert_eq!(worker.store.batches().unwrap().len(), 50);
}

// --- trash view (E2-09) --------------------------------------------------------------

#[test]
fn restore_from_the_trash_and_empty_it() {
    let place = Place::new("e2-09");
    let worker = place.worker();
    let a = place.write("docs/a.txt", "A");
    let b = place.write("b.txt", "B");
    run(
        &worker,
        Request::Trash {
            sources: vec![a.clone()],
        },
    );
    run(
        &worker,
        Request::Trash {
            sources: vec![b.clone()],
        },
    );

    let item = place
        .trash()
        .list()
        .into_iter()
        .find(|i| i.original == a)
        .unwrap();
    run(
        &worker,
        Request::Restore {
            items: vec![item.path],
        },
    );
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "A");

    let emptied = run(&worker, Request::EmptyTrash);
    assert_eq!(emptied.done, 1);
    assert!(place.trash().list().is_empty());
    // Undo now skips the batch whose item is gone for good: the next
    // candidate is the restore, which sends a.txt back to the Trash.
    let undo = run(&worker, Request::Undo);
    assert_eq!(undo.kind, "restore");
    assert!(!a.exists() && !b.exists());
}

// --- cancel, failures, crash ------------------------------------------------------------

#[test]
fn cancelling_a_copy_leaves_no_partial_file() {
    let place = Place::new("e2-07");
    let worker = place.worker();
    let big = place.path("big.iso");
    let file = std::fs::File::create(&big).unwrap();
    file.set_len(64 * 1024 * 1024).unwrap(); // sparse
    std::fs::create_dir(place.path("dst")).unwrap();
    let mut ctx = Ctx {
        cancel_after_bytes: Some(1),
        ..Default::default()
    };
    let report = worker.run(
        &Request::Copy {
            sources: vec![big],
            dest: place.path("dst"),
        },
        "t",
        &mut ctx,
    );
    assert!(report.cancelled);
    assert!(ctx.progress_calls > 0);
    assert!(!place.path("dst/big.iso").exists(), "no partial file");
    assert!(
        worker.store.batches().unwrap().is_empty(),
        "nothing done, nothing journaled"
    );
}

#[test]
fn paste_into_a_read_only_folder_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("e2-10");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    let locked = place.path("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::write(locked.join("probe"), "").is_ok() {
        return; // running as root: permissions are not enforced
    }
    let before = place.snapshot();
    let report = run(
        &worker,
        Request::Copy {
            sources: vec![a.clone()],
            dest: locked.clone(),
        },
    );
    assert_eq!(report.failed[0].reason, FailReason::PermissionDenied);
    let moved = run(
        &worker,
        Request::Move {
            sources: vec![a],
            dest: locked.clone(),
        },
    );
    assert_eq!(moved.failed.len(), 1);
    assert_eq!(place.snapshot(), before);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn trashing_a_link_to_a_folder_keeps_the_folder() {
    let place = Place::new("e2-14");
    let worker = place.worker();
    place.write("target/inside.txt", "keep");
    let link = place.path("link");
    std::os::unix::fs::symlink(place.path("target"), &link).unwrap();
    run(
        &worker,
        Request::Trash {
            sources: vec![link.clone()],
        },
    );
    assert!(link.symlink_metadata().is_err());
    assert_eq!(
        std::fs::read_to_string(place.path("target/inside.txt")).unwrap(),
        "keep"
    );
    run(&worker, Request::EmptyTrash);
    assert_eq!(
        std::fs::read_to_string(place.path("target/inside.txt")).unwrap(),
        "keep"
    );
}

#[test]
fn a_batch_left_running_is_recovered_as_partial() {
    let place = Place::new("e2-11");
    let store = Store::open(&place.root.join("app.db")).unwrap();
    use steward_core::ops::journal::Action;
    let a = place.write("dst/a.txt", "moved before the crash");
    let b = place.write("src/b.txt", "not moved");
    let batch = store.begin_batch("move", "Move 2 items").unwrap();
    store
        .add_step(
            batch,
            1,
            Action::Move,
            Some(&place.path("src/a.txt")),
            Some(&a),
        )
        .unwrap();
    store
        .add_step(
            batch,
            2,
            Action::Move,
            Some(&b),
            Some(&place.path("dst/b.txt")),
        )
        .unwrap();
    drop(store);

    let store = Store::open(&place.root.join("app.db")).unwrap();
    let open = store.recover().unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(store.batch(batch).unwrap().unwrap().state, "partial");
    let steps = store.steps(batch).unwrap();
    assert_eq!(steps[0].state, "done");
    assert_eq!(steps[1].state, "failed");
    // Undo puts back what moved.
    let worker = Worker::new(store, place.trash());
    run(&worker, Request::Undo);
    assert!(place.path("src/a.txt").exists() && b.exists());
}

#[test]
fn copies_keep_holes_times_and_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("sparse");
    let worker = place.worker();
    let src = place.path("disk.img");
    {
        use std::io::{Seek, SeekFrom, Write};
        let mut f = std::fs::File::create(&src).unwrap();
        f.write_all(b"head").unwrap();
        f.seek(SeekFrom::Start(256 * 1024 * 1024)).unwrap();
        f.write_all(b"tail").unwrap();
    }
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o640)).unwrap();
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    std::fs::File::options()
        .write(true)
        .open(&src)
        .unwrap()
        .set_modified(old)
        .unwrap();
    std::fs::create_dir(place.path("out")).unwrap();
    run(
        &worker,
        Request::Copy {
            sources: vec![src.clone()],
            dest: place.path("out"),
        },
    );
    let copy = place.path("out/disk.img");
    let (a, b) = (src.metadata().unwrap(), copy.metadata().unwrap());
    assert_eq!(a.len(), b.len());
    assert!(
        b.blocks() * 512 < 16 * 1024 * 1024,
        "the hole stayed a hole ({} blocks)",
        b.blocks()
    );
    assert_eq!(b.modified().unwrap(), old);
    assert_eq!(b.permissions().mode() & 0o777, 0o640);
    let bytes = std::fs::read(&copy).unwrap();
    assert_eq!(&bytes[..4], b"head");
    assert_eq!(&bytes[bytes.len() - 4..], b"tail");
}

#[test]
fn drops_move_by_default_and_copy_with_ctrl() {
    use steward_core::ops::drop_request;
    let place = Place::new("drop");
    let a = place.write("src/a.txt", "A");
    let folder = place.path("src");
    let dest = place.path("dst");
    std::fs::create_dir(&dest).unwrap();
    assert_eq!(
        drop_request(std::slice::from_ref(&a), &dest, false),
        Some(Request::Move {
            sources: vec![a.clone()],
            dest: dest.clone()
        })
    );
    assert_eq!(
        drop_request(std::slice::from_ref(&a), &dest, true),
        Some(Request::Copy {
            sources: vec![a.clone()],
            dest: dest.clone()
        })
    );
    // Onto its own folder, or a folder into itself: nothing to do.
    assert_eq!(drop_request(std::slice::from_ref(&a), &folder, false), None);
    assert_eq!(
        drop_request(std::slice::from_ref(&folder), &folder.join("inner"), false),
        None
    );
    // Across filesystems (/proc is never the same device): a copy.
    let elsewhere = Path::new("/proc");
    assert!(matches!(
        drop_request(std::slice::from_ref(&a), elsewhere, false),
        Some(Request::Copy { .. })
    ));
}

#[test]
fn a_plan_runs_as_one_batch_and_one_undo_restores_it_exactly() {
    let place = Place::new("apply");
    let worker = place.worker();
    let a = place.write("dl/a.pdf", "A");
    let b = place.write("dl/b.png", "B");
    // A kind folder that exists and already holds a file of the same name.
    place.write("dl/Images/b.png", "older B");
    let before = place.snapshot();
    let moves = vec![
        (a.clone(), place.path("dl/PDFs/a.pdf")),
        (b.clone(), place.path("dl/Images/b.png")),
    ];
    let report = worker.run(
        &Request::Apply {
            kind: "tidy".into(),
            moves,
        },
        "Tidy",
        &mut Ctx::default(),
    );
    assert_eq!(report.done, 2);
    assert_eq!(report.kind, "tidy");
    assert_eq!(
        std::fs::read_to_string(place.path("dl/PDFs/a.pdf")).unwrap(),
        "A"
    );
    assert_eq!(
        std::fs::read_to_string(place.path("dl/Images/b (2).png")).unwrap(),
        "B",
        "keep both"
    );
    assert_eq!(
        std::fs::read_to_string(place.path("dl/Images/b.png")).unwrap(),
        "older B"
    );
    assert_eq!(worker.store.batches().unwrap().len(), 1, "one batch");

    let undo = run(&worker, Request::Undo);
    assert!(undo.failed.is_empty(), "{:?}", undo.failed);
    assert_eq!(
        place.snapshot(),
        before,
        "exactly as before, the PDFs folder gone too"
    );
}

#[test]
fn workspace_items_are_found_again_after_a_rename() {
    use steward_core::workspace::Where;
    let place = Place::new("workspace");
    let store = Store::open(&place.root.join("app.db")).unwrap();
    let invoices = place.write("Documents/Invoices/a.pdf", "A");
    let folder = invoices.parent().unwrap().to_path_buf();
    let file = place.write("Downloads/b.txt", "B");
    let ws = store.create_workspace("Taxes", "archives").unwrap();
    store.add_to_workspace(ws, &folder).unwrap();
    store.add_to_workspace(ws, &file).unwrap();
    assert!(
        store.add_to_workspace(ws, &file).unwrap().is_none(),
        "added once"
    );
    let items = store.workspace_items(ws).unwrap();
    assert_eq!(items.len(), 2);

    std::fs::rename(&folder, place.path("Documents/Invoices 2026")).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        store.resolve_item(&items[0], None),
        Where::Moved(place.path("Documents/Invoices 2026"))
    );
    assert_eq!(store.resolve_item(&items[1], None), Where::Missing);
    // The record now holds the new name.
    assert_eq!(
        store.workspace_items(ws).unwrap()[0].path,
        place.path("Documents/Invoices 2026")
    );
    // Locate… points the missing one somewhere else.
    let replacement = place.write("Downloads/b-new.txt", "B");
    assert!(store.relocate_item(items[1].id, &replacement).unwrap());
    let fixed = &store.workspace_items(ws).unwrap()[1];
    assert_eq!(store.resolve_item(fixed, None), Where::Here(replacement));
    store.delete_workspace(ws).unwrap();
    assert!(
        store.workspace_items(ws).unwrap().is_empty(),
        "items go with it"
    );
}

#[test]
fn a_chosen_folder_style_survives_a_rename_with_and_without_attributes() {
    use steward_core::ops::style::{self, Style};
    let place = Place::new("style");
    let store = Store::open(&place.root.join("app.db")).unwrap();
    let chosen = Style {
        symbol: Some("plane".into()),
        color: Some("videos".into()),
    };
    for (folder, renamed, attrs) in [("A", "A2", true), ("B", "B2", false)] {
        let path = place.path(folder);
        std::fs::create_dir(&path).unwrap();
        style::write_in(&path, &chosen, &store, attrs).unwrap();
        std::fs::rename(&path, place.path(renamed)).unwrap();
        assert_eq!(
            style::read_in(&place.path(renamed), &store, attrs),
            chosen,
            "{folder}"
        );
    }
    // B was written with attributes off: nothing on the folder, the database holds it.
    assert!(
        rustix::fs::getxattr(
            place.path("B2").as_path(),
            "user.steward.symbol",
            &mut [0u8; 64]
        )
        .is_err()
    );
    style::write_in(&place.path("B2"), &Style::default(), &store, false).unwrap();
    assert!(
        style::read_in(&place.path("B2"), &store, false).is_empty(),
        "cleared"
    );
}

// --- Place: a finished conversion (Pivot inside Steward, PV3) -------------------------------

#[test]
fn place_puts_a_staged_result_under_a_free_name_and_undo_trashes_it() {
    let place = Place::new("place");
    let worker = place.worker();
    place.write("pics/a.jpg", "taken");
    // Pivot stages its result in a work folder beside the destination.
    let staged = place.write("pics/.pivot-work/a.jpg", "converted");
    let report = run(
        &worker,
        Request::Place {
            staged: staged.clone(),
            folder: place.path("pics"),
            name: "a.jpg".into(),
        },
    );
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.kind, "convert");
    let result = place.path("pics/a (2).jpg");
    assert_eq!(report.created, vec![result.clone()]);
    assert_eq!(std::fs::read_to_string(&result).unwrap(), "converted");
    assert_eq!(
        std::fs::read_to_string(place.path("pics/a.jpg")).unwrap(),
        "taken",
        "never overwritten"
    );
    assert!(!staged.exists());

    let undo = run(&worker, Request::Undo);
    assert!(undo.failed.is_empty(), "{:?}", undo.failed);
    assert!(!result.exists(), "Undo sends the result to the Trash");
    assert!(place.trash().list().iter().any(|i| i.original == result));
    run(&worker, Request::Redo);
    assert!(result.exists(), "Redo brings it back");

    // A staged file that is gone is a failure, not a panic.
    let gone = run(
        &worker,
        Request::Place {
            staged: place.path("pics/.pivot-work/none.jpg"),
            folder: place.path("pics"),
            name: "none.jpg".into(),
        },
    );
    assert_eq!(gone.failed.len(), 1);
}

// --- Compress, New File, permissions, Delete (P11-T36 to P11-T39) -------------------------

#[test]
fn compress_makes_one_archive_that_undo_trashes_and_redo_brings_back() {
    let place = Place::new("compress");
    let worker = place.worker();
    let a = place.write("docs/a.txt", "A");
    let b = place.write("docs/sub/b.txt", "B");
    let sub = b.parent().unwrap().to_path_buf();
    let report = run(
        &worker,
        Request::Compress {
            sources: vec![a.clone(), sub],
            name: "bundle.zip".into(),
        },
    );
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let archive = place.path("docs/bundle.zip");
    assert_eq!(report.created, vec![archive.clone()]);
    let listing = std::process::Command::new("bsdtar")
        .arg("-tf")
        .arg(&archive)
        .output()
        .unwrap();
    let names = String::from_utf8_lossy(&listing.stdout);
    assert!(names.lines().any(|l| l == "a.txt"), "{names}");
    assert!(names.lines().any(|l| l == "sub/b.txt"), "{names}");
    assert!(a.exists(), "the originals stay");
    assert!(
        std::fs::read_dir(place.path("docs"))
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().starts_with(".steward")),
        "no staging file is left"
    );

    // A second archive with the same name gets a free one.
    let again = run(
        &worker,
        Request::Compress {
            sources: vec![a.clone()],
            name: "bundle.zip".into(),
        },
    );
    assert_eq!(again.created, vec![place.path("docs/bundle (2).zip")]);

    run(&worker, Request::Undo);
    run(&worker, Request::Undo);
    assert!(!archive.exists(), "Undo sends the archive to the Trash");
    assert!(place.trash().list().iter().any(|i| i.original == archive));
    let redo = run(&worker, Request::Redo);
    assert!(redo.failed.is_empty(), "{:?}", redo.failed);
    assert!(archive.exists(), "Redo takes it back out of the Trash");
}

#[test]
fn compress_refuses_an_unknown_format() {
    let place = Place::new("compress-format");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    let report = run(
        &worker,
        Request::Compress {
            sources: vec![a],
            name: "a.rar".into(),
        },
    );
    assert_eq!(report.done, 0);
    assert_eq!(report.failed.len(), 1);
}

#[test]
fn new_files_are_empty_or_copies_of_a_template_and_undo_trashes_them() {
    let place = Place::new("new-file");
    let worker = place.worker();
    std::fs::create_dir_all(place.path("work")).unwrap();
    let template = place.write("Templates/Letter.odt", "LETTER");
    let empty = run(
        &worker,
        Request::NewFile {
            parent: place.path("work"),
            name: "untitled document".into(),
            template: None,
        },
    );
    let made = place.path("work/untitled document");
    assert_eq!(empty.created, vec![made.clone()]);
    assert_eq!(std::fs::read_to_string(&made).unwrap(), "");

    let from = run(
        &worker,
        Request::NewFile {
            parent: place.path("work"),
            name: "Letter.odt".into(),
            template: Some(template.clone()),
        },
    );
    let letter = place.path("work/Letter.odt");
    assert_eq!(from.created, vec![letter.clone()]);
    assert_eq!(std::fs::read_to_string(&letter).unwrap(), "LETTER");

    let undo = run(&worker, Request::Undo);
    assert!(undo.created.is_empty(), "the template is not reported");
    assert!(!letter.exists());
    assert!(template.exists(), "the template stays");
    run(&worker, Request::Undo);
    assert!(!made.exists());
}

#[test]
fn permissions_change_and_undo_and_redo_put_them_back() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("chmod");
    let worker = place.worker();
    let script = place.write("run.sh", "#!/bin/sh\n");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mode = |p: &Path| p.metadata().unwrap().mode() & 0o7777;

    let report = run(
        &worker,
        Request::SetMode {
            path: script.clone(),
            mode: 0o755,
        },
    );
    assert_eq!(report.done, 1);
    assert_eq!(mode(&script), 0o755);

    // The same permissions again change nothing and record nothing.
    let same = run(
        &worker,
        Request::SetMode {
            path: script.clone(),
            mode: 0o755,
        },
    );
    assert_eq!(same.done, 0);

    run(&worker, Request::Undo);
    assert_eq!(mode(&script), 0o644);
    run(&worker, Request::Redo);
    assert_eq!(mode(&script), 0o755);
}

#[test]
fn delete_removes_for_good_and_cannot_be_undone() {
    let place = Place::new("delete");
    let worker = place.worker();
    let a = place.write("a.txt", "A");
    let dir = place.path("folder");
    place.write("folder/inside.txt", "I");
    let gone = run(
        &worker,
        Request::Delete {
            sources: vec![a.clone(), dir.clone()],
        },
    );
    assert_eq!(gone.done, 2);
    assert_eq!(gone.batch, None, "nothing to undo");
    assert!(!a.exists() && !dir.exists());
    assert!(place.trash().list().is_empty(), "nothing went to the Trash");

    // In the Trash: the item and its record go, and Undo forgets the trashing.
    let b = place.write("b.txt", "B");
    run(
        &worker,
        Request::Trash {
            sources: vec![b.clone()],
        },
    );
    let item = place.trash().list().into_iter().next().unwrap().path;
    let erased = run(
        &worker,
        Request::Delete {
            sources: vec![item],
        },
    );
    assert_eq!(erased.done, 1);
    assert!(place.trash().list().is_empty());
    let undo = run(&worker, Request::Undo);
    assert_eq!(undo.done, 0, "the trashed item is gone for good");
    assert!(!b.exists());
}

// --- Look Inside (P11-T48) ---------------------------------------------------------------

#[test]
fn an_archive_is_listed_walked_and_one_file_unpacked() {
    use steward_core::ops::archive;
    let place = Place::new("look-inside");
    place.write("src/top.md", "top");
    place.write("src/docs/a note.txt", "inside");
    let zip = place.path("t.zip");
    let tgz = place.path("t.tgz");
    for (archive, args) in [(&zip, vec!["--format", "zip", "-cf"]), (&tgz, vec!["-czf"])] {
        let made = std::process::Command::new("bsdtar")
            .args(&args)
            .arg(archive)
            .arg("-C")
            .arg(place.path("src"))
            .args(["./top.md", "./docs"])
            .status()
            .unwrap();
        assert!(made.success());
    }
    for archive in [&zip, &tgz] {
        let entries = archive::list(archive).unwrap();
        let top = archive::children(&entries, "");
        assert_eq!(top.len(), 2, "{archive:?}");
        assert!(top[0].dir && top[0].name == "docs", "{top:?}");
        assert!(!top[1].dir && top[1].name == "top.md", "{top:?}");
        let docs = archive::children(&entries, "docs");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].path, "docs/a note.txt");
        assert_eq!(docs[0].size, 6);

        let raw = entries
            .iter()
            .find(|e| e.path == "docs/a note.txt")
            .unwrap();
        let into = place.root.join("cache").join(archive.file_name().unwrap());
        archive::unpack_entries(archive, std::slice::from_ref(&raw.raw), &into).unwrap();
        assert_eq!(
            std::fs::read_to_string(into.join("docs/a note.txt")).unwrap(),
            "inside"
        );
        assert!(!into.join("top.md").exists(), "only the file asked for");
    }
    assert!(archive::list(&place.write("not.zip", "nope")).is_err());
}

#[test]
fn restore_version_trashes_the_current_item_and_one_undo_reverses_it() {
    let place = Place::new("e13-03");
    let worker = place.worker();
    let current = place.write("Documents/plan.txt", "new text");
    let old = place.root.join("snap/Documents/plan.txt");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, "old text").unwrap();
    let before = place.snapshot();

    let report = run(
        &worker,
        Request::RestoreVersion {
            version: old.clone(),
            target: current.clone(),
        },
    );
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.done, 2);
    assert_eq!(std::fs::read_to_string(&current).unwrap(), "old text");
    // The snapshot is only read.
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "old text");
    // The newer text waits in the Trash.
    let trashed = place.trash().list();
    assert_eq!(trashed.len(), 1);

    run(&worker, Request::Undo);
    assert_eq!(place.snapshot(), before);
    assert_eq!(std::fs::read_to_string(&current).unwrap(), "new text");

    let redo = run(&worker, Request::Redo);
    assert_eq!(redo.outcome, Outcome::Redo);
    assert_eq!(std::fs::read_to_string(&current).unwrap(), "old text");
}

#[test]
fn restore_version_of_a_deleted_item_just_copies_it_back() {
    let place = Place::new("e13-03b");
    let worker = place.worker();
    std::fs::create_dir_all(place.path("Documents")).unwrap();
    let target = place.path("Documents/gone.txt");
    let old = place.root.join("snap/gone.txt");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, "kept").unwrap();

    let report = run(
        &worker,
        Request::RestoreVersion {
            version: old,
            target: target.clone(),
        },
    );
    assert_eq!(report.done, 1);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept");
    run(&worker, Request::Undo);
    assert!(!target.exists());
}

fn assist(session: &str, changes: Vec<steward_core::ops::Change>) -> Request {
    Request::Assist {
        session: session.into(),
        changes,
    }
}

#[test]
fn e13_13_two_plans_of_one_session_undo_together() {
    use steward_core::ops::Change;
    let place = Place::new("e13-13");
    let worker = place.worker();
    let a = place.write("Inbox/a.txt", "A");
    let b = place.write("Inbox/b.txt", "B");
    std::fs::create_dir_all(place.path("Sorted")).unwrap();
    let before = place.snapshot();

    let first = run(
        &worker,
        assist(
            "s1",
            vec![
                Change::NewFolder {
                    path: place.path("Sorted/Text"),
                },
                Change::Move {
                    from: a.clone(),
                    folder: place.path("Sorted/Text"),
                },
            ],
        ),
    );
    assert!(first.failed.is_empty(), "{:?}", first.failed);
    let second = run(
        &worker,
        assist(
            "s1",
            vec![
                Change::Rename {
                    path: b.clone(),
                    name: "b-renamed.txt".into(),
                },
                Change::Trash {
                    path: place.path("Inbox/b-renamed.txt"),
                },
            ],
        ),
    );
    assert!(second.failed.is_empty(), "{:?}", second.failed);
    assert_eq!(first.batch, second.batch, "one batch for the session");
    assert!(place.path("Sorted/Text/a.txt").exists());
    assert!(!place.path("Inbox/b-renamed.txt").exists());

    let undo = run(&worker, Request::Undo);
    assert_eq!(undo.outcome, Outcome::Undo);
    assert_eq!(place.snapshot(), before, "one Undo reverses both plans");
}

#[test]
fn another_action_between_plans_starts_a_new_batch() {
    use steward_core::ops::Change;
    let place = Place::new("e13-13b");
    let worker = place.worker();
    let a = place.write("x/a.txt", "A");
    place.write("x/b.txt", "B");
    let one = run(
        &worker,
        assist(
            "s2",
            vec![Change::Rename {
                path: a,
                name: "a2.txt".into(),
            }],
        ),
    );
    run(
        &worker,
        Request::NewFolder {
            parent: place.path("x"),
            name: "mine".into(),
        },
    );
    let two = run(
        &worker,
        assist(
            "s2",
            vec![Change::Trash {
                path: place.path("x/b.txt"),
            }],
        ),
    );
    assert_ne!(one.batch, two.batch);
    // A different session never joins either.
    let three = run(
        &worker,
        assist(
            "s3",
            vec![Change::NewFolder {
                path: place.path("x/n"),
            }],
        ),
    );
    assert_ne!(two.batch, three.batch);
}

/// Many small files (P14-T67): every byte arrives, and the copy no longer
/// syncs each file on its own. Syncing each file made copying 3,000 small
/// files 10 to 50 times slower; the filesystem is now synced once per job.
/// The time is printed for the before-and-after comparison
/// (ENGINEERING_AUDIT_REPORT.md); the test checks only correctness.
#[test]
fn copying_many_small_files_keeps_every_byte() {
    let place = Place::new("many-small");
    let worker = place.worker();
    let mut loose = Vec::new();
    for i in 0..1500 {
        place.write(&format!("tree/f{i}.txt"), &format!("folder file {i}"));
        loose.push(place.write(&format!("loose/g{i}.txt"), &format!("loose file {i}")));
    }
    std::fs::create_dir(place.path("out")).unwrap();

    let started = std::time::Instant::now();
    let folder = run(
        &worker,
        Request::Copy {
            sources: vec![place.path("tree")],
            dest: place.path("out"),
        },
    );
    let folder_took = started.elapsed();
    let started = std::time::Instant::now();
    let files = run(
        &worker,
        Request::Copy {
            sources: loose.clone(),
            dest: place.path("out"),
        },
    );
    let files_took = started.elapsed();
    eprintln!(
        "copy timing: a folder of 1,500 files {folder_took:?}; 1,500 selected files {files_took:?}"
    );

    assert_eq!(folder.done, 1);
    assert_eq!(files.done, 1500);
    assert!(folder.failed.is_empty() && files.failed.is_empty());
    for i in 0..1500 {
        assert_eq!(
            std::fs::read_to_string(place.path(&format!("out/tree/f{i}.txt"))).unwrap(),
            format!("folder file {i}")
        );
        assert_eq!(
            std::fs::read_to_string(place.path(&format!("out/g{i}.txt"))).unwrap(),
            format!("loose file {i}")
        );
    }
    // The sources stay, and Undo takes both copies back.
    assert!(loose.iter().all(|p| p.exists()));
    run(&worker, Request::Undo);
    run(&worker, Request::Undo);
    assert!(!place.path("out/tree").exists() && !place.path("out/g0.txt").exists());
}
