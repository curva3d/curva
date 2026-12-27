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
        view_sheet_in(&self.state, view)
    }

    /// The sheet number a mark shows below its letter for this view (the section line, and the callout and interior
    /// elevation marks, which call this): `None` if the view is on no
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
        section_sheet_number_in(&self.state, line)
    }
}

/// The sheet a saved view is shown on, read from the state alone (the plan page has only the state): the first
/// sheet in order with a detail showing it, and that detail's number there.
#[must_use]
pub fn view_sheet_in(state: &crate::State, view: u64) -> Option<ViewSheet> {
    state.layouts.iter().find_map(|layout| {
        layout
            .details
            .iter()
            .position(|detail| {
                state.object(detail.frame).is_some()
                    && state.detail_views.get(&detail.frame) == Some(&view)
            })
            .map(|index| ViewSheet {
                layout: layout.id,
                detail: index + 1,
                sheet_number: layout.number().map(str::to_owned),
            })
    })
}

/// The sheet number shown below a section line's letter, read from the state alone.
#[must_use]
pub fn section_sheet_number_in(state: &crate::State, line: u64) -> Option<String> {
    let object = state.objects.iter().find(|o| o.id == line)?;
    let view: u64 = object.user_text.get(SECTION_VIEW_KEY)?.parse().ok()?;
    view_sheet_in(state, view)?.sheet_number
}

/// The user-text key on a section line for its reference, such as S1 (the same key the section line command
/// writes).
pub const SECTION_REFERENCE_KEY: &str = "curva.va.section.reference";

/// How many times larger on paper a callout's detail is than the view it is drawn on.
pub const CALLOUT_FACTOR: f64 = 5.0;

/// The scale a callout's saved view takes: `CALLOUT_FACTOR` times its parent's paper length per model length
/// (1:50 becomes 1:10). A parent with no scale (a perspective view, or none saved) gives none, so the callout
/// takes its own default.
#[must_use]
pub fn callout_scale(parent: Option<f64>) -> Option<f64> {
    parent.map(|scale| scale * CALLOUT_FACTOR)
}

/// The diameter of a section mark's circle on paper, in millimetres.
pub const MARK_DIAMETER_MM: f64 = 10.0;
/// The height of a section mark's letter and sheet number on paper, in millimetres.
pub const MARK_TEXT_MM: f64 = 2.5;

/// One end of a section mark, in model millimetres: a circle split by a horizontal line, the letter above the
/// line and the sheet number below it (`None` while the view is on no numbered sheet). Made at the drawing's scale,
/// so the paper size is the same at any scale.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkEnd {
    /// The centre of the circle, at the end of the section line.
    pub centre: [f64; 3],
    /// The radius of the circle.
    pub radius: f64,
    /// The letter, such as S1.
    pub letter: String,
    /// Where the letter's bottom left is.
    pub letter_at: [f64; 3],
    /// The sheet number shown below the line, if any.
    pub sheet_number: Option<String>,
    /// Where the sheet number's bottom left is.
    pub number_at: [f64; 3],
    /// The height of the text.
    pub text_height: f64,
}

