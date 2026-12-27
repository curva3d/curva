//! A detail reference: the mark on a sheet that says where an enlarged detail is. A circle of the
//! section mark's size, with a line across it, the detail's number above the line and its sheet's
//! name below. It is plain curves and text, the same kind as a section mark, and the detail it
//! points to is kept in its user text. The number and the sheet are read from the document each
//! time, so a detail that is gone reads `-` and nothing breaks.

use crate::State;
use crate::annotation::{Annotation, Text, TextAlign};
use crate::section_line::{CIRCLE_MM, TEXT_MM, mark_unit};
use crate::shape::{AnnotationDrawing, annotation_drawing};
use curva_kernel::{Curve, Point};

/// The user-text key on a detail reference: the frame of the detail it points to, as a number.
pub const TARGET_KEY: &str = "curva.va.detailref.frame";

/// What a detail reference shows: the number of its detail on that detail's sheet, and the sheet's
/// name. Both read `-` when the detail is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// The detail's place on its sheet, counting from 1.
    pub number: String,
    /// The name of the sheet the detail is on.
    pub sheet: String,
}

/// The number and the sheet of the detail with this frame, or `-` for both when no detail has it.
#[must_use]
pub fn reference_of(state: &State, frame: u64) -> Reference {
    for layout in &state.layouts {
        if let Some(index) = layout.details.iter().position(|d| d.frame == frame) {
            return Reference {
                number: (index + 1).to_string(),
                sheet: layout.name.clone(),
            };
        }
    }
    Reference {
        number: "-".to_owned(),
        sheet: "-".to_owned(),
    }
}

/// The frame of the detail a reference object points to, from its user text.
#[must_use]
pub fn target_of(state: &State, object: u64) -> Option<u64> {
    state
        .objects
        .iter()
        .find(|o| o.id == object)?
        .user_text
        .get(TARGET_KEY)?
        .parse()
        .ok()
}

/// The drawing of a detail reference centred at `centre`: the circle, the line across it, and the
/// two texts. In the model it is sized by the model's unit, as the section mark is.
#[must_use]
pub fn reference_drawing(
    reference: &Reference,
    centre: Point,
    state: &State,
    space: Option<u64>,
) -> AnnotationDrawing {
    let mut drawing = AnnotationDrawing::default();
    let u = mark_unit(state, space);
    let radius = CIRCLE_MM * u / 2.0;
    if let Ok(circle) = Curve::circle(centre, radius) {
        drawing.lines.push(circle);
    }
    let left = [centre[0] - radius, centre[1], centre[2]];
    let right = [centre[0] + radius, centre[1], centre[2]];
    if let Ok(across) = Curve::line(left, right) {
        drawing.lines.push(across);
    }
    let height = TEXT_MM * u;
    // The number sits on the line, the sheet's name under the circle.
    for (content, baseline) in [
        (&reference.number, centre[1] + height * 0.15),
        (&reference.sheet, centre[1] - radius - height * 1.2),
    ] {
        let text = Text {
            content: content.clone(),
            origin: [centre[0], baseline, centre[2]],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height,
            font: None,
            align: TextAlign::Centre,
            style: 0,
        };
        let words = annotation_drawing(&Annotation::Text(text), state, space);
        drawing.lines.extend(words.lines);
        drawing.fills.extend(words.fills);
    }
    drawing
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use crate::layouts::{Detail, paper_size};

    fn detail(frame: u64) -> Detail {
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(1.0 / 20.0),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    #[test]
    fn the_number_is_the_detail_s_place_on_its_sheet_and_the_sheet_is_named() {
        let mut doc = Document::default();
        let plan = doc.add_layout("A-101".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(plan, detail(7));
        doc.add_detail(plan, detail(8));
        let reference = reference_of(doc.state(), 8);
        assert_eq!(reference.number, "2");
        assert_eq!(reference.sheet, "A-101");
    }

    #[test]
    fn a_detail_that_is_gone_reads_a_dash() {
        let doc = Document::default();
        let reference = reference_of(doc.state(), 99);
        assert_eq!(reference.number, "-");
        assert_eq!(reference.sheet, "-");
    }

    #[test]
    fn the_target_is_read_from_the_reference_s_user_text() {
        let mut doc = Document::default();
        let mark = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.set_user_text(&[mark], TARGET_KEY, "7");
        assert_eq!(target_of(doc.state(), mark), Some(7));
        assert_eq!(target_of(doc.state(), 999), None);
    }

    #[test]
    fn a_reference_draws_its_circle_and_line_and_both_texts() {
        let doc = Document::default();
        let reference = Reference {
            number: "2".to_owned(),
            sheet: "A-101".to_owned(),
        };
        let drawing = reference_drawing(&reference, [0.0; 3], doc.state(), None);
        let circles = drawing
            .lines
            .iter()
            .filter(|c| c.is_closed().unwrap_or(false))
            .count();
        assert!(circles >= 1, "the circle is drawn");
        assert!(
            drawing.lines.len() > 2,
            "the line across and the texts are drawn too"
        );
    }
}
