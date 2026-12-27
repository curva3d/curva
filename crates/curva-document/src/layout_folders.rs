//! Folders of layouts and sheet numbers (spec `layouts-and-views-panels.md` §3, #874). A layout
//! keeps both as its user text, `Folder` and `Number`, so they go to `.3dm` files and back, and
//! fields can show them, as `Title` already does. The model keeps the folders' order.

use crate::Document;
use crate::layouts::Layout;

/// The layout user text holding a sheet's number, such as `A-101`.
pub const NUMBER: &str = "Number";
/// The layout user text holding the folder a layout is in.
pub const FOLDER: &str = "Folder";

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
        for id in self.layouts_in(folder) {
            self.set_layout_text(id, FOLDER, name);
        }
        true
    }

    /// Deletes a folder; the layouts in it stay, in no folder.
    pub fn delete_layout_folder(&mut self, folder: &str) {
        self.state.layout_folders = self.layout_folders();
        self.state.layout_folders.retain(|f| f != folder);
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
        if folder.is_some() {
            self.number_in_folder(id);
        }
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
}

impl Document {
    /// Whether the sheet's number was typed by hand, which renumbering keeps.
    #[must_use]
    pub fn number_is_typed(&self, id: u64) -> bool {
        self.layout(id)
            .is_some_and(|layout| layout.user_text.get(NUMBER_TYPED).is_some_and(|v| v == "1"))
    }

    /// Gives a sheet a number typed by hand, which renumbering keeps. False when there is no such sheet.
    pub fn type_sheet_number(&mut self, id: u64, number: &str) -> bool {
        self.set_layout_text(id, NUMBER, number) && self.set_layout_text(id, NUMBER_TYPED, "1")
    }
}

impl Document {
    /// What the chosen sheets show for a field: the value they all share, `varies` where they differ, or `None`
    /// when no sheet has it.
    #[must_use]
    pub fn sheets_field(&self, ids: &[u64], key: &str) -> Option<String> {
        let values: Vec<&str> = ids
            .iter()
            .filter_map(|id| self.layout(*id))
            .map(|layout| layout.user_text.get(key).map_or("", String::as_str))
            .collect();
        let first = *values.first()?;
        if values.iter().all(|v| *v == first) {
            (!first.is_empty()).then(|| first.to_owned())
        } else {
            Some("Varies".to_owned())
        }
    }

    /// Sets a field on every chosen sheet, as one change. Returns how many sheets it was set on.
    pub fn set_field_on_sheets(&mut self, ids: &[u64], key: &str, value: &str) -> usize {
        ids.iter()
            .filter(|id| self.set_layout_text(**id, key, value))
            .count()
    }
}

#[cfg(test)]
mod field_tests {
    use crate::Document;
    use crate::layouts::paper_size;

    fn sheets(count: usize) -> (Document, Vec<u64>) {
        let mut doc = Document::default();
        let ids = (0..count)
            .map(|_| doc.add_layout(String::new(), paper_size("A3").unwrap(), true))
            .collect();
        (doc, ids)
    }

    #[test]
    fn a_field_set_on_chosen_sheets_shows_its_value_and_varies_where_they_differ() {
        let (mut doc, ids) = sheets(3);
        assert_eq!(doc.sheets_field(&ids, "CheckedBy"), None);
        assert_eq!(doc.set_field_on_sheets(&ids[..2], "CheckedBy", "LV"), 2);
        assert_eq!(
            doc.sheets_field(&ids[..2], "CheckedBy").as_deref(),
            Some("LV")
        );
        assert_eq!(
            doc.sheets_field(&ids, "CheckedBy").as_deref(),
            Some("Varies")
        );
        assert_eq!(doc.set_field_on_sheets(&ids, "CheckedBy", "MK"), 3);
        assert_eq!(doc.sheets_field(&ids, "CheckedBy").as_deref(), Some("MK"));
    }

    #[test]
    fn a_field_set_on_no_sheet_does_nothing() {
        let (mut doc, _) = sheets(1);
        assert_eq!(doc.set_field_on_sheets(&[999], "Status", "Issued"), 0);
    }
}

/// The layout user text holding the fingerprint a sheet had when it was last printed or exported.
pub const PRINTED: &str = "PrintedFingerprint";

