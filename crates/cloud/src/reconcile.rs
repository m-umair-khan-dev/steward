// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sync decisions: what to do with one item, given how it changed in
//! OneDrive and on disk since the two last agreed (the state database's
//! record). This is the table in ADR 0017; the engine (Phase 12.2) applies
//! it to every item a change touches.
//!
//! Where an item is and what is in it are two questions. An item can be
//! renamed and edited at once, on either side, so [`decide`] answers them
//! separately: first the move, then the content at the new place.

/// How one side changed an item since the last sync.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Change {
    pub deleted: bool,
    /// Moved or renamed to this path (relative to the sync folder).
    pub moved: Option<String>,
    /// Its content changed.
    pub edited: bool,
}

/// What the engine does about one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Download,
    Upload,
    /// Deleted in OneDrive: the local copy goes to the desktop Trash, never
    /// away for good.
    TrashLocal,
    /// Deleted here: deleted in OneDrive (it goes to OneDrive's recycle bin).
    DeleteRemote,
    MoveLocal(String),
    MoveRemote(String),
    /// Edited on both sides: keep both (the local copy renamed with the
    /// computer's name), unless Preferences say otherwise.
    Conflict,
    /// Deleted on both sides: forget the record.
    Forget,
}

/// The decisions for one item, in the order they are applied; none when the
/// two sides agree.
pub fn decide(cloud: &Change, local: &Change) -> Vec<Action> {
    use Action as A;
    let touched = |c: &Change| c.edited || c.moved.is_some();
    match (cloud.deleted, local.deleted) {
        (true, true) => return vec![A::Forget],
        // Deleted on one side, edited or moved on the other: the change wins
        // (nothing is lost); the item is sent again to the side that
        // deleted it.
        (true, false) if touched(local) => return vec![A::Upload],
        (true, false) => return vec![A::TrashLocal],
        (false, true) if touched(cloud) => return vec![A::Download],
        (false, true) => return vec![A::DeleteRemote],
        (false, false) => {}
    }
    let mut out = Vec::new();
    match (&cloud.moved, &local.moved) {
        // Both moved: OneDrive's place wins and the local copy follows.
        (Some(to), _) => out.push(A::MoveLocal(to.clone())),
        (None, Some(to)) => out.push(A::MoveRemote(to.clone())),
        (None, None) => {}
    }
    match (cloud.edited, local.edited) {
        (true, true) => out.push(A::Conflict),
        (true, false) => out.push(A::Download),
        (false, true) => out.push(A::Upload),
        (false, false) => {}
    }
    out
}

/// The name for this device's copy in a conflict, as Windows does it:
/// `Report (laptop).docx`; `Report (laptop 2).docx` if that is taken.
pub fn conflict_name(name: &str, computer: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut candidate = format!("{stem} ({computer}){ext}");
    let mut n = 2;
    while taken(&candidate) {
        candidate = format!("{stem} ({computer} {n}){ext}");
        n += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action as A;

    fn change(deleted: bool, moved: Option<&str>, edited: bool) -> Change {
        Change {
            deleted,
            moved: moved.map(str::to_string),
            edited,
        }
    }

    const GONE: (bool, Option<&str>, bool) = (true, None, false);

    fn sides(to: &str) -> Vec<Change> {
        [
            GONE,
            (false, None, false),
            (false, None, true),
            (false, Some(to), false),
            (false, Some(to), true),
        ]
        .into_iter()
        .map(|(d, m, e)| change(d, m, e))
        .collect()
    }

    #[test]
    fn one_sided_changes_are_copied_across() {
        let none = Change::default();
        let edited = change(false, None, true);
        let moved = change(false, Some("b"), false);
        assert_eq!(decide(&none, &none), vec![]);
        assert_eq!(decide(&edited, &none), vec![A::Download]);
        assert_eq!(decide(&none, &edited), vec![A::Upload]);
        assert_eq!(decide(&moved, &none), vec![A::MoveLocal("b".into())]);
        assert_eq!(decide(&none, &moved), vec![A::MoveRemote("b".into())]);
    }

    #[test]
    fn no_pair_of_changes_loses_an_edit() {
        for cloud in sides("c") {
            for local in sides("l") {
                let steps = decide(&cloud, &local);
                let has = |a: &Action| steps.contains(a);
                let what = format!("{cloud:?} and {local:?} give {steps:?}");
                // A copy that changed is never thrown away.
                if local.edited || local.moved.is_some() {
                    assert!(!has(&A::TrashLocal) && !has(&A::Forget), "{what}");
                }
                if cloud.edited || cloud.moved.is_some() {
                    assert!(!has(&A::DeleteRemote) && !has(&A::Forget), "{what}");
                }
                if cloud.deleted || local.deleted {
                    assert_eq!(steps.len(), 1, "{what}");
                    continue;
                }
                // Edits travel whether or not the item moved as well.
                assert_eq!(has(&A::Conflict), cloud.edited && local.edited, "{what}");
                assert_eq!(has(&A::Download), cloud.edited && !local.edited, "{what}");
                assert_eq!(has(&A::Upload), local.edited && !cloud.edited, "{what}");
                // The move comes first; the content follows at the new place.
                let moves = |a: &Action| matches!(a, A::MoveLocal(_) | A::MoveRemote(_));
                let moved = cloud.moved.is_some() || local.moved.is_some();
                assert_eq!(steps.first().is_some_and(moves), moved, "{what}");
            }
        }
    }

    #[test]
    fn deletions() {
        let gone = change(true, None, false);
        let none = Change::default();
        assert_eq!(decide(&gone, &none), vec![A::TrashLocal]);
        assert_eq!(decide(&none, &gone), vec![A::DeleteRemote]);
        assert_eq!(decide(&gone, &gone), vec![A::Forget]);
        let edited = change(false, None, true);
        assert_eq!(decide(&gone, &edited), vec![A::Upload]);
        assert_eq!(decide(&edited, &gone), vec![A::Download]);
    }

    #[test]
    fn moved_on_both_sides_ends_where_onedrive_has_it() {
        let to = |p: &str| change(false, Some(p), false);
        assert_eq!(decide(&to("x"), &to("x")), vec![A::MoveLocal("x".into())]);
        assert_eq!(decide(&to("x"), &to("y")), vec![A::MoveLocal("x".into())]);
    }

    #[test]
    fn conflict_copies_get_the_computer_name() {
        let none = |_: &str| false;
        assert_eq!(
            conflict_name("Report.docx", "laptop", &none),
            "Report (laptop).docx"
        );
        assert_eq!(
            conflict_name("Makefile", "laptop", &none),
            "Makefile (laptop)"
        );
        assert_eq!(
            conflict_name(".bashrc", "laptop", &none),
            ".bashrc (laptop)"
        );
        let first_taken = |n: &str| n == "a (pc).txt";
        assert_eq!(conflict_name("a.txt", "pc", &first_taken), "a (pc 2).txt");
    }
}
