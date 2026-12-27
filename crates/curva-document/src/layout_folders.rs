//! Folders of layouts and sheet numbers (spec `layouts-and-views-panels.md` §3, #874). A layout
//! keeps both as its user text, `Folder` and `Number`, so they go to `.3dm` files and back, and
//! fields can show them, as `Title` already does. The model keeps the folders' order.
//!
//! A folder can also hold a number series ([`FolderSeries`]): its new sheets take the next free
//! number of the series, and [`Document::renumber_folder`] numbers its sheets again by it.

use crate::Document;
use crate::layouts::Layout;
use serde::{Deserialize, Serialize};

/// The layout user text holding a sheet's number, such as `A-101`.
pub const NUMBER: &str = "Number";
/// The layout user text holding the folder a layout is in.
pub const FOLDER: &str = "Folder";

/// A folder's number series: the text before the number, the first number and how many digits
/// the number is written with, so `A-` from 101 with three digits gives `A-101`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSeries {
    /// The text before the number, such as `A-`; empty for none.
    pub prefix: String,
    /// The number the series starts from.
    pub first: u64,
    /// How many digits the number is written with, padded with zeros.
    pub digits: u32,
}

impl FolderSeries {
    /// The sheet number `number` gives in this series, such as `A-101`.
    #[must_use]
    pub fn number(&self, number: u64) -> String {
        let width = self.digits as usize;
        format!("{}{number:0width$}", self.prefix)
    }
}

/// A sheet number split into its prefix, its trailing number and how many digits that is written
/// with, such as `A-101` into `A-`, 101 and 3. `None` when it ends in no digits.
fn split_number(text: &str) -> Option<(String, u64, u32)> {
    let digits = text.len() - text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let (prefix, number) = text.split_at(text.len() - digits);
    Some((prefix.to_owned(), number.parse().ok()?, digits as u32))
}

/// The sheets a Renumber works on: a folder's, by its series, or the whole set in the order the
/// sheets are listed, when no folder has a series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumberScope {
    /// The sheets of a folder with a number series.
    Folder(String),
    /// Every sheet, from the number the lowest sheet already has.
    Whole,
}

impl Layout {
    /// The folder it is in, if any.
    #[must_use]
    pub fn folder(&self) -> Option<&str> {
        self.user_text.get(FOLDER).map(String::as_str)
    }

    /// Its sheet number, if it was given one.
    #[must_use]
    pub fn number(&self) -> Option<&str> {
        self.user_text.get(NUMBER).map(String::as_str)
    }
}

impl Document {
    /// The folders of layouts in their order, with any a file's layouts name at the end.
    #[must_use]
    pub fn layout_folders(&self) -> Vec<String> {
        let mut folders = self.state.layout_folders.clone();
        for folder in self.layouts().iter().filter_map(Layout::folder) {
            if !folders.iter().any(|f| f == folder) {
                folders.push(folder.to_owned());
            }
        }
        folders
    }

    /// Adds an empty folder called `name`, or `name 2` and so on when there is one; returns what
    /// it is called.
    pub fn add_layout_folder(&mut self, name: &str) -> String {
        let folders = self.layout_folders();
        let name = (1_usize..)
            .map(|n| match n {
                1 => name.to_owned(),
                n => format!("{name} {n}"),
            })
            .find(|n| !folders.contains(n))
            .unwrap_or_default();
        self.state.layout_folders = folders;
        self.state.layout_folders.push(name.clone());
        name
    }

    /// Renames a folder of layouts. Returns whether it could: not to nothing, nor to the name of
    /// another.
    pub fn rename_layout_folder(&mut self, folder: &str, name: &str) -> bool {
        let name = name.trim();
        let mut folders = self.layout_folders();
        if name.is_empty() || folders.iter().any(|f| f == name) {
            return false;
        }
        let Some(renamed) = folders.iter_mut().find(|f| *f == folder) else {
            return false;
        };
        name.clone_into(renamed);
        self.state.layout_folders = folders;
        if let Some(series) = self.state.layout_folder_series.remove(folder) {
            self.state
                .layout_folder_series
                .insert(name.to_owned(), series);
        }
        for id in self.layouts_in(folder) {
            self.set_layout_text(id, FOLDER, name);
        }
        true
    }

    /// The number series of `folder`, if it has one.
    #[must_use]
    pub fn folder_series(&self, folder: &str) -> Option<&FolderSeries> {
        self.state.layout_folder_series.get(folder)
    }

