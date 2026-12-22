//! Title block templates (spec `layouts-and-views-panels.md` §3 and §5 step 4, as the coordinator
//! settled them): a template is a layout marked as one. A template is never numbered, never
//! printed or exported with "all layouts", and never in the sheet list. Curva's standard templates
//! are the ISO A-series, A0 to A4, in both orientations, with ISO 5457 margins; they are generated,
//! not stored.

use super::Document;
use super::layouts::{Layout, paper_size};

/// The user text key that marks a layout as a template.
pub const TEMPLATE: &str = "Template";

/// The user text key that holds a sheet's margins in millimetres: left, top, right, bottom.
pub const MARGINS: &str = "Margins";

/// The margins ISO 5457 gives a sheet, in millimetres: 20 on the left, 10 on the other sides.
pub const ISO_MARGINS_MM: [f64; 4] = [20.0, 10.0, 10.0, 10.0];

/// A standard template: a paper size, an orientation and its margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandardTemplate {
    /// The paper's name, such as "A3".
    pub paper: &'static str,
    /// Whether the sheet is landscape.
    pub landscape: bool,
    /// The margins, in millimetres: left, top, right, bottom.
    pub margins_mm: [f64; 4],
}

/// Curva's standard templates: each ISO A-size, portrait then landscape.
#[must_use]
pub fn standard_templates() -> Vec<StandardTemplate> {
    ["A0", "A1", "A2", "A3", "A4"]
        .into_iter()
        .flat_map(|paper| {
            [false, true]
                .into_iter()
                .map(move |landscape| StandardTemplate {
                    paper,
                    landscape,
                    margins_mm: ISO_MARGINS_MM,
                })
        })
        .collect()
}

impl Layout {
    /// Whether this layout is a template.
    #[must_use]
    pub fn is_template(&self) -> bool {
        self.user_text.contains_key(TEMPLATE)
    }
}

impl Document {
    /// Marks a layout as a template or takes the mark away. A template loses its number, since it
    /// is never numbered. False when there is no layout with that id.
    pub fn set_template(&mut self, layout: u64, on: bool) -> bool {
        let Some(found) = self.state.layouts.iter_mut().find(|l| l.id == layout) else {
            return false;
        };
        if on {
            found
                .user_text
                .insert(TEMPLATE.to_owned(), "yes".to_owned());
            found.user_text.remove(crate::layout_folders::NUMBER);
        } else {
            found.user_text.remove(TEMPLATE);
        }
        true
    }

    /// The templates, in the layouts' order.
    #[must_use]
    pub fn templates(&self) -> Vec<&Layout> {
        self.state
            .layouts
            .iter()
            .filter(|l| l.is_template())
            .collect()
    }

    /// The sheets: every layout that is not a template, in the layouts' order. The sheet list, the
    /// print of all layouts and the export use these.
    #[must_use]
    pub fn sheets(&self) -> Vec<&Layout> {
        self.state
            .layouts
            .iter()
            .filter(|l| !l.is_template())
            .collect()
    }

    /// A new sheet from a template layout: its title block and annotation, no details, and no
    /// template mark or number. Returns its id, or `None` when the template is not a template.
    pub fn new_layout_from_template(&mut self, template: u64, name: String) -> Option<u64> {
        if !self.layout(template)?.is_template() {
            return None;
        }
        let sheet = self.duplicate_sheet(template, name)?;
        if let Some(found) = self.state.layouts.iter_mut().find(|l| l.id == sheet) {
            found.user_text.remove(TEMPLATE);
        }
        Some(sheet)
    }

    /// A new sheet from one of Curva's standard templates: an empty sheet of its paper and
    /// orientation. None when the paper is not a standard one.
    pub fn new_layout_from_standard(
        &mut self,
        template: StandardTemplate,
        name: String,
    ) -> Option<u64> {
        let paper = paper_size(template.paper)?;
        let sheet = self.add_layout(name, paper, template.landscape);
        let [left, top, right, bottom] = template.margins_mm;
        if let Some(found) = self.state.layouts.iter_mut().find(|l| l.id == sheet) {
            found
                .user_text
                .insert(MARGINS.to_owned(), format!("{left} {top} {right} {bottom}"));
        }
        Some(sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title_block(doc: &mut Document) -> u64 {
        let id = doc.add_layout("Title".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_sheet_number(id, "A-000").ok();
        id
    }

    #[test]
    fn a_template_is_never_a_sheet_and_loses_its_number() {
        let mut doc = Document::default();
        let sheet = title_block(&mut doc);
        assert!(doc.set_template(sheet, true));
        assert_eq!(doc.templates().len(), 1);
        assert!(doc.sheets().is_empty());
        assert_eq!(
            doc.sheet_number(sheet),
            None,
            "a template is never numbered"
        );
    }

    #[test]
    fn a_new_sheet_from_a_template_has_no_template_mark_and_no_details() {
        let mut doc = Document::default();
        let template = title_block(&mut doc);
        doc.set_template(template, true);
        let sheet = doc
            .new_layout_from_template(template, "Plan".to_owned())
            .unwrap();
        assert!(!doc.layout(sheet).unwrap().is_template());
        assert!(doc.layout(sheet).unwrap().details.is_empty());
        assert_eq!(doc.sheets().len(), 1);
        assert!(
            doc.new_layout_from_template(sheet, "Other".to_owned())
                .is_none()
        );
    }

    #[test]
    fn the_standard_templates_are_the_iso_a_sizes_in_both_orientations() {
        let all = standard_templates();
        assert_eq!(all.len(), 10);
        assert_eq!(
            all[0],
            StandardTemplate {
                paper: "A0",
                landscape: false,
                margins_mm: ISO_MARGINS_MM
            }
        );
        let mut doc = Document::default();
        let sheet = doc
            .new_layout_from_standard(all[7], "A3 sheet".to_owned())
            .unwrap();
        assert_eq!(doc.layout(sheet).unwrap().size, [420.0, 297.0]);
        assert_eq!(doc.layout(sheet).unwrap().user_text[MARGINS], "20 10 10 10");
    }
}
