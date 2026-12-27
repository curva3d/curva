//! Sheet templates (spec `layouts-and-views-panels.md` §3 and §5, step 4): a sheet marked as a template is offered by
//! New from template. The new sheet is a duplicate of it, with no details and no revisions, numbered in the series of
//! the folder it goes in. Its drawing title is its own name, and its title block fills itself from the project's details
//! (the document texts) as any title block does.

use crate::Document;
use crate::Shape;
use crate::annotation::Annotation;
use crate::layout_folders::NUMBER;
use crate::layouts::Layout;
use crate::sheet::TableKind;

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

    /// Sets the drawing margins of layout `id`: left, top, right and bottom, in millimetres. False when there is no such layout.
    pub fn set_layout_margins(&mut self, id: u64, margins: [f64; 4]) -> bool {
        let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        layout.margins = margins;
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
        // A folder with its own series takes the lowest number of that series no sheet has yet.
        if let Some(series) = folder.and_then(|name| self.folder_series(name)) {
            return (series.first..)
                .map(|number| series.number(number))
                .find(|candidate| !self.is_taken(candidate));
        }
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
    pub(crate) fn is_taken(&self, number: &str) -> bool {
        self.state
            .layouts
            .iter()
            .any(|l| l.number() == Some(number))
    }

    /// A new sheet made from template `template`: a duplicate with no details, named after it, not itself a template, in
    /// `folder` (None: unfiled) and numbered by that folder's series. None when `template` is not a template.
    pub fn new_from_template(&mut self, template: u64, folder: Option<&str>) -> Option<u64> {
        let source = self.layout(template)?;
        let margins = source.margins;
        if !source.is_template() {
            return None;
        }
        let name = self.unused_layout_name(&source.name);
        let copy = self.duplicate_layout(template, name.clone())?;
        self.set_template(copy, false);
        // The sheet keeps the margins the template had when it was made, whatever the template becomes later.
        self.set_layout_margins(copy, margins);
        // The sheet is its own: its drawing title is its name, and it starts with no revisions, so
        // its title block does not show the template's.
        self.set_layout_text(copy, "Title", &name);
        self.set_layout_text(copy, "Revision", "");
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == copy) {
            layout.revisions.clear();
        }
        self.place_new_sheet(copy, folder);
        Some(copy)
    }

    /// Makes the revision tables on sheet `to` list `to` rather than `from`, which a copy of `from` keeps listing.
    pub(crate) fn point_revision_tables(&mut self, from: u64, to: u64) {
        for object in &mut self.state.objects {
            if object.space != Some(to) {
                continue;
            }
            let lists_from = matches!(
                &object.shape,
                Shape::Annotation(Annotation::Table(table)) if table.kind == TableKind::Revisions(from)
            );
            if lists_from
                && let Shape::Annotation(Annotation::Table(table)) =
                    &mut std::sync::Arc::make_mut(object).shape
            {
                table.kind = TableKind::Revisions(to);
            }
        }
    }

    /// Puts the new sheet `id` in `folder` (None: unfiled) and gives it the next number of that folder's series. A folder
    /// with no series leaves it unnumbered.
    pub fn place_new_sheet(&mut self, id: u64, folder: Option<&str>) {
        self.set_layout_text(id, crate::layout_folders::FOLDER, folder.unwrap_or(""));
        let number = self.next_number_in_folder(folder);
        self.set_layout_text(id, NUMBER, number.as_deref().unwrap_or(""));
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
    use crate::Shape;
    use crate::annotation::{Annotation, Text, TextAlign};
    use crate::fields::{FieldContext, resolve};
    use crate::layout_folders::NUMBER;
    use crate::layouts::PAPER_SIZES;
    use crate::sheet::{Revision, Table, TableKind, table_rows};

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

    #[test]
    fn a_sheet_from_a_template_keeps_the_margins_the_template_had() {
        let mut doc = Document::default();
        let template = sheet(&mut doc, "A-100", true);
        let margins = [10.0, 12.0, 10.0, 20.0];
        assert!(doc.set_layout_margins(template, margins));
        let copy = doc.new_from_template(template, None).unwrap();
        assert!(doc.set_layout_margins(template, [0.0; 4]));
        assert_eq!(doc.layout(copy).unwrap().margins, margins);
        assert_eq!(doc.layout(template).unwrap().margins, [0.0; 4]);
        assert!(!doc.set_layout_margins(999, margins));
    }

    /// A title block text on sheet `sheet` that shows `content`, with its fields worked out when read.
    fn cell(doc: &mut Document, sheet: u64, content: &str) {
        doc.set_space(Some(sheet));
        let style = doc.current_annotation_style();
        doc.add_annotation(Annotation::Text(Text {
            content: content.to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: TextAlign::Left,
            style,
        }));
    }

    #[test]
    fn six_sheets_from_a_template_are_numbered_named_and_filled_from_the_project() {
        let mut doc = Document::default();
        doc.set_document_text("Project", "Harbour Library");
        doc.set_document_text("ProjectNumber", "24-017");
        doc.set_document_text("DrawnBy", "LV");
        doc.set_document_text("CheckedBy", "JS");
        let template = sheet(&mut doc, "A-100", true);
        doc.set_layout_text(template, "Title", "Template drawing");
        doc.add_revision(
            template,
            Revision {
                mark: "A".to_owned(),
                date: "2026-12-01".to_owned(),
                description: "Issued".to_owned(),
                by: "LV".to_owned(),
            },
        );
        // The template's title block: the project's details, the sheet's title, number and revision.
        for content in [
            "%<DocumentText(\"Project\")>%",
            "%<DocumentText(\"ProjectNumber\")>%",
            "%<DocumentText(\"DrawnBy\")>%",
            "%<DocumentText(\"CheckedBy\")>%",
            "%<LayoutUserText(\"Title\")>%",
            "%<LayoutUserText(\"Number\")>%",
        ] {
            cell(&mut doc, template, content);
        }
        doc.set_space(Some(template));
        let at = Text {
            content: String::new(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: TextAlign::Left,
            style: doc.current_annotation_style(),
        };
        doc.add_annotation(Annotation::Table(Table {
            at,
            kind: TableKind::Revisions(template),
            headings: Vec::new(),
            title: None,
            unnamed: None,
            width: None,
        }));

        let made: Vec<u64> = (0..6)
            .map(|_| doc.new_from_template(template, None).unwrap())
            .collect();
        let names = ["Plan 2", "Plan 3", "Plan 4", "Plan 5", "Plan 6", "Plan 7"];
        let numbers = ["A-101", "A-102", "A-103", "A-104", "A-105", "A-106"];
        for (index, id) in made.iter().enumerate() {
            let layout = doc.layout(*id).unwrap();
            assert_eq!(layout.name, names[index]);
            assert_eq!(layout.number(), Some(numbers[index]));
            assert!(!layout.is_template());
            assert_eq!(
                layout.user_text.get("Title").map(String::as_str),
                Some(names[index])
            );
            assert!(!layout.user_text.contains_key("Revision"));
            assert!(layout.revisions.is_empty());
            // Its title block reads the project's details and its own sheet.
            let shown: Vec<String> = doc
                .state()
                .objects
                .iter()
                .filter(|o| o.space == Some(*id))
                .filter_map(|o| match &o.shape {
                    Shape::Annotation(Annotation::Text(t)) => Some(resolve(
                        &t.content,
                        doc.state(),
                        Some(*id),
                        &FieldContext::default(),
                    )),
                    _ => None,
                })
                .collect();
            assert_eq!(
                shown,
                [
                    "Harbour Library",
                    "24-017",
                    "LV",
                    "JS",
                    names[index],
                    numbers[index],
                ]
            );
            // Its revision table lists its own revisions, which are none.
            let rows: Vec<Vec<String>> = doc
                .state()
                .objects
                .iter()
                .filter(|o| o.space == Some(*id))
                .filter_map(|o| match &o.shape {
                    Shape::Annotation(Annotation::Table(table)) => {
                        assert_eq!(table.kind, TableKind::Revisions(*id));
                        Some(table_rows(table, doc.state()))
                    }
                    _ => None,
                })
                .flatten()
                .collect();
            assert!(rows.is_empty(), "{rows:?}");
        }
        // The template keeps its own title, number, mark and revision row.
        let source = doc.layout(template).unwrap();
        assert!(source.is_template());
        assert_eq!(source.number(), Some("A-100"));
        assert_eq!(
            source.user_text.get("Title").map(String::as_str),
            Some("Template drawing")
        );
        assert_eq!(source.revisions.len(), 1);
        let source_rows: Vec<Vec<String>> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.space == Some(template))
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Table(table)) => Some(table_rows(table, doc.state())),
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(
            source_rows,
            [vec![
                "A".to_owned(),
                "2026-12-01".to_owned(),
                "Issued".to_owned(),
                "LV".to_owned(),
            ]]
        );
    }
}