    /// Gives `folder` a number series, or takes its series away (`None`). False when there is no
    /// such folder. Sheets already numbered keep their numbers.
    pub fn set_folder_series(&mut self, folder: &str, series: Option<FolderSeries>) -> bool {
        if !self.layout_folders().iter().any(|f| f == folder) {
            return false;
        }
        match series {
            Some(series) => {
                self.state
                    .layout_folder_series
                    .insert(folder.to_owned(), series);
            }
            None => {
                self.state.layout_folder_series.remove(folder);
            }
        }
        true
    }

    /// The lowest number of `folder`'s series that no sheet has, or `None` when it has no series.
    #[must_use]
    pub fn next_folder_number(&self, folder: &str) -> Option<String> {
        let series = self.folder_series(folder)?;
        (series.first..)
            .map(|number| series.number(number))
            .find(|candidate| !self.is_number_taken(candidate))
    }

    /// Whether a sheet already has `number`.
    fn is_number_taken(&self, number: &str) -> bool {
        self.layouts().iter().any(|l| l.number() == Some(number))
    }

    /// What renumbering `folder` by its series does: each of its sheets' id, its number now and
    /// its number after, in the order the sheets are listed. Numbers that sheets outside the
    /// folder have are skipped. Empty when the folder has no series.
    #[must_use]
    pub fn folder_renumbering(&self, folder: &str) -> Vec<(u64, String, String)> {
        let Some(series) = self.folder_series(folder) else {
            return Vec::new();
        };
        let outside: Vec<&str> = self
            .layouts()
            .iter()
            .filter(|layout| layout.folder() != Some(folder))
            .filter_map(Layout::number)
            .collect();
        let mut next = series.first;
        let mut plan = Vec::new();
        for layout in self.layouts().iter().filter(|l| l.folder() == Some(folder)) {
            let number = loop {
                let candidate = series.number(next);
                next += 1;
                if !outside.contains(&candidate.as_str()) {
                    break candidate;
                }
            };
            let old = layout.number().unwrap_or_default().to_owned();
            plan.push((layout.id, old, number));
        }
        plan
    }

    /// Numbers the sheets of `folder` again by its series, as [`Self::folder_renumbering`] plans
    /// it. Returns how many sheets were numbered.
    pub fn renumber_folder(&mut self, folder: &str) -> usize {
        self.renumber(&NumberScope::Folder(folder.to_owned()))
    }

    /// What renumbering `scope` does, as [`Self::folder_renumbering`] plans it: each sheet's id,
    /// its number now and after, in the order the sheets are listed. For the whole set, the
    /// series starts from the lowest number the sheets have and runs on in their order. Empty when
    /// no sheet has a number to start from.
    #[must_use]
    pub fn renumbering(&self, scope: &NumberScope) -> Vec<(u64, String, String)> {
        match scope {
            NumberScope::Folder(folder) => self.folder_renumbering(folder),
            NumberScope::Whole => self.whole_set_renumbering(),
        }
    }

    /// Numbers the sheets of `scope` again, as [`Self::renumbering`] plans it. Returns how many
    /// sheets were numbered.
    pub fn renumber(&mut self, scope: &NumberScope) -> usize {
        let plan = self.renumbering(scope);
        for (id, _, number) in &plan {
            self.set_layout_text(*id, NUMBER, number);
        }
        plan.len()
    }

    /// The whole set numbered in order, from the lowest number a sheet has: its prefix and digits
    /// give the series. Empty when no sheet has a number.
    fn whole_set_renumbering(&self) -> Vec<(u64, String, String)> {
        let start = self
            .layouts()
            .iter()
            .filter_map(|layout| layout.number().and_then(split_number))
            .min_by_key(|(_, first, _)| *first);
        let Some((prefix, first, digits)) = start else {
            return Vec::new();
        };
        let series = FolderSeries {
            prefix,
            first,
            digits,
        };
        self.layouts()
            .iter()
            .enumerate()
            .map(|(index, layout)| {
                let number = series.number(first.saturating_add(index as u64));
                let old = layout.number().unwrap_or_default().to_owned();
                (layout.id, old, number)
            })
            .collect()
    }

    /// Whether renumbering `scope` would change a sheet's number.
    fn renumber_changes(&self, scope: &NumberScope) -> bool {
        self.renumbering(scope)
            .iter()
            .any(|(_, old, new)| old != new)
    }

