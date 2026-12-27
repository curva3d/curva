//! Where a saved view is on the sheets, for the marks on the plan: a section line's letter above
//! and its sheet number below, and the same sheet number for a callout or an interior elevation.
//! Nothing is stored for the number: it is read from the sheets each time, so it follows
//! renumbering, a detail moved to another sheet and a deleted detail.

use crate::Document;

/// The user-text key on a section line for the saved view its section shows, by id.
pub const SECTION_VIEW_KEY: &str = "curva.va.section.view";

/// Where a saved view is shown: the first sheet, in the sheets' order, with a detail showing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSheet {
    /// The id of the sheet.
    pub layout: u64,
    /// The detail's number on that sheet: 1 for the first detail on it.
    pub detail: usize,
    /// The sheet's number, if it has one.
    pub sheet_number: Option<String>,
}

impl Document {
    /// The sheet a saved view is shown on, if any sheet has a detail showing it.
    #[must_use]
    pub fn view_sheet(&self, view: u64) -> Option<ViewSheet> {
        self.state.layouts.iter().find_map(|layout| {
            layout
                .details
                .iter()
                .position(|detail| self.state.detail_views.get(&detail.frame) == Some(&view))
                .map(|index| ViewSheet {
                    layout: layout.id,
                    detail: index + 1,
                    sheet_number: layout.number().map(str::to_owned),
                })
        })
    }

    /// The sheet number a mark shows below its letter for this view: `None` if the view is on no
    /// sheet, or its sheet has no number yet.
    #[must_use]
    pub fn mark_sheet_number(&self, view: u64) -> Option<String> {
        self.view_sheet(view)?.sheet_number
    }

    /// Links a section line to the saved view its section shows (`None` clears the link).
    pub fn set_section_view(&mut self, line: u64, view: Option<u64>) {
        let value = view.map(|id| id.to_string()).unwrap_or_default();
        self.set_user_text(&[line], SECTION_VIEW_KEY, &value);
    }

    /// The sheet number shown below a section line's letter, read from the sheet its view is on.
    #[must_use]
    pub fn section_sheet_number(&self, line: u64) -> Option<String> {
        let object = self.state.objects.iter().find(|o| o.id == line)?;
        let view: u64 = object.user_text.get(SECTION_VIEW_KEY)?.parse().ok()?;
        self.mark_sheet_number(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shape;
    use crate::layouts::paper_size;
    use crate::sheet_placement::PlaceError;
    use curva_kernel::Curve;

    fn sheet(doc: &mut Document, name: &str) -> u64 {
        doc.add_layout(name.to_owned(), paper_size("A3").unwrap(), true)
    }

    fn frame_on(doc: &mut Document, layout: u64) -> u64 {
        doc.set_space(Some(layout));
        let line = Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap();
        let id = doc.add_shape(Shape::Curve(line));
        doc.set_space(None);
        id
    }

    fn view(doc: &mut Document, name: &str) -> u64 {
        doc.save_view(crate::SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.02),
            look: None,
            display: None,
        });
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn a_view_on_no_sheet_has_no_sheet_number() {
        let mut doc = Document::default();
        let v = view(&mut doc, "Plan");
        assert_eq!(doc.view_sheet(v), None);
        assert_eq!(doc.mark_sheet_number(v), None);
    }

    #[test]
    fn the_first_sheet_with_the_view_gives_its_number_and_the_detail_number_there() {
        let mut doc = Document::default();
        let v = view(&mut doc, "Plan");
        let other = view(&mut doc, "Section");
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        doc.set_layout_text(a, crate::layout_folders::NUMBER, "A-101");
        doc.set_layout_text(b, crate::layout_folders::NUMBER, "A-102");
        let f1 = frame_on(&mut doc, a);
        let f2 = frame_on(&mut doc, a);
        let f3 = frame_on(&mut doc, b);
        doc.place_view_on_layout(other, a, f1).unwrap();
        doc.place_view_on_layout(v, a, f2).unwrap();
        doc.place_view_on_layout(v, b, f3).unwrap();
        let shown = doc.view_sheet(v).unwrap();
        assert_eq!(shown.layout, a);
        assert_eq!(shown.detail, 2, "second detail on the first sheet");
        assert_eq!(doc.mark_sheet_number(v).as_deref(), Some("A-101"));
    }

    #[test]
    fn renumbering_the_sheet_changes_the_mark_and_undo_puts_it_back() {
        let mut doc = Document::default();
        let v = view(&mut doc, "Plan");
        let a = sheet(&mut doc, "A");
        doc.set_layout_text(a, crate::layout_folders::NUMBER, "A-101");
        let f = frame_on(&mut doc, a);
        let before = doc.state().clone();
        doc.place_view_on_layout(v, a, f).unwrap();
        doc.record_change(before);
        doc.set_layout_text(a, crate::layout_folders::NUMBER, "A-201");
        assert_eq!(doc.mark_sheet_number(v).as_deref(), Some("A-201"));
        assert!(doc.undo());
        assert_eq!(doc.mark_sheet_number(v).as_deref(), Some("A-101"));
    }

    #[test]
    fn deleting_the_sheet_leaves_the_view_on_no_sheet() {
        let mut doc = Document::default();
        let v = view(&mut doc, "Plan");
        let a = sheet(&mut doc, "A");
        let f = frame_on(&mut doc, a);
        doc.place_view_on_layout(v, a, f).unwrap();
        doc.delete_layout(a);
        assert_eq!(doc.view_sheet(v), None);
    }

    #[test]
    fn a_section_line_shows_the_sheet_of_its_view() {
        let mut doc = Document::default();
        let v = view(&mut doc, "Section S1");
        let a = sheet(&mut doc, "A");
        doc.set_layout_text(a, crate::layout_folders::NUMBER, "A-301");
        let f = frame_on(&mut doc, a);
        doc.place_view_on_layout(v, a, f).unwrap();
        let line = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap(),
        ));
        assert_eq!(doc.section_sheet_number(line), None);
        doc.set_section_view(line, Some(v));
        assert_eq!(doc.section_sheet_number(line).as_deref(), Some("A-301"));
        doc.set_section_view(line, None);
        assert_eq!(doc.section_sheet_number(line), None);
    }

    #[test]
    fn a_view_on_a_frame_that_is_not_on_the_sheet_is_refused() {
        let mut doc = Document::default();
        let v = view(&mut doc, "Plan");
        let a = sheet(&mut doc, "A");
        let stray = frame_on(&mut doc, a);
        doc.set_space(None);
        assert!(matches!(
            doc.place_view_on_layout(v, a, stray + 1000),
            Err(PlaceError::NoFrame)
        ));
    }
}
