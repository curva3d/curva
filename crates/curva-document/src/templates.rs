//! Sheet templates (spec `layouts-and-views-panels.md` §3 and §5, step 4): a sheet marked as a template is offered by
//! New from template. The new sheet is a duplicate of it, with no details, numbered in the series of the folder it goes in.

use crate::Document;
use crate::layout_folders::NUMBER;
use crate::layouts::Layout;

/// The layout user text that marks a sheet as a template.
pub const TEMPLATE: &str = "Template";

impl Layout {
    /// Whether the sheet is marked as a template.
    #[must_use]
    pub fn is_template(&self) -> bool {
        self.user_text.contains_key(TEMPLATE)
    }
}

impl Document {
    /// Marks layout `id` as a template, or unmarks it. False when there is no such layout.
    pub fn set_template(&mut self, id: u64, on: bool) -> bool {
        let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        if on {
            layout
                .user_text
                .insert(TEMPLATE.to_owned(), "yes".to_owned());
        } else {
            layout.user_text.remove(TEMPLATE);
        }
        true
    }

    /// The sheets marked as templates, in the model's order.
    #[must_use]
    pub fn templates(&self) -> Vec<&Layout> {
        self.state
            .layouts
            .iter()
            .filter(|l| l.is_template())
            .collect()
    }

    /// The next sheet number after `number` in the same series: its last digits plus one, keeping the text before them,
    /// and skipping any number a sheet already has. `A-101` gives `A-102`. None when `number` ends in no digits.
    #[must_use]
    pub fn next_number(&self, number: &str) -> Option<String> {
        let split = number.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let (prefix, digits) = number.split_at(split);
        if digits.is_empty() {
            return None;
        }
        let width = digits.len();
        let mut n: u64 = digits.parse().ok()?;
        loop {
            n += 1;
            let candidate = format!("{prefix}{n:0width$}");
            if !self
                .state
                .layouts
                .iter()
                .any(|l| l.number() == Some(candidate.as_str()))
            {
                return Some(candidate);
            }
        }
    }

