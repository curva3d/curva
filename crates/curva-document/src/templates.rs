//! Sheet templates (spec `layouts-and-views-panels.md` §3 and §5, step 4): a sheet marked as a
//! template can be copied into a new sheet. The copy is named after the template, not numbered as
//! the template is, and its drawing title is its own name. Its revision table is its own, with
//! no revision rows copied, and its `Revision` text is cleared. Its number comes from the series
//! of the folder it goes in, as any new sheet's does.

use crate::Document;
use crate::Shape;
use crate::annotation::Annotation;
use crate::layouts::Layout;
use crate::sheet::TableKind;

/// The layout user text that marks a sheet as a template.
pub const TEMPLATE: &str = "Template";

/// The layout user text holding the revision text of a sheet.
const REVISION: &str = "Revision";
/// The layout user text holding the drawing title of a sheet.
const TITLE: &str = "Title";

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

    /// The sheets marked as templates, in the order the sheets are listed.
    #[must_use]
    pub fn templates(&self) -> Vec<&Layout> {
        self.state
            .layouts
            .iter()
            .filter(|l| l.is_template())
            .collect()
    }

    /// The first of `base`, `base 2`, `base 3` and so on that no sheet is named.
    #[must_use]
    pub fn unused_layout_name(&self, base: &str) -> String {
        (1_usize..)
            .map(|n| match n {
                1 => base.to_owned(),
                n => format!("{base} {n}"),
            })
            .find(|candidate| !self.state.layouts.iter().any(|l| l.name == *candidate))
            .unwrap_or_default()
    }

    /// Makes a new sheet from template `template`, placed in `folder` (or in none), and returns
    /// its id. It is named as the template is, or the next free name of it; its drawing title is
    /// that name; its revision text is cleared and it has no revision rows. Its revision table is
    /// its own. Its number comes from the folder's series, when it has one. None when `template`
    /// is not a template.
    pub fn new_from_template(&mut self, template: u64, folder: Option<&str>) -> Option<u64> {
        let source = self.layout(template)?;
        if !source.is_template() {
            return None;
        }
        let base = source.name.clone();
        let name = self.unused_layout_name(&base);
        let copy = self.copy_layout(template, name.clone())?;
        // A copy of a template is a sheet, not a template too.
        self.set_template(copy, false);
        self.place_layout(copy, folder, None);
        self.number_new_sheet(copy);
        self.set_layout_text(copy, TITLE, &name);
        self.set_layout_text(copy, REVISION, "");
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == copy) {
            layout.revisions.clear();
        }
        self.point_revision_tables(template, copy);
        Some(copy)
    }

    /// Points the revision tables on sheet `to` that listed the revisions of `from` at `to`, so
    /// the copy's revision table is its own.
    fn point_revision_tables(&mut self, from: u64, to: u64) {
        for object in self.state.objects.iter_mut() {
            if object.space != Some(to) {
                continue;
            }
            let lists_from = matches!(
                &object.shape,
                Shape::Annotation(Annotation::Table(table))
                    if table.kind == TableKind::Revisions(from)
            );
            if lists_from {
                if let Shape::Annotation(Annotation::Table(table)) =
                    &mut std::sync::Arc::make_mut(object).shape
                {
                    table.kind = TableKind::Revisions(to);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotation::{Text, TextAlign};
    use crate::layout_folders::FolderSeries;
    use crate::layouts::PaperUnit;
    use crate::sheet::{Revision, Table};

    /// A template with a revision table of its own and one revision row, in `Construction`.
    fn template_in_a_series(doc: &mut Document) -> u64 {
        let template =
            doc.add_layout_sized("Plan".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
        doc.set_template(template, true);
        doc.set_layout_text(template, REVISION, "B");
        doc.state
            .layouts
            .iter_mut()
            .find(|l| l.id == template)
            .unwrap()
            .revisions
            .push(Revision {
                mark: "A".to_owned(),
                date: "2026-12-01".to_owned(),
                description: "Issued".to_owned(),
                by: "LB".to_owned(),
            });
        let style = doc.current_annotation_style();
        let at = Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: String::new(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: TextAlign::Left,
            style,
        };
        doc.set_space(Some(template));
        doc.add_annotation(Annotation::Table(Table {
            at,
            kind: TableKind::Revisions(template),
            headings: vec!["No.".to_owned()],
            title: None,
            unnamed: None,
            width: None,
        }));
        doc.set_space(None);
        doc.add_layout_folder("Construction");
        doc.place_layout(template, Some("Construction"), None);
        let series = FolderSeries {
            prefix: "A-".to_owned(),
            first: 101,
            digits: 3,
        };
        assert!(doc.set_folder_series("Construction", Some(series)));
        template
    }

    /// The kinds of the tables placed on sheet `sheet`.
    fn tables_on(doc: &Document, sheet: u64) -> Vec<TableKind> {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.space == Some(sheet))
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Table(table)) => Some(table.kind),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn six_sheets_from_a_template_are_numbered_named_and_each_has_its_own_revision_table() {
        let mut doc = Document::default();
        let template = template_in_a_series(&mut doc);
        let sheets: Vec<u64> = (0..6)
            .map(|_| {
                doc.new_from_template(template, Some("Construction"))
                    .unwrap()
            })
            .collect();
        let numbers: Vec<&str> = sheets
            .iter()
            .map(|id| doc.layout(*id).unwrap().number().unwrap())
            .collect();
        assert_eq!(
            numbers,
            ["A-101", "A-102", "A-103", "A-104", "A-105", "A-106"]
        );
        let names: Vec<&str> = sheets
            .iter()
            .map(|id| doc.layout(*id).unwrap().name.as_str())
            .collect();
        assert_eq!(
            names,
            ["Plan 2", "Plan 3", "Plan 4", "Plan 5", "Plan 6", "Plan 7"]
        );
        for &sheet in &sheets {
            let layout = doc.layout(sheet).unwrap();
            assert_eq!(
                layout.user_text.get(TITLE).map(String::as_str),
                Some(layout.name.as_str())
            );
            assert_eq!(
                layout.user_text.get(REVISION),
                None,
                "the revision text is cleared"
            );
            assert!(layout.revisions.is_empty(), "no revision rows are copied");
            assert!(!layout.is_template(), "a copy is not a template");
            assert_eq!(layout.folder(), Some("Construction"));
            assert_eq!(tables_on(&doc, sheet), [TableKind::Revisions(sheet)]);
        }
        assert_eq!(tables_on(&doc, template), [TableKind::Revisions(template)]);
        assert_eq!(doc.layout(template).unwrap().revisions.len(), 1);
        assert_eq!(
            doc.layout(template)
                .unwrap()
                .user_text
                .get(REVISION)
                .map(String::as_str),
            Some("B")
        );
        assert_eq!(
            doc.layout(template).unwrap().number(),
            None,
            "the template keeps its own number"
        );
    }

    #[test]
    fn only_a_template_makes_a_sheet_from_it() {
        let mut doc = Document::default();
        let plan = doc.add_layout_sized("Plan".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
        assert_eq!(doc.new_from_template(plan, None), None);
        assert_eq!(doc.layouts().len(), 1);
        assert!(doc.templates().is_empty());
    }
}