/// A stable 64-bit hash of a text (FNV-1a), the same in every build.
fn fnv1a(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

impl Document {
    /// A fingerprint of what a sheet prints: its own record, without the fingerprint it was last printed with.
    #[must_use]
    pub fn sheet_fingerprint(&self, id: u64) -> Option<String> {
        let mut layout = self.layout(id)?.clone();
        layout.user_text.remove(PRINTED);
        serde_json::to_string(&layout).ok().map(|text| fnv1a(&text))
    }

    /// Whether a sheet differs from when it was last printed or exported. One never printed counts as changed.
    #[must_use]
    pub fn changed_since_print(&self, id: u64) -> bool {
        let Some(now) = self.sheet_fingerprint(id) else {
            return false;
        };
        self.layout(id)
            .and_then(|layout| layout.user_text.get(PRINTED))
            .is_none_or(|was| *was != now)
    }

    /// Records that the chosen sheets are printed as they are now.
    pub fn mark_printed(&mut self, ids: &[u64]) {
        for id in ids {
            if let Some(now) = self.sheet_fingerprint(*id) {
                self.set_layout_text(*id, PRINTED, &now);
            }
        }
    }
}

#[cfg(test)]
mod print_tests {
    use crate::Document;
    use crate::layouts::paper_size;

    #[test]
    fn a_sheet_is_changed_until_it_is_printed_and_again_after_an_edit() {
        let mut doc = Document::default();
        let id = doc.add_layout(String::new(), paper_size("A3").unwrap(), true);
        assert!(
            doc.changed_since_print(id),
            "never printed counts as changed"
        );
        doc.mark_printed(&[id]);
        assert!(!doc.changed_since_print(id));
        doc.set_layout_text(id, "Title", "Ground floor plan");
        assert!(doc.changed_since_print(id));
        doc.mark_printed(&[id]);
        assert!(!doc.changed_since_print(id));
    }

    #[test]
    fn recording_the_print_does_not_itself_count_as_a_change() {
        let mut doc = Document::default();
        let id = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        doc.mark_printed(&[id]);
        doc.mark_printed(&[id]);
        assert!(!doc.changed_since_print(id));
    }
}

impl Document {
    /// The sheets in the order the Layouts panel lists them: those in no folder first, then each folder's in its
    /// own order, with the model's order within each. A sheet no folder lists goes last. Shift, numbering and
    /// printing all use this order.
    #[must_use]
    pub fn panel_order(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = Vec::new();
        for folder in
            std::iter::once(None).chain(self.layout_folders().iter().map(|f| Some(f.as_str())))
        {
            ids.extend(
                self.layouts()
                    .iter()
                    .filter(|layout| layout.folder() == folder)
                    .map(|layout| layout.id),
            );
        }
        for layout in self.layouts() {
            if !ids.contains(&layout.id) {
                ids.push(layout.id);
            }
        }
        ids
    }
}

#[cfg(test)]
mod order_tests {
    use crate::Document;
    use crate::layout_folders::FOLDER;
    use crate::layouts::paper_size;

    #[test]
    fn the_panel_order_puts_unfiled_sheets_first_then_each_folder_with_two_folders() {
        let mut doc = Document::default();
        let ids: Vec<u64> = (0..5)
            .map(|_| doc.add_layout(String::new(), paper_size("A3").unwrap(), true))
            .collect();
        // Model order 0..5. Folder "Plans" holds 3 and 0; folder "Sections" holds 4; 1 and 2 are unfiled.
        assert!(doc.set_layout_text(ids[3], FOLDER, "Plans"));
        assert!(doc.set_layout_text(ids[0], FOLDER, "Plans"));
        assert!(doc.set_layout_text(ids[4], FOLDER, "Sections"));
        let order = doc.panel_order();
        assert_eq!(order.len(), 5);
        // Unfiled first in model order, then "Plans" (its folder order first, then model order), then "Sections".
        let folders: Vec<Option<String>> = order
            .iter()
            .map(|id| doc.layout(*id).and_then(|l| l.folder().map(str::to_owned)))
            .collect();
        assert_eq!(folders[0], None);
        assert_eq!(folders[1], None);
        assert_eq!(folders[2].as_deref(), Some("Plans"));
        assert_eq!(folders[3].as_deref(), Some("Plans"));
        assert_eq!(folders[4].as_deref(), Some("Sections"));
        assert_eq!(&order[0..2], &[ids[1], ids[2]]);
    }
}

impl Document {
    /// Places several sheets in a folder, or none, before `before` (or at the end), keeping their order as given.
    pub fn place_layouts(&mut self, ids: &[u64], folder: Option<&str>, before: Option<u64>) {
        for id in ids {
            self.place_layout(*id, folder, before);
        }
    }
}

#[cfg(test)]
mod place_tests {
    use crate::Document;
    use crate::layouts::paper_size;

    #[test]
    fn several_chosen_sheets_move_to_one_folder_in_their_order() {
        let mut doc = Document::default();
        let ids: Vec<u64> = (0..3)
            .map(|_| doc.add_layout(String::new(), paper_size("A3").unwrap(), true))
            .collect();
        doc.place_layouts(&[ids[0], ids[2]], Some("Plans"), None);
        for id in [ids[0], ids[2]] {
            assert_eq!(doc.layout(id).and_then(|l| l.folder()), Some("Plans"));
        }
        assert_eq!(doc.layout(ids[1]).and_then(|l| l.folder()), None);
        let order = doc.panel_order();
        assert_eq!(&order[1..], &[ids[0], ids[2]]);
    }
}

impl Document {
    /// Adds one revision to each chosen sheet, with the same mark, date, description and author. Returns how many
    /// sheets got it.
    pub fn add_revision_to_sheets(
        &mut self,
        ids: &[u64],
        revision: &crate::sheet::Revision,
    ) -> usize {
        ids.iter()
            .filter(|id| self.add_revision(**id, revision.clone()))
            .count()
    }
}

#[cfg(test)]
mod revision_tests {
    use crate::Document;
    use crate::layouts::paper_size;
    use crate::sheet::Revision;

    #[test]
    fn one_revision_goes_on_each_chosen_sheet_and_no_other() {
        let mut doc = Document::default();
        let ids: Vec<u64> = (0..3)
            .map(|_| doc.add_layout(String::new(), paper_size("A3").unwrap(), true))
            .collect();
        let revision = Revision {
            mark: "B".to_owned(),
            date: "2026-12-27".to_owned(),
            description: "Walls moved".to_owned(),
            by: "LV".to_owned(),
        };
        assert_eq!(doc.add_revision_to_sheets(&[ids[0], ids[2]], &revision), 2);
        for id in [ids[0], ids[2]] {
            assert_eq!(
                doc.layout(id)
                    .and_then(|l| l.user_text.get("Revision"))
                    .map(String::as_str),
                Some("B")
            );
        }
        assert_eq!(
            doc.layout(ids[1]).and_then(|l| l.user_text.get("Revision")),
            None
        );
        assert_eq!(doc.add_revision_to_sheets(&[999], &revision), 0);
    }
}

/// The prefix and number of a sheet's number, such as `A-` and `107` for `A-107`; `None` when it has no digits.
fn number_parts(doc: &Document, id: u64) -> Option<(String, u64)> {
    let text = doc.layout(id)?.number()?;
    let digits = text
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .count();
    let (head, tail) = text.split_at(text.len() - digits);
    Some((head.to_owned(), tail.parse().ok()?))
}

impl Document {
    /// Numbers the sheet `inserted`, which has just been placed, after the one before it, and moves the automatic
    /// numbers after it on by one. A number typed by hand stays, and the count goes on from it. Returns how many
    /// sheets changed.
    pub fn renumber_after(&mut self, inserted: u64) -> usize {
        let ids = self.panel_order();
        let Some(at) = ids.iter().position(|id| *id == inserted) else {
            return 0;
        };
        let mut changed = 0;
        let mut last = if at > 0 {
            number_parts(self, ids[at - 1])
        } else {
            None
        };
        if self.number_is_typed(inserted) {
            if let Some(found) = number_parts(self, inserted) {
                last = Some(found);
            }
        } else if let Some((prefix, n)) = last.clone() {
            self.set_layout_text(inserted, NUMBER, &format!("{prefix}{}", n + 1));
            changed += 1;
            last = Some((prefix, n + 1));
        }
        for id in &ids[at + 1..] {
            if self.number_is_typed(*id) {
                if let Some(found) = number_parts(self, *id) {
                    last = Some(found);
                }
                continue;
            }
            let Some((prefix, n)) = last.clone() else {
                continue;
            };
            self.set_layout_text(*id, NUMBER, &format!("{prefix}{}", n + 1));
            changed += 1;
            last = Some((prefix, n + 1));
        }
        changed
    }
}

impl Document {
    /// Records the sheets chosen in the Layouts panel, for a command that works on several of them. Not an undo step,
    /// and not saved.
    pub fn set_chosen_sheets(&mut self, ids: &[u64]) {
        self.chosen_sheets = ids.to_vec();
    }

    /// The sheets chosen in the Layouts panel, in the order they were chosen.
    #[must_use]
    pub fn chosen_sheets(&self) -> &[u64] {
        &self.chosen_sheets
    }
}