    /// Whether a Renumber of `scope` is offered: its numbers and the order of its sheets part
    /// ways. A folder's series is offered for its own sheets; the whole set only when no folder
    /// has a series.
    #[must_use]
    pub fn renumber_offered(&self, scope: &NumberScope) -> bool {
        match scope {
            NumberScope::Folder(folder) => {
                self.folder_series(folder).is_some() && self.renumber_changes(scope)
            }
            NumberScope::Whole => {
                self.state.layout_folder_series.is_empty() && self.renumber_changes(scope)
            }
        }
    }

    /// The Renumber offered for sheet `id` when its numbers and order part ways: its folder's, when
    /// the folder has a series, else the whole set when no folder has one.
    #[must_use]
    pub fn renumber_offer(&self, id: u64) -> Option<NumberScope> {
        let layout = self.layout(id)?;
        if let Some(folder) = layout.folder() {
            if self.folder_series(folder).is_some() {
                let scope = NumberScope::Folder(folder.to_owned());
                return self.renumber_offered(&scope).then_some(scope);
            }
        }
        self.renumber_offered(&NumberScope::Whole)
            .then_some(NumberScope::Whole)
    }

    /// Numbers a new sheet that has just been placed in a folder with a series, by the next free
    /// number of that series. A sheet in no such folder is left as it is.
    pub(crate) fn number_new_sheet(&mut self, id: u64) {
        let Some(folder) = self.layout(id).and_then(Layout::folder).map(str::to_owned) else {
            return;
        };
        if let Some(number) = self.next_folder_number(&folder) {
            self.set_layout_text(id, NUMBER, &number);
        }
    }

    /// Deletes a folder; the layouts in it stay, in no folder.
    pub fn delete_layout_folder(&mut self, folder: &str) {
        self.state.layout_folders = self.layout_folders();
        self.state.layout_folders.retain(|f| f != folder);
        self.state.layout_folder_series.remove(folder);
        for id in self.layouts_in(folder) {
            self.set_layout_text(id, FOLDER, "");
        }
        self.sort_layouts_by_folder();
    }

    /// Puts a layout in `folder` (or in none), before the layout `before` or else last in it.
    pub fn place_layout(&mut self, id: u64, folder: Option<&str>, before: Option<u64>) {
        let Some(from) = self.layouts().iter().position(|l| l.id == id) else {
            return;
        };
        if before == Some(id) {
            return;
        }
        self.set_layout_text(id, FOLDER, folder.unwrap_or_default());
        let layout = self.state.layouts.remove(from);
        let to = before
            .and_then(|b| self.layouts().iter().position(|l| l.id == b))
            .unwrap_or(self.state.layouts.len());
        self.state.layouts.insert(to, layout);
        self.sort_layouts_by_folder();
    }

    fn layouts_in(&self, folder: &str) -> Vec<u64> {
        let inside = self.layouts().iter().filter(|l| l.folder() == Some(folder));
        inside.map(|l| l.id).collect()
    }

