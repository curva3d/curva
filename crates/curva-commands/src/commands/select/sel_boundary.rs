//! `SelBoundary`: adds the objects inside a closed curve, as the last-used viewport shows them, to
//! the selection, as Rhino 8's does (#851, measured 5 December 2026).
//!
//! - "Select closed curve to use as a selection boundary": only a closed curve can be picked.
//!   With one closed curve selected beforehand, the prompt adds "Press Enter to use the currently
//!   selected curve", and Enter uses it; with anything else selected, Enter ends with the
//!   selection as it was.
//! - `SelectionMode=Window` takes the objects wholly inside the boundary; `Crossing` takes those
//!   inside it or crossing it too, and a surface, solid or mesh whose face holds it in a view
//!   whose faces are drawn lit.
//! - `Precise=Yes` takes what is inside exactly; `No` works on the screen's pixels, where the
//!   boundary's own pixels count as outside.
//! - The boundary ends unselected, and a selection made beforehand is kept.
//!
//! Which objects are inside is worked out as the last-used viewport shows them, so the interface
//! does it: [`ViewRequest::SelectInBoundary`].

use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use crate::{Message, ViewRequest};

const MODE: &str = "SelectionMode";
const PRECISE: &str = "Precise";

/// `SelBoundary`.
#[derive(Default)]
pub struct SelBoundary;

/// The closed curve selected beforehand, when it was all that was selected: Enter uses it.
fn selected_boundary(cx: &Context<'_>) -> Option<u64> {
    let [id] = cx.set_aside() else {
        return None;
    };
    let object = cx.doc.state().objects.iter().find(|o| o.id == *id)?;
    let closed = object.curve()?.is_closed().unwrap_or(false);
    closed.then_some(*id)
}

impl Recipe for SelBoundary {
    const NAME: &'static str = "SelBoundary";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(MODE, "Window"),
        OptionDef::toggle(PRECISE, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == MODE).then(|| vec!["Window".to_owned(), "Crossing".to_owned()])
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let prompt = if selected_boundary(cx).is_some() {
            "prompt.selboundary.selected"
        } else {
            "prompt.selboundary.curve"
        };
        vec![
            StepDef::objects(prompt)
                .closed_curves()
                .one()
                .optional()
                .setting_selection_aside()
                .offering(&[MODE, PRECISE]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let boundary = match cx.values {
            [Value::Objects(ids)] => ids.first().copied(),
            _ => selected_boundary(cx),
        };
        let curve = boundary.and_then(|id| {
            let object = cx.doc.state().objects.iter().find(|o| o.id == id)?;
            Some((id, object.curve()?.sample().ok()?))
        });
        let Some((id, points)) = curve else {
            // A boundary curve that cannot be read is said so, rather than ending quietly.
            let unread = boundary
                .and_then(|id| cx.doc.state().objects.iter().find(|o| o.id == id))
                .is_some_and(|o| o.curve().is_some());
            // Enter with anything else selected ends it, with the selection as it was.
            return Ok(Made {
                edits: vec![Edit::Select(cx.set_aside().to_vec())],
                message: unread.then(|| Message::with("done.unread_curves", vec!["1".to_owned()])),
                ..Made::default()
            });
        };
        let kept = cx
            .set_aside()
            .iter()
            .copied()
            .filter(|k| *k != id)
            .collect();
        Ok(Made {
            edits: vec![Edit::Select(kept)],
            view: Some(ViewRequest::SelectInBoundary {
                points,
                boundary: id,
                window: cx.name(MODE) == "Window",
                precise: cx.toggle(PRECISE),
            }),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{Processor, ViewRequest};
    use curva_document::Document;
    use curva_kernel::Curve;

    /// A closed square from (0, 0) to (10, 10).
    fn square(doc: &mut Document) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    fn line(doc: &mut Document, y: f64) -> u64 {
        doc.add(Curve::line([1.0, y, 0.0], [2.0, y, 0.0]).unwrap())
    }

    /// What the finished command asked the view for: the boundary's id, its points, and whether
    /// it takes a window and works exactly.
    fn asked(processor: &mut Processor) -> Option<(u64, Vec<curva_kernel::Point>, bool, bool)> {
        match processor.take_view_request()? {
            ViewRequest::SelectInBoundary {
                points,
                boundary,
                window,
                precise,
            } => Some((boundary, points, window, precise)),
            _ => None,
        }
    }

    #[test]
    fn a_closed_curve_picked_asks_the_view_for_what_is_inside_it_as_in_rhino() {
        let mut doc = Document::default();
        let boundary = square(&mut doc);
        let kept = line(&mut doc, 20.0);
        doc.select(&[kept]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelBoundary");
        // Rhino 8: "Select closed curve to use as a selection boundary ( SelectionMode=Window
        // Precise=Yes )"; the line selected beforehand does not answer it.
        let request = processor.current_request().unwrap();
        assert_eq!(request.prompt.key, "prompt.selboundary.curve");
        let labels: Vec<String> = processor.options().into_iter().map(|o| o.1).collect();
        assert_eq!(labels, ["SelectionMode=Window", "Precise=Yes"]);
        doc.select(&[boundary]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let (id, points, window, precise) = asked(&mut processor).unwrap();
        assert_eq!((id, window, precise), (boundary, true, true));
        assert_eq!(points.len(), 5);
        assert_eq!(points.first(), points.last());
        // The selection made beforehand is kept, and the boundary ends unselected.
        assert_eq!(doc.selection(), vec![kept]);
    }

    #[test]
    fn an_open_curve_cannot_be_the_boundary() {
        // Rhino 8 would not pick an open curve there.
        let mut doc = Document::default();
        let open = line(&mut doc, 0.0);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelBoundary");
        doc.select(&[open]);
        processor.submit(&mut doc, "");
        assert!(processor.is_running());
        assert!(processor.take_view_request().is_none());
    }

    #[test]
    fn enter_uses_the_closed_curve_selected_beforehand_as_in_rhino() {
        let mut doc = Document::default();
        let boundary = square(&mut doc);
        doc.select(&[boundary]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelBoundary");
        // Rhino 8: with one closed curve selected, the prompt adds "Press Enter to use the
        // currently selected curve".
        let request = processor.current_request().unwrap();
        assert_eq!(request.prompt.key, "prompt.selboundary.selected");
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(asked(&mut processor).unwrap().0, boundary);
        assert!(doc.selection().is_empty());
    }

    #[test]
    fn enter_with_anything_else_selected_ends_it_as_it_was() {
        // Rhino 8: with another object selected besides the closed curve, Enter cancelled.
        let mut doc = Document::default();
        let boundary = square(&mut doc);
        let other = line(&mut doc, 20.0);
        doc.select(&[boundary, other]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelBoundary");
        let request = processor.current_request().unwrap();
        assert_eq!(request.prompt.key, "prompt.selboundary.curve");
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert!(processor.take_view_request().is_none());
        assert_eq!(doc.selection(), vec![boundary, other]);
    }

    #[test]
    fn crossing_and_precise_pass_to_the_view() {
        let mut doc = Document::default();
        let boundary = square(&mut doc);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelBoundary");
        processor.submit(&mut doc, "SelectionMode");
        processor.submit(&mut doc, "Crossing");
        processor.submit(&mut doc, "Precise");
        let labels: Vec<String> = processor.options().into_iter().map(|o| o.1).collect();
        assert_eq!(labels, ["SelectionMode=Crossing", "Precise=No"]);
        doc.select(&[boundary]);
        processor.submit(&mut doc, "");
        let (_, _, window, precise) = asked(&mut processor).unwrap();
        assert_eq!((window, precise), (false, false));
    }
}