    /// The next sheet number for a sheet put in `folder` (None: no folder). The series comes from the highest number the
    /// folder's sheets have, continued as `next_number` does: `A-101` gives `A-102`, and `A-09` gives `A-10`. An empty
    /// folder whose name is itself a number, such as `A-200`, starts that series at its name. None otherwise, so the
    /// sheet is left unnumbered. Existing sheets are never renumbered.
    #[must_use]
    pub fn next_number_in_folder(&self, folder: Option<&str>) -> Option<String> {
        let mut highest: Option<(u64, &str)> = None;
        for layout in self.state.layouts.iter().filter(|l| l.folder() == folder) {
            let Some(number) = layout.number() else {
                continue;
            };
            let digits = &number[number.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
            let Ok(value) = digits.parse::<u64>() else {
                continue;
            };
            if highest.is_none_or(|(best, _)| value > best) {
                highest = Some((value, number));
            }
        }
        if let Some((_, number)) = highest {
            return self.next_number(number);
        }
        let name = folder?;
        let start = name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        (start < name.len() && self.next_number(name).is_some() && !self.is_taken(name))
            .then(|| name.to_owned())
    }

    /// Whether a sheet already has `number`.
    fn is_taken(&self, number: &str) -> bool {
        self.state
            .layouts
            .iter()
            .any(|l| l.number() == Some(number))
    }

    /// A new sheet made from template `template`: a duplicate with no details, named after it, not itself a template, in
    /// `folder` (None: unfiled) and numbered by that folder's series. None when `template` is not a template.
    pub fn new_from_template(&mut self, template: u64, folder: Option<&str>) -> Option<u64> {
        let source = self.layout(template)?;
        if !source.is_template() {
            return None;
        }
        let name = self.unused_layout_name(&source.name);
        let copy = self.duplicate_layout(template, name)?;
        self.set_template(copy, false);
        self.place_new_sheet(copy, folder);
        Some(copy)
    }

    /// Puts the new sheet `id` in `folder` (None: unfiled) and gives it the next number of that folder's series. A folder
    /// with no series leaves it unnumbered.
    pub fn place_new_sheet(&mut self, id: u64, folder: Option<&str>) {
        self.set_layout_text(id, crate::layout_folders::FOLDER, folder.unwrap_or(""));
        let number = self.next_number_in_folder(folder);
        self.set_layout_text(id, NUMBER, number.as_deref().unwrap_or(""));
    }

    /// The number a new sheet takes: the one after the last numbered sheet's, in its series (A-101 gives A-102), or the
    /// first free whole number (1, then 2) when no sheet has a series to follow. Never a number a sheet has.
    #[must_use]
    pub fn next_sheet_number(&self) -> String {
        let last = self
            .state
            .layouts
            .iter()
            .rev()
            .filter_map(|l| l.number())
            .find(|number| !number.is_empty());
        if let Some(next) = last.and_then(|number| self.next_number(number)) {
            return next;
        }
        (1u64..)
            .map(|n| n.to_string())
            .find(|candidate| !self.is_taken(candidate))
            .unwrap_or_default()
    }

    /// `base` when no sheet has that name yet, else `base` with the next free number after it, such as `A3 2`.
    #[must_use]
    pub fn unused_layout_name(&self, base: &str) -> String {
        if !self.layouts().iter().any(|l| l.name == base) {
            return base.to_owned();
        }
        let mut n = 2;
        loop {
            let name = format!("{base} {n}");
            if !self.layouts().iter().any(|l| l.name == name) {
                return name;
            }
            n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layout_folders::NUMBER;
    use crate::layouts::PAPER_SIZES;

    /// A sheet numbered `number`, as a template or not.
    fn sheet(doc: &mut Document, number: &str, template: bool) -> u64 {
        let id = doc.add_layout("Plan".to_owned(), PAPER_SIZES[1], true);
        assert!(doc.set_layout_text(id, NUMBER, number));
        doc.set_template(id, template);
        id
    }

    #[test]
    fn the_next_number_follows_the_series_and_skips_taken_ones() {
        let mut doc = Document::default();
        sheet(&mut doc, "A-101", false);
        assert_eq!(doc.next_number("A-101").as_deref(), Some("A-102"));
        sheet(&mut doc, "A-102", false);
        sheet(&mut doc, "A-103", false);
        assert_eq!(doc.next_number("A-101").as_deref(), Some("A-104"));
        assert_eq!(doc.next_number("Cover"), None);
    }

    #[test]
    fn a_template_makes_a_numbered_sheet_with_no_mark() {
        let mut doc = Document::default();
        let template = sheet(&mut doc, "A-100", true);
        let copy = doc.new_from_template(template, None).unwrap();
        let made = doc.layout(copy).unwrap();
        assert_eq!(made.number(), Some("A-101"));
        assert!(!made.is_template());
        assert!(doc.layout(template).unwrap().is_template());
        assert_eq!(doc.templates().len(), 1);
    }

    #[test]
    fn a_folder_continues_from_its_highest_number() {
        let mut doc = Document::default();
        let first = sheet(&mut doc, "A-101", false);
        doc.set_layout_text(first, crate::layout_folders::FOLDER, "Construction");
        let second = sheet(&mut doc, "A-102", false);
        doc.set_layout_text(second, crate::layout_folders::FOLDER, "Construction");
        assert_eq!(
            doc.next_number_in_folder(Some("Construction")).as_deref(),
            Some("A-103")
        );
        assert_eq!(doc.next_number_in_folder(None), None);
    }

    #[test]
    fn a_two_digit_series_keeps_its_width_until_it_grows() {
        let mut doc = Document::default();
        let id = sheet(&mut doc, "A-09", false);
        doc.set_layout_text(id, crate::layout_folders::FOLDER, "Plans");
        assert_eq!(
            doc.next_number_in_folder(Some("Plans")).as_deref(),
            Some("A-10")
        );
    }

    #[test]
    fn an_empty_folder_starts_from_a_number_its_name_gives() {
        let doc = Document::default();
        assert_eq!(
            doc.next_number_in_folder(Some("A-200")).as_deref(),
            Some("A-200")
        );
        assert_eq!(doc.next_number_in_folder(Some("Client")), None);
    }

    #[test]
    fn a_sheet_from_a_template_joins_the_folder_and_continues_its_series() {
        let mut doc = Document::default();
        let template = sheet(&mut doc, "A-100", true);
        let existing = sheet(&mut doc, "A-201", false);
        doc.set_layout_text(existing, crate::layout_folders::FOLDER, "Construction");
        let copy = doc
            .new_from_template(template, Some("Construction"))
            .unwrap();
        let made = doc.layout(copy).unwrap();
        assert_eq!(made.folder(), Some("Construction"));
        assert_eq!(made.number(), Some("A-202"));
    }

    #[test]
    fn a_sheet_that_is_not_a_template_is_refused() {
        let mut doc = Document::default();
        let plain = sheet(&mut doc, "A-100", false);
        assert!(doc.new_from_template(plain, None).is_none());
        assert_eq!(doc.layouts().len(), 1);
    }
}
