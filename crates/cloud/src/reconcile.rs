// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sync decisions: what to do with one item, given how it changed in
//! OneDrive and on disk since the two last agreed (the state database's
//! record). This is the table in ADR 0017; the engine (Phase 12.2) applies
//! it to every item a change touches.

/// How one side changed since the last sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Unchanged,
    /// Content (or, for a folder, nothing that matters) changed.
    Modified,
    Deleted,
    /// Moved or renamed to this path (relative to the sync folder).
    Moved(String),
    /// Did not exist at the last sync.
    Created,
}

/// What the engine does about one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Download,
    Upload,
    /// Deleted in OneDrive: the local copy goes to the desktop Trash, never
    /// away for good.
    TrashLocal,
    /// Deleted here: deleted in OneDrive (it goes to OneDrive's recycle bin).
    DeleteRemote,
    MoveLocal(String),
    MoveRemote(String),
    /// Both sides changed: keep both (the local copy renamed with the
    /// computer's name), unless Preferences say otherwise.
    Conflict,
    /// Deleted on both sides: forget the record.
    Forget,
}

/// The decision for one item.
pub fn decide(cloud: &Change, local: &Change) -> Action {
    use Action as A;
    use Change as C;
    match (cloud, local) {
        (C::Unchanged, C::Unchanged) => A::Nothing,
        (C::Modified | C::Created, C::Unchanged) => A::Download,
        (C::Unchanged, C::Modified | C::Created) => A::Upload,
        (C::Deleted, C::Unchanged) => A::TrashLocal,
        (C::Unchanged, C::Deleted) => A::DeleteRemote,
        (C::Deleted, C::Deleted) => A::Forget,
        (C::Moved(to), C::Unchanged) => A::MoveLocal(to.clone()),
        (C::Unchanged, C::Moved(to)) => A::MoveRemote(to.clone()),
        // A move on one side and an edit on the other: follow the move,
        // then the edit syncs at its new place on the next pass.
        (C::Moved(to), C::Modified | C::Created) => A::MoveLocal(to.clone()),
        (C::Modified | C::Created, C::Moved(to)) => A::MoveRemote(to.clone()),
        // Deleted on one side, edited on the other: the edit wins (nothing
        // is lost); the item is sent again to the side that deleted it.
        (C::Deleted, C::Modified | C::Created) => A::Upload,
        (C::Modified | C::Created, C::Deleted) => A::Download,
        // Moved on one side, deleted on the other: keep it, at the new place.
        (C::Moved(_), C::Deleted) => A::Download,
        (C::Deleted, C::Moved(_)) => A::Upload,
        // Both moved, to the same place: done; elsewhere: OneDrive's wins
        // and the local copy follows.
        (C::Moved(a), C::Moved(b)) if a == b => A::Nothing,
        (C::Moved(a), C::Moved(_)) => A::MoveLocal(a.clone()),
        // Changed on both sides.
        (C::Modified | C::Created, C::Modified | C::Created) => A::Conflict,
    }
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
    use Change as C;

    fn moved(to: &str) -> C {
        C::Moved(to.into())
    }

    #[test]
    fn one_sided_changes_are_copied_across() {
        assert_eq!(decide(&C::Unchanged, &C::Unchanged), A::Nothing);
        assert_eq!(decide(&C::Modified, &C::Unchanged), A::Download);
        assert_eq!(decide(&C::Created, &C::Unchanged), A::Download);
        assert_eq!(decide(&C::Unchanged, &C::Modified), A::Upload);
        assert_eq!(decide(&C::Unchanged, &C::Created), A::Upload);
        assert_eq!(decide(&moved("b"), &C::Unchanged), A::MoveLocal("b".into()));
        assert_eq!(
            decide(&C::Unchanged, &moved("b")),
            A::MoveRemote("b".into())
        );
    }

    #[test]
    fn deletions_never_lose_an_edit() {
        assert_eq!(decide(&C::Deleted, &C::Unchanged), A::TrashLocal);
        assert_eq!(decide(&C::Unchanged, &C::Deleted), A::DeleteRemote);
        assert_eq!(decide(&C::Deleted, &C::Deleted), A::Forget);
        assert_eq!(decide(&C::Deleted, &C::Modified), A::Upload);
        assert_eq!(decide(&C::Modified, &C::Deleted), A::Download);
        assert_eq!(decide(&moved("b"), &C::Deleted), A::Download);
        assert_eq!(decide(&C::Deleted, &moved("b")), A::Upload);
    }

    #[test]
    fn edits_on_both_sides_are_a_conflict() {
        assert_eq!(decide(&C::Modified, &C::Modified), A::Conflict);
        assert_eq!(decide(&C::Created, &C::Created), A::Conflict);
    }

    #[test]
    fn moves_combine_sensibly() {
        assert_eq!(decide(&moved("x"), &moved("x")), A::Nothing);
        assert_eq!(decide(&moved("x"), &moved("y")), A::MoveLocal("x".into()));
        assert_eq!(decide(&moved("x"), &C::Modified), A::MoveLocal("x".into()));
        assert_eq!(decide(&C::Modified, &moved("y")), A::MoveRemote("y".into()));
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
