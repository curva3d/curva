//! The start number of a layout folder (spec `layouts-and-views-panels.md` §3, Folders): a new layout
//! in it, and Renumber folder, count on from it, skipping numbers in use. Nothing already numbered
//! changes by itself, and a folder without a start behaves as before.

use crate::Document;

/// The number after `number`: its last digits counted on, its prefix and width kept ("A-101" gives
/// "A-102"). None when the number ends in no digits.
#[must_use]
pub fn number_after(number: &str) -> Option<String> {
    let digits = number
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .count();
    if digits == 0 {
        return None;
    }
    let split = number.len() - digits;
    let value: u64 = number[split..].parse().ok()?;
    Some(format!(
        "{}{:0width$}",
        &number[..split],
        value + 1,
        width = digits
    ))
}

/// A number split into its prefix, its last digits as a value, and how many digits it has.
fn split_number(number: &str) -> Option<(&str, u64, usize)> {
    let digits = number
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .count();
    if digits == 0 {
        return None;
    }
    let split = number.len() - digits;
    Some((&number[..split], number[split..].parse().ok()?, digits))
}

impl Document {
    /// The start number of a folder, if it has one.
    #[must_use]
    pub fn folder_start(&self, folder: &str) -> Option<&str> {
        self.state
            .folder_start_numbers
            .get(folder)
            .map(String::as_str)
    }

    /// The start a new folder suggests: the next free hundred after the highest number in use (sheets
    /// and folder starts), with that number's prefix; "A-101" when nothing is numbered yet.
    #[must_use]
    pub fn suggested_folder_start(&self) -> String {
        let highest = self
            .layouts()
            .iter()
            .filter_map(|l| l.number().map(str::to_owned))
            .chain(self.state.folder_start_numbers.values().cloned())
            .filter_map(|n| {
                split_number(&n).map(|(prefix, value, width)| (value, prefix.to_owned(), width))
            })
            .max_by_key(|(value, _, _)| *value);
        match highest {
            Some((value, prefix, width)) => {
                let next = (value / 100 + 1) * 100 + 1;
                format!(
                    "{prefix}{next:0width$}",
                    width = width.max(next.to_string().len())
                )
            }
            None => "A-101".to_owned(),
        }
    }

    /// Sets the start number of a folder, or clears it when `start` is None or blank.
    pub fn set_folder_start(&mut self, folder: &str, start: Option<&str>) {
        match start.map(str::trim).filter(|s| !s.is_empty()) {
            Some(start) => {
                self.state
                    .folder_start_numbers
                    .insert(folder.to_owned(), start.to_owned());
            }
            None => {
                self.state.folder_start_numbers.remove(folder);
            }
        }
    }

    /// The first number from `start` on that no layout outside `skip` has.
    fn free_number_from(&self, start: &str, skip: &[u64]) -> Option<String> {
        let mut number = start.to_owned();
        while self
            .layouts()
            .iter()
            .any(|l| !skip.contains(&l.id) && l.number() == Some(number.as_str()))
        {
            number = number_after(&number)?;
        }
        Some(number)
    }

    /// Numbers a layout that has no number from its folder's start, as a new layout in the folder
    /// is. Does nothing for a numbered layout, or when its folder has no start.
    pub(crate) fn number_in_folder(&mut self, layout: u64) {
        let folder = self
            .layouts()
            .iter()
            .find(|l| l.id == layout)
            .and_then(|l| l.folder().map(str::to_owned));
        let Some(start) = folder.and_then(|f| self.folder_start(&f).map(str::to_owned)) else {
            return;
        };
        if self.sheet_number(layout).is_some() {
            return;
        }
        if let Some(number) = self.free_number_from(&start, &[layout]) {
            let _ = self.set_sheet_number(layout, &number);
        }
    }

    /// Renumber folder: each layout in it gets the next free number from the folder's start, in the
    /// order they are listed. False when the folder has no start.
    pub fn renumber_folder(&mut self, folder: &str) -> bool {
        let Some(start) = self.folder_start(folder).map(str::to_owned) else {
            return false;
        };
        let inside: Vec<u64> = self
            .layouts()
            .iter()
            .filter(|l| l.folder() == Some(folder))
            .map(|l| l.id)
            .collect();
        let mut from = start;
        for layout in inside.clone() {
            let Some(number) = self.free_number_from(&from, &inside) else {
                break;
            };
            let _ = self.set_sheet_number(layout, &number);
            match number_after(&number) {
                Some(next) => from = next,
                None => break,
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::PaperUnit;

    fn sheet(doc: &mut Document, name: &str) -> u64 {
        doc.add_layout_sized(name.to_owned(), [297.0, 210.0], PaperUnit::Millimetres)
    }

    #[test]
    fn a_number_counts_on_keeping_its_prefix_and_width() {
        assert_eq!(number_after("A-101").as_deref(), Some("A-102"));
        assert_eq!(number_after("A-199").as_deref(), Some("A-200"));
        assert_eq!(number_after("A"), None);
    }

    #[test]
    fn a_new_layout_in_a_folder_with_a_start_counts_on_past_numbers_in_use() {
        let mut doc = Document::default();
        let taken = sheet(&mut doc, "Taken");
        doc.set_sheet_number(taken, "A-101").unwrap();
        let folder = doc.add_layout_folder("Construction");
        doc.set_folder_start(&folder, Some("A-101"));
        let new = sheet(&mut doc, "New");
        doc.place_layout(new, Some(&folder), None);
        assert_eq!(doc.sheet_number(new), Some("A-102"));
        assert_eq!(doc.sheet_number(taken), Some("A-101"));
    }

    #[test]
    fn a_new_folder_suggests_the_next_free_hundred() {
        let mut doc = Document::default();
        assert_eq!(doc.suggested_folder_start(), "A-101");
        let folder = doc.add_layout_folder("Licensing");
        doc.set_folder_start(&folder, Some("A-101"));
        assert_eq!(doc.suggested_folder_start(), "A-201");
    }

    #[test]
    fn a_folder_without_a_start_numbers_nothing_and_renumbers_nothing() {
        let mut doc = Document::default();
        let folder = doc.add_layout_folder("Plain");
        let layout = sheet(&mut doc, "Plan");
        doc.place_layout(layout, Some(&folder), None);
        assert_eq!(doc.sheet_number(layout), None);
        assert!(!doc.renumber_folder(&folder));
    }

    #[test]
    fn renumber_folder_counts_its_layouts_on_from_the_start() {
        let mut doc = Document::default();
        let folder = doc.add_layout_folder("Licensing");
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        doc.place_layout(a, Some(&folder), None);
        doc.place_layout(b, Some(&folder), None);
        doc.set_folder_start(&folder, Some("A-201"));
        assert!(doc.renumber_folder(&folder));
        assert_eq!(doc.sheet_number(a), Some("A-201"));
        assert_eq!(doc.sheet_number(b), Some("A-202"));
    }
}
