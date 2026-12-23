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
        // A new folder numbers its sheets from the start, as the Layouts panel suggests.
        let start = self.suggested_folder_start();
        self.set_folder_start(&name, Some(&start));
        name
    }

    /// Renames a folder of layouts. Returns whether it could: not to nothing, nor to the name of
    /// The other sheet that already has this number, if any: sheets are found by their numbers,
    /// so a number is given to one sheet only. A blank number is no number.
    #[must_use]
    pub fn layout_with_number(&self, number: &str, except: u64) -> Option<&crate::layouts::Layout> {
        let number = number.trim();
        if number.is_empty() {
            return None;
        }
        self.state
            .layouts
            .iter()
            .find(|l| l.id != except && l.user_text.get(NUMBER).is_some_and(|n| n.trim() == number))
    }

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

#[cfg(test)]
mod number_tests {
    use crate::Document;
    use crate::layout_folders::NUMBER;

    #[test]
    fn a_sheet_number_is_found_on_one_sheet_only() {
        let mut doc = Document::default();
        let paper = crate::layouts::paper_size("A4").unwrap();
        let first = doc.add_layout("First".to_owned(), paper, true);
        let second = doc.add_layout("Second".to_owned(), paper, true);
        doc.set_layout_text(first, NUMBER, "A-101");
        assert_eq!(
            doc.layout_with_number("A-101", second)
                .map(|l| l.name.as_str()),
            Some("First")
        );
        assert!(doc.layout_with_number("A-101", first).is_none());
        assert!(doc.layout_with_number("  ", second).is_none());
    }
}
