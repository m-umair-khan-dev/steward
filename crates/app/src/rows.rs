// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid's rows as a list model (P14-T88). Before, every refresh handed
//! QML the whole rows list as one JSON text, which QML parsed, turned back
//! into a text per row to compare with what was shown, and stored again: on
//! a 10,000-item folder that was most of the window's time ("publishing
//! rows", p95 441 ms on the test laptop) and a second copy of the rows in
//! memory. Now the presenter leaves the rows here (`stage`), publishes only
//! a version number, and the grid asks this model to take them (`pull`):
//! it keeps each row's JSON text, compares the texts in Rust, and tells the
//! view which rows were inserted, removed or changed. Each delegate still
//! parses its own row, and only the delegates near the screen exist.

use std::cell::RefCell;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type RowModel = super::RowModelRust;
    }

    extern "RustQt" {
        /// The rows are about to change: `fresh` for a new folder or a new
        /// grouping (the view starts again at the top), `openKind` the kind
        /// open in place, `count` the number of rows to come. The grid
        /// reads the cards on screen here, before they move.
        #[qsignal]
        #[cxx_name = "aboutToChange"]
        fn about_to_change(self: Pin<&mut RowModel>, fresh: bool, open_kind: QString, count: i32);

        /// The rows have changed.
        #[qsignal]
        #[cxx_name = "rowsApplied"]
        fn rows_applied(self: Pin<&mut RowModel>, fresh: bool);
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginInsertRows"]
        unsafe fn begin_insert_rows(
            self: Pin<&mut RowModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        #[cxx_name = "endInsertRows"]
        unsafe fn end_insert_rows(self: Pin<&mut RowModel>);
        #[inherit]
        #[cxx_name = "beginRemoveRows"]
        unsafe fn begin_remove_rows(
            self: Pin<&mut RowModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        #[cxx_name = "endRemoveRows"]
        unsafe fn end_remove_rows(self: Pin<&mut RowModel>);
        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn begin_reset_model(self: Pin<&mut RowModel>);
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn end_reset_model(self: Pin<&mut RowModel>);
        #[inherit]
        fn index(self: &RowModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(
            self: Pin<&mut RowModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &RowModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &RowModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &RowModel, parent: &QModelIndex) -> i32;
    }

    extern "RustQt" {
        /// Takes the rows the presenter staged, if any, and applies them.
        #[qinvokable]
        fn pull(self: Pin<&mut RowModel>);

        /// The row that holds the item at folder position `pos`, or -1.
        #[qinvokable]
        #[cxx_name = "rowOf"]
        fn row_of(self: &RowModel, pos: i32) -> i32;
    }
}

/// The JSON role, as the delegates read it (`required property string json`).
const JSON_ROLE: i32 = 0x0100 + 1;

/// One row: its JSON text, its type ("h", "c" or "k") and the folder
/// positions of the items it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub json: String,
    pub kind: String,
    pub positions: Vec<i64>,
}

/// What the presenter leaves for the grid to take.
pub struct Staged {
    pub rows: Vec<Row>,
    /// The folder and grouping these rows are for: a change of either
    /// makes the rows fresh.
    pub place: String,
    pub open_kind: String,
}

thread_local! {
    static STAGED: RefCell<Option<Staged>> = const { RefCell::new(None) };
}

/// Leaves rows for the grid; the newest wins.
pub fn stage(staged: Staged) {
    STAGED.with(|s| *s.borrow_mut() = Some(staged));
}

#[derive(Default)]
pub struct RowModelRust {
    rows: Vec<Row>,
    place: Option<String>,
}

/// How to turn `old` into `new`, keeping the rows that are the same at the
/// start and the end: rows changed in place (same type of row), then rows
/// taken out, then rows put in. A row that changes type is taken out and
/// put in again, so its delegate is made anew (a header's bindings must
/// never run on a row of cards).
#[derive(Debug, PartialEq)]
pub enum Step {
    Change { first: usize, last: usize },
    Remove { first: usize, last: usize },
    Insert { first: usize, last: usize },
}

pub fn diff(old: &[Row], new: &[Row]) -> Vec<Step> {
    let mut a = 0;
    while a < old.len() && a < new.len() && old[a] == new[a] {
        a += 1;
    }
    let mut b = 0;
    while b < old.len() - a && b < new.len() - a && old[old.len() - 1 - b] == new[new.len() - 1 - b]
    {
        b += 1;
    }
    let was = old.len() - a - b;
    let now = new.len() - a - b;
    let both = was.min(now);
    let mut steps = Vec::new();
    // Rows changed in place, in runs; a change of type splits the run and
    // becomes a remove and an insert at the same place.
    let mut i = 0;
    while i < both {
        let at = a + i;
        if old[at].kind == new[at].kind {
            let start = at;
            while i < both && old[a + i].kind == new[a + i].kind {
                i += 1;
            }
            if old[start..a + i] != new[start..a + i] {
                steps.push(Step::Change {
                    first: start,
                    last: a + i - 1,
                });
            }
        } else {
            steps.push(Step::Remove {
                first: at,
                last: at,
            });
            steps.push(Step::Insert {
                first: at,
                last: at,
            });
            i += 1;
        }
    }
    if was > both {
        steps.push(Step::Remove {
            first: a + both,
            last: a + was - 1,
        });
    }
    if now > both {
        steps.push(Step::Insert {
            first: a + both,
            last: a + now - 1,
        });
    }
    steps
}

impl qobject::RowModel {
    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let row = index.row();
        match (
            role,
            usize::try_from(row).ok().and_then(|r| self.rows.get(r)),
        ) {
            (JSON_ROLE, Some(r)) => QVariant::from(&QString::from(r.json.as_str())),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(JSON_ROLE, QByteArray::from("json"));
        roles
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    fn row_of(&self, pos: i32) -> i32 {
        let pos = pos as i64;
        self.rows
            .iter()
            .position(|r| r.kind == "c" && r.positions.contains(&pos))
            .map_or(-1, |i| i as i32)
    }

    fn pull(mut self: Pin<&mut Self>) {
        let Some(staged) = STAGED.with(|s| s.borrow_mut().take()) else {
            return;
        };
        let fresh = self.place.as_deref() != Some(staged.place.as_str());
        let count = staged.rows.len() as i32;
        self.as_mut()
            .about_to_change(fresh, QString::from(staged.open_kind.as_str()), count);
        let root = QModelIndex::default();
        if fresh {
            // SAFETY: begin and end are paired around the change, on the
            // object's own thread.
            unsafe { self.as_mut().begin_reset_model() };
            {
                let mut this = self.as_mut().rust_mut();
                this.rows = staged.rows;
                this.place = Some(staged.place);
            }
            unsafe { self.as_mut().end_reset_model() };
        } else {
            let steps = diff(&self.rows, &staged.rows);
            // Changes and removals name places in the old list, insertions
            // places in the new one. Applied in order they stay right:
            // changes keep the length, a row that changes type is taken out
            // and put back at the same place, and the trailing removal comes
            // before the trailing insertion.
            for step in steps {
                match step {
                    Step::Change { first, last } => {
                        self.as_mut().rust_mut().rows[first..=last]
                            .clone_from_slice(&staged.rows[first..=last]);
                        let top = self.index(first as i32, 0, &root);
                        let bottom = self.index(last as i32, 0, &root);
                        let mut roles = cxx_qt_lib::QList::<i32>::default();
                        roles.append(JSON_ROLE);
                        self.as_mut().data_changed(&top, &bottom, &roles);
                    }
                    Step::Remove { first, last } => {
                        // SAFETY: paired, on the object's own thread.
                        unsafe {
                            self.as_mut()
                                .begin_remove_rows(&root, first as i32, last as i32)
                        };
                        self.as_mut().rust_mut().rows.drain(first..=last);
                        unsafe { self.as_mut().end_remove_rows() };
                    }
                    Step::Insert { first, last } => {
                        // SAFETY: paired, on the object's own thread.
                        unsafe {
                            self.as_mut()
                                .begin_insert_rows(&root, first as i32, last as i32)
                        };
                        {
                            let mut this = self.as_mut().rust_mut();
                            let tail = this.rows.split_off(first);
                            this.rows.extend_from_slice(&staged.rows[first..=last]);
                            this.rows.extend(tail);
                        }
                        unsafe { self.as_mut().end_insert_rows() };
                    }
                }
            }
            let mut this = self.as_mut().rust_mut();
            debug_assert_eq!(this.rows, staged.rows);
            this.rows = staged.rows;
            this.place = Some(staged.place);
        }
        self.as_mut().rows_applied(fresh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, json: &str) -> Row {
        Row {
            json: json.into(),
            kind: kind.into(),
            positions: vec![],
        }
    }

    /// Applies the steps the way `pull` does and returns the result.
    fn apply(old: &[Row], new: &[Row]) -> Vec<Row> {
        let mut rows = old.to_vec();
        for step in diff(old, new) {
            match step {
                Step::Change { first, last } => {
                    rows[first..=last].clone_from_slice(&new[first..=last])
                }
                Step::Remove { first, last } => {
                    rows.drain(first..=last);
                }
                Step::Insert { first, last } => {
                    let tail = rows.split_off(first);
                    rows.extend_from_slice(&new[first..=last]);
                    rows.extend(tail);
                }
            }
        }
        rows
    }

    #[test]
    fn the_same_rows_change_nothing() {
        let rows = vec![row("h", "a"), row("c", "b")];
        assert!(diff(&rows, &rows).is_empty());
    }

    #[test]
    fn a_new_file_changes_only_its_rows() {
        let old = vec![row("h", "Files"), row("c", "1 2 3"), row("c", "4 5")];
        let new = vec![row("h", "Files"), row("c", "1 2 3"), row("c", "4 5 6")];
        assert_eq!(diff(&old, &new), vec![Step::Change { first: 2, last: 2 }]);
        assert_eq!(apply(&old, &new), new);
    }

    #[test]
    fn rows_in_the_middle_are_inserted_and_removed() {
        let old = vec![row("h", "A"), row("c", "1"), row("h", "B"), row("c", "2")];
        let new = vec![
            row("h", "A"),
            row("c", "1"),
            row("c", "1b"),
            row("c", "1c"),
            row("h", "B"),
            row("c", "2"),
        ];
        assert_eq!(diff(&old, &new), vec![Step::Insert { first: 2, last: 3 }]);
        assert_eq!(apply(&old, &new), new);
        assert_eq!(apply(&new, &old), old);
    }

    #[test]
    fn a_row_that_changes_type_is_made_anew() {
        let old = vec![row("h", "A"), row("c", "1")];
        let new = vec![row("h", "A"), row("h", "B")];
        assert_eq!(
            diff(&old, &new),
            vec![
                Step::Remove { first: 1, last: 1 },
                Step::Insert { first: 1, last: 1 }
            ]
        );
        assert_eq!(apply(&old, &new), new);
    }

    #[test]
    fn any_two_lists_end_up_equal() {
        // A small exhaustive check over short lists of three kinds of rows.
        let pool = [row("h", "x"), row("c", "y"), row("c", "z"), row("k", "w")];
        let lists: Vec<Vec<Row>> = (0..81)
            .flat_map(|n| {
                let mut v = Vec::new();
                let mut m = n;
                for _ in 0..4 {
                    v.push(pool[m % 4].clone());
                    m /= 4;
                }
                (0..=4).map(move |len| v[..len].to_vec())
            })
            .collect();
        for old in &lists {
            for new in &lists {
                assert_eq!(&apply(old, new), new, "{old:?} -> {new:?}");
            }
        }
    }
}
