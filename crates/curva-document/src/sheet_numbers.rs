//! Sheet numbers and the fields a title block reads (spec `layouts-and-views-panels.md` §3). A
//! sheet's number is its layout's `Number` text (see `layout_folders`), unique in the model; the
//! next number under a prefix follows a folder's numbering (A-1xx, A-2xx).

use super::Document;
use crate::layout_folders::NUMBER;

/// Why a sheet number was not set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetNumberError {
    /// There is no layout with that id.
    NoLayout,
    /// Another layout has that number.
    Taken,
    /// It is a template, which is never numbered.
    Template,
}

impl Document {
    /// The sheet number of a layout, if it has one.
    #[must_use]
    pub fn sheet_number(&self, layout: u64) -> Option<&str> {
        self.state
            .layouts
            .iter()
            .find(|l| l.id == layout)?
            .number()
            .filter(|number| !number.is_empty())
    }

    /// Sets a layout's sheet number; an empty one clears it. Numbers are unique in the model,
    /// ignoring case, and spaces at the ends do not count.
    pub fn set_sheet_number(&mut self, layout: u64, number: &str) -> Result<(), SheetNumberError> {
        if !self.state.layouts.iter().any(|l| l.id == layout) {
            return Err(SheetNumberError::NoLayout);
        }
        if self
            .state
            .layouts
            .iter()
            .any(|l| l.id == layout && l.is_template())
        {
            return Err(SheetNumberError::Template);
        }
        let number = number.trim();
        if !number.is_empty() {
            let taken = self.state.layouts.iter().any(|other| {
                other.id != layout
                    && other
                        .number()
                        .is_some_and(|held| held.eq_ignore_ascii_case(number))
            });
            if taken {
                return Err(SheetNumberError::Taken);
            }
        }
        if let Some(found) = self.state.layouts.iter_mut().find(|l| l.id == layout) {
            if number.is_empty() {
                found.user_text.remove(NUMBER);
            } else {
                found.user_text.insert(NUMBER.to_owned(), number.to_owned());
            }
        }
        // The section marks show the sheet number, so they follow the renumbering.
        self.redraw_section_marks();
        Ok(())
    }

    /// The next number under `prefix` with `width` digits: after "A-101" comes "A-102". A prefix
    /// with no numbers yet gives its first: "A-1" and 2 give "A-101".
    #[must_use]
    pub fn next_sheet_number(&self, prefix: &str, width: usize) -> String {
        let highest = self
            .state
            .layouts
            .iter()
            .filter_map(|layout| {
                let digits = layout.number()?.strip_prefix(prefix)?;
                if digits.len() != width || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                digits.parse::<u64>().ok()
            })
            .max()
            .unwrap_or(0);
        format!("{prefix}{:0width$}", highest + 1, width = width)
    }

    /// The text a title block field shows for a layout: `SheetNumber` or `SheetName`. None for
    /// any other field, or a layout that is gone.
    #[must_use]
    pub fn sheet_field(&self, layout: u64, field: &str) -> Option<String> {
        let found = self.state.layouts.iter().find(|l| l.id == layout)?;
        match field {
            "SheetNumber" => Some(self.sheet_number(layout).unwrap_or("").to_owned()),
            "SheetName" => Some(found.name.clone()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::paper_size;

    fn sheet(doc: &mut Document, name: &str) -> u64 {
        doc.add_layout(name.to_owned(), paper_size("A3").unwrap(), true)
    }

    #[test]
    fn a_number_is_unique_in_the_model_and_an_empty_one_clears_it() {
        let mut doc = Document::default();
        let plan = sheet(&mut doc, "Ground floor");
        let section = sheet(&mut doc, "Section");
        assert_eq!(doc.set_sheet_number(plan, " A-101 "), Ok(()));
        assert_eq!(doc.sheet_number(plan), Some("A-101"));
        assert_eq!(
            doc.set_sheet_number(section, "a-101"),
            Err(SheetNumberError::Taken)
        );
        assert_eq!(doc.set_sheet_number(plan, "A-101"), Ok(()));
        assert_eq!(doc.set_sheet_number(plan, "  "), Ok(()));
        assert_eq!(doc.sheet_number(plan), None);
        assert_eq!(
            doc.set_sheet_number(99, "A-1"),
            Err(SheetNumberError::NoLayout)
        );
    }

    #[test]
    fn the_next_number_follows_the_prefix_and_a_deleted_sheet_frees_its_number() {
        let mut doc = Document::default();
        assert_eq!(doc.next_sheet_number("A-1", 2), "A-101");
        let plan = sheet(&mut doc, "Plan");
        doc.set_sheet_number(plan, "A-101").unwrap();
        let roof = sheet(&mut doc, "Roof");
        doc.set_sheet_number(roof, "A-102").unwrap();
        assert_eq!(doc.next_sheet_number("A-1", 2), "A-103");
        assert_eq!(doc.next_sheet_number("A-2", 2), "A-201");
        doc.delete_layout(roof);
        assert_eq!(doc.next_sheet_number("A-1", 2), "A-102");
    }

    #[test]
    fn a_title_block_reads_the_number_and_the_name() {
        let mut doc = Document::default();
        let plan = sheet(&mut doc, "Ground floor");
        assert_eq!(doc.sheet_field(plan, "SheetNumber").as_deref(), Some(""));
        doc.set_sheet_number(plan, "A-101").unwrap();
        assert_eq!(
            doc.sheet_field(plan, "SheetNumber").as_deref(),
            Some("A-101")
        );
        assert_eq!(
            doc.sheet_field(plan, "SheetName").as_deref(),
            Some("Ground floor")
        );
        assert_eq!(doc.sheet_field(plan, "Client"), None);
    }
}