    /// The layouts in the order they are listed, which the sheet index and Print use: those in no
    /// folder, then each folder's.
    fn sort_layouts_by_folder(&mut self) {
        let folders = self.layout_folders();
        self.state.layouts.sort_by_key(|l| {
            l.folder()
                .and_then(|folder| folders.iter().position(|f| f == folder))
                .map_or(0, |index| index + 1)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::PaperUnit;

    fn sheets(names: &[&str]) -> (Document, Vec<u64>) {
        let mut doc = Document::default();
        let ids = names
            .iter()
            .map(|n| doc.add_layout_sized((*n).to_owned(), [420.0, 297.0], PaperUnit::Millimetres))
            .collect();
        (doc, ids)
    }

    fn order(doc: &Document) -> Vec<&str> {
        doc.layouts().iter().map(|l| l.name.as_str()).collect()
    }

    #[test]
    fn layouts_go_into_folders_and_stay_in_the_order_listed() {
        let (mut doc, ids) = sheets(&["a", "b", "c", "d"]);
        assert_eq!(doc.add_layout_folder("Licensing"), "Licensing");
        assert_eq!(doc.add_layout_folder("Licensing"), "Licensing 2");
        doc.place_layout(ids[0], Some("Licensing 2"), None);
        doc.place_layout(ids[1], Some("Licensing"), None);
        assert_eq!(order(&doc), ["c", "d", "b", "a"]);
        doc.place_layout(ids[3], Some("Licensing"), Some(ids[1]));
        assert_eq!(order(&doc), ["c", "d", "b", "a"]);
        doc.place_layout(ids[0], None, Some(ids[2]));
        assert_eq!(order(&doc), ["a", "c", "d", "b"]);
        assert_eq!(doc.layout(ids[0]).unwrap().folder(), None);
    }

    #[test]
    fn folders_are_renamed_and_deleted_without_losing_their_layouts() {
        let (mut doc, ids) = sheets(&["a", "b"]);
        doc.set_layout_text(ids[0], FOLDER, "From a file");
        doc.add_layout_folder("Client");
        assert_eq!(doc.layout_folders(), ["From a file", "Client"]);
        assert!(!doc.rename_layout_folder("Client", "From a file"));
        assert!(!doc.rename_layout_folder("Client", "  "));
        assert!(doc.rename_layout_folder("From a file", "Construction"));
        assert_eq!(doc.layout(ids[0]).unwrap().folder(), Some("Construction"));
        assert_eq!(doc.layout_folders(), ["Construction", "Client"]);
        doc.delete_layout_folder("Construction");
        assert_eq!(doc.layout_folders(), ["Client"]);
        assert_eq!(order(&doc), ["a", "b"]);
    }

    #[test]
    fn a_new_layout_joins_the_open_ones_folder_and_a_copy_has_no_number() {
        let (mut doc, ids) = sheets(&["a"]);
        doc.place_layout(ids[0], Some("Client"), None);
        doc.set_layout_text(ids[0], NUMBER, "A-101");
        let outside = doc.add_layout_sized("b".to_owned(), [1.0, 1.0], PaperUnit::Inches);
        assert_eq!(doc.layout(outside).unwrap().folder(), None);
        doc.set_space(Some(ids[0]));
        let inside = doc.add_layout_sized("c".to_owned(), [1.0, 1.0], PaperUnit::Inches);
        assert_eq!(doc.layout(inside).unwrap().folder(), Some("Client"));
        assert_eq!(order(&doc), ["b", "a", "c"]);
        let copy = doc.copy_layout(ids[0], "d".to_owned()).unwrap();
        let copy = doc.layout(copy).unwrap();
        assert_eq!((copy.number(), copy.folder()), (None, Some("Client")));
    }

    fn numbered(doc: &Document, id: u64) -> Option<String> {
        doc.layout(id).and_then(Layout::number).map(str::to_owned)
    }

    fn construction_series() -> FolderSeries {
        FolderSeries {
            prefix: "A-".to_owned(),
            first: 101,
            digits: 3,
        }
    }

    #[test]
    fn a_folder_series_numbers_its_sheets_again_in_order_and_skips_numbers_outside_it() {
        let (mut doc, ids) = sheets(&["a", "b", "c"]);
        doc.add_layout_folder("Construction");
        doc.place_layout(ids[0], Some("Construction"), None);
        doc.place_layout(ids[2], Some("Construction"), None);
        assert_eq!(order(&doc), ["b", "a", "c"]);
        doc.set_layout_text(ids[1], NUMBER, "A-101");
        assert!(doc.set_folder_series("Construction", Some(construction_series())));
        assert!(!doc.set_folder_series("Nowhere", Some(construction_series())));
        assert_eq!(construction_series().number(5), "A-005");
        assert_eq!(
            doc.next_folder_number("Construction").as_deref(),
            Some("A-102")
        );
        assert_eq!(
            doc.folder_renumbering("Construction"),
            [
                (ids[0], String::new(), "A-102".to_owned()),
                (ids[2], String::new(), "A-103".to_owned()),
            ]
        );
        assert_eq!(doc.renumber_folder("Construction"), 2);
        assert_eq!(numbered(&doc, ids[0]).as_deref(), Some("A-102"));
        assert_eq!(numbered(&doc, ids[1]).as_deref(), Some("A-101"));
        assert_eq!(numbered(&doc, ids[2]).as_deref(), Some("A-103"));
    }

    #[test]
    fn a_new_sheet_in_a_folder_with_a_series_takes_the_next_free_number() {
        let (mut doc, ids) = sheets(&["a"]);
        doc.add_layout_folder("Construction");
        doc.place_layout(ids[0], Some("Construction"), None);
        assert!(doc.set_folder_series("Construction", Some(construction_series())));
        doc.set_space(Some(ids[0]));
        let first = doc.add_layout_sized("b".to_owned(), [1.0, 1.0], PaperUnit::Inches);
        let second = doc.add_layout_sized("c".to_owned(), [1.0, 1.0], PaperUnit::Inches);
        assert_eq!(numbered(&doc, first).as_deref(), Some("A-101"));
        assert_eq!(numbered(&doc, second).as_deref(), Some("A-102"));
        assert_eq!(
            numbered(&doc, ids[0]),
            None,
            "a sheet made before the series keeps none"
        );
    }

    #[test]
    fn a_series_follows_its_folder_when_renamed_and_goes_with_it_when_deleted() {
        let (mut doc, _) = sheets(&["a"]);
        doc.add_layout_folder("Construction");
        assert!(doc.set_folder_series("Construction", Some(construction_series())));
        assert!(doc.rename_layout_folder("Construction", "Build"));
        assert_eq!(doc.folder_series("Construction"), None);
        assert_eq!(doc.folder_series("Build"), Some(&construction_series()));
        doc.delete_layout_folder("Build");
        assert_eq!(doc.folder_series("Build"), None);
    }

    #[test]
    fn a_move_keeps_the_numbers_and_renumber_is_offered_when_they_part_ways() {
        let (mut doc, ids) = sheets(&["a", "b", "c"]);
        for (id, number) in ids.iter().zip(["A-101", "A-102", "A-103"]) {
            doc.set_layout_text(*id, NUMBER, number);
        }
        assert_eq!(
            doc.renumber_offer(ids[0]),
            None,
            "the order and numbers agree"
        );
        // The third sheet moves up past the second: its number stays with it.
        assert!(doc.step_layout(ids[2], false));
        assert_eq!(order(&doc), ["a", "c", "b"]);
        assert_eq!(numbered(&doc, ids[1]).as_deref(), Some("A-102"));
        assert_eq!(numbered(&doc, ids[2]).as_deref(), Some("A-103"));
        assert_eq!(doc.renumber_offer(ids[0]), Some(NumberScope::Whole));
        assert_eq!(
            doc.renumbering(&NumberScope::Whole),
            [
                (ids[0], "A-101".to_owned(), "A-101".to_owned()),
                (ids[2], "A-103".to_owned(), "A-102".to_owned()),
                (ids[1], "A-102".to_owned(), "A-103".to_owned()),
            ]
        );
        assert_eq!(doc.renumber(&NumberScope::Whole), 3);
        assert_eq!(
            doc.renumber_offer(ids[0]),
            None,
            "renumbered, nothing to offer"
        );
    }

    #[test]
    fn a_folder_with_a_series_offers_its_own_renumber_and_the_whole_set_none() {
        let (mut doc, ids) = sheets(&["a", "b", "c"]);
        doc.add_layout_folder("Construction");
        doc.place_layout(ids[0], Some("Construction"), None);
        doc.place_layout(ids[1], Some("Construction"), None);
        assert!(doc.set_folder_series("Construction", Some(construction_series())));
        doc.set_layout_text(ids[0], NUMBER, "A-101");
        doc.set_layout_text(ids[1], NUMBER, "A-102");
        assert_eq!(doc.renumber_offer(ids[0]), None);
        assert!(doc.step_layout(ids[1], false));
        assert_eq!(order(&doc), ["c", "b", "a"]);
        let scope = NumberScope::Folder("Construction".to_owned());
        assert_eq!(doc.renumber_offer(ids[0]), Some(scope.clone()));
        // The series is for the folder's sheets, so no whole-set Renumber is offered for a sheet
        // outside it while a folder has a series.
        assert_eq!(doc.renumber_offer(ids[2]), None);
        assert_eq!(doc.renumber(&scope), 2);
        assert_eq!(numbered(&doc, ids[1]).as_deref(), Some("A-101"));
        assert_eq!(numbered(&doc, ids[0]).as_deref(), Some("A-102"));
        assert_eq!(doc.renumber_offer(ids[0]), None);
    }

    #[test]
    fn a_whole_set_with_no_numbers_offers_nothing() {
        let (mut doc, ids) = sheets(&["a", "b"]);
        assert!(doc.step_layout(ids[1], false));
        assert_eq!(doc.renumber_offer(ids[0]), None);
    }
}