impl Document {
    /// The two ends of a section line's mark at `scale` (paper millimetres per model millimetre, 1:50 is 0.02),
    /// or `None` if the object is not a line with two ends. The sheet number is read from the sheets now, so a
    /// mark made before a renumbering is not the one made after it.
    #[must_use]
    pub fn section_mark_ends(&self, line: u64, letter: &str, scale: f64) -> Option<[MarkEnd; 2]> {
        if scale <= 0.0 {
            return None;
        }
        let object = self.state.object(line)?;
        let curve = object.curve()?;
        let ends = curve.divided(1).ok()?;
        let [start, end] = [ends.first()?, ends.last()?];
        let radius = MARK_DIAMETER_MM / 2.0 / scale;
        let text = MARK_TEXT_MM / scale;
        let sheet_number = self.section_sheet_number(line);
        let make = |c: &[f64; 3]| MarkEnd {
            centre: *c,
            radius,
            letter: letter.to_owned(),
            letter_at: [c[0] - text / 2.0, c[1] + radius * 0.2, c[2]],
            sheet_number: sheet_number.clone(),
            number_at: [c[0] - text / 2.0, c[1] - radius * 0.2 - text, c[2]],
            text_height: text,
        };
        Some([make(start), make(end)])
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

#[cfg(test)]
mod callout_scale_tests {
    use super::*;
    use crate::Shape;
    use crate::layouts::paper_size;
    use curva_kernel::Curve;

    #[test]
    fn a_callout_is_five_times_its_parents_scale_and_none_stays_none() {
        assert_eq!(callout_scale(Some(0.02)), Some(0.1));
        assert_eq!(callout_scale(None), None);
    }

    #[test]
    fn a_callout_view_placed_on_a_sheet_keeps_its_scale() {
        let mut doc = Document::default();
        let parent = Some(0.02);
        doc.save_view(crate::SavedView {
            id: 0,
            name: "Detail 1".to_owned(),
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
            scale: callout_scale(parent),
            look: None,
            display: None,
        });
        let v = doc.saved_view("Detail 1").unwrap().id;
        let sheet = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_space(None);
        doc.place_view_on_layout(v, sheet, frame).unwrap();
        let detail = &doc.layout(sheet).unwrap().details[0];
        assert_eq!(detail.scale, Some(0.1));
    }
}

#[cfg(test)]
mod detail_move_tests {
    use super::*;
    use crate::Shape;
    use crate::layouts::paper_size;
    use curva_kernel::Curve;

    fn frame(doc: &mut Document, layout: u64) -> u64 {
        doc.set_space(Some(layout));
        let id = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_space(None);
        id
    }

    fn view(doc: &mut Document) -> u64 {
        doc.save_view(crate::SavedView {
            id: 0,
            name: "Plan".to_owned(),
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
        doc.saved_view("Plan").unwrap().id
    }

    #[test]
    fn a_detail_moved_to_another_sheet_moves_the_mark_and_deleting_its_frame_removes_it() {
        let mut doc = Document::default();
        let v = view(&mut doc);
        let a = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        let b = doc.add_layout("B".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_layout_text(a, "Number", "A-101");
        doc.set_layout_text(b, "Number", "A-102");
        let f1 = frame(&mut doc, a);
        doc.place_view_on_layout(v, a, f1).unwrap();
        let f2 = frame(&mut doc, b);
        assert!(doc.carry_detail(f1, f2));
        doc.remove(&[f1]);
        assert_eq!(doc.view_sheet(v).map(|s| s.layout), Some(b));
        assert_eq!(doc.mark_sheet_number(v).as_deref(), Some("A-102"));
        doc.remove(&[f2]);
        assert_eq!(doc.view_sheet(v), None);
    }
}

#[cfg(test)]
mod section_mark_tests {
    use super::*;
    use crate::Shape;
    use crate::layouts::paper_size;
    use curva_kernel::Curve;

    fn section(doc: &mut Document) -> u64 {
        doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [10_000.0, 0.0, 0.0]).unwrap(),
        ))
    }

    fn view(doc: &mut Document) -> u64 {
        doc.save_view(crate::SavedView {
            id: 0,
            name: "Section S1".to_owned(),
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
        doc.saved_view("Section S1").unwrap().id
    }

    #[test]
    fn the_circles_are_ten_millimetres_across_on_paper_at_any_scale() {
        let mut doc = Document::default();
        let line = section(&mut doc);
        let at_fifty = doc.section_mark_ends(line, "S1", 0.02).unwrap();
        let at_hundred = doc.section_mark_ends(line, "S1", 0.01).unwrap();
        assert!(
            (at_fifty[0].radius * 0.02 - 5.0).abs() < 1e-9,
            "5 mm radius on paper"
        );
        assert!((at_hundred[0].radius * 0.01 - 5.0).abs() < 1e-9);
        assert_eq!(at_fifty[0].centre, [0.0, 0.0, 0.0]);
        assert_eq!(at_fifty[1].centre, [10_000.0, 0.0, 0.0]);
        assert!((at_fifty[0].text_height * 0.02 - MARK_TEXT_MM).abs() < 1e-9);
    }

    #[test]
    fn the_letter_is_above_the_line_and_the_sheet_number_below_it() {
        let mut doc = Document::default();
        let line = section(&mut doc);
        let ends = doc.section_mark_ends(line, "S1", 0.02).unwrap();
        assert!(ends[0].letter_at[1] > ends[0].centre[1]);
        assert!(ends[0].number_at[1] + ends[0].text_height < ends[0].centre[1]);
        assert_eq!(ends[0].letter, "S1");
        assert_eq!(
            ends[0].sheet_number, None,
            "no sheet yet: the lower half is empty"
        );
    }

    #[test]
    fn drawing_again_after_renumbering_shows_the_new_number() {
        let mut doc = Document::default();
        let v = view(&mut doc);
        let line = section(&mut doc);
        doc.set_section_view(line, Some(v));
        let sheet = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_layout_text(sheet, "Number", "A-301");
        doc.set_space(Some(sheet));
        let frame = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_space(None);
        doc.place_view_on_layout(v, sheet, frame).unwrap();
        let first = doc.section_mark_ends(line, "S1", 0.02).unwrap();
        assert_eq!(first[0].sheet_number.as_deref(), Some("A-301"));
        doc.set_layout_text(sheet, "Number", "A-302");
        let second = doc.section_mark_ends(line, "S1", 0.02).unwrap();
        assert_eq!(second[0].sheet_number.as_deref(), Some("A-302"));
        assert_ne!(
            first, second,
            "a page drawn before the renumbering is out of date"
        );
    }
}
