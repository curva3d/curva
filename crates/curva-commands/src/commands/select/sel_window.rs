//! `SelWindow`, `SelCrossing` and `SelVisible`: add what a box takes to the selection, as Rhino 8
//! does (#851, measured 5 December 2026). "Drag a window to select objects": a box dragged in a
//! viewport answers at once; a typed or clicked corner asks for the "Other corner". SelWindow's box
//! is always a window and SelCrossing's always a crossing box, whichever way round it is drawn;
//! SelVisible's is a crossing box too, and Enter there takes everything with a part in the view.
//! Hidden and locked objects are left out, and a box that takes nothing says nothing. Which
//! objects a box takes is worked out on the screen, so the interface does it: a dragged box with
//! the viewport's camera, typed corners through [`ViewRequest::SelectInBox`].

use super::support::adding;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use crate::{BoxMode, Message, ViewRequest};

/// `SelWindow`.
#[derive(Default)]
pub struct SelWindow;

/// `SelCrossing`.
#[derive(Default)]
pub struct SelCrossing;

/// `SelVisible`.
#[derive(Default)]
pub struct SelVisible;

impl Recipe for SelWindow {
    const NAME: &'static str = "SelWindow";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        box_steps(cx, "prompt.selwindow.first", BoxMode::Window)
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        Ok(box_made(cx, BoxMode::Window))
    }
}

impl Recipe for SelCrossing {
    const NAME: &'static str = "SelCrossing";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        box_steps(cx, "prompt.selwindow.first", BoxMode::Crossing)
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        Ok(box_made(cx, BoxMode::Crossing))
    }
}

impl Recipe for SelVisible {
    const NAME: &'static str = "SelVisible";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        box_steps(cx, "prompt.selvisible.first", BoxMode::Crossing)
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if !cx.previewing && matches!(cx.values, [Value::Empty]) {
            return Ok(Made {
                view: Some(ViewRequest::SelectVisible),
                ..Made::default()
            });
        }
        Ok(box_made(cx, BoxMode::Crossing))
    }
}

/// The first corner, or a box dragged, then the other corner once a corner is given. Enter at the
/// first ends it with nothing added (SelVisible takes the whole view then).
fn box_steps(cx: &Context<'_>, first: &'static str, mode: BoxMode) -> Vec<StepDef> {
    let first = StepDef::point(first).selecting_in_box(mode).optional();
    match cx.values.first() {
        Some(Value::Point(_)) => vec![
            first,
            StepDef::point("prompt.selwindow.other").selecting_in_box(mode),
        ],
        _ => vec![first],
    }
}

/// What a box dragged adds to the selection, or the box between typed corners for the interface
/// to take from the view.
fn box_made(cx: &Context<'_>, mode: BoxMode) -> Made {
    if cx.previewing {
        return Made::default();
    }
    match cx.values {
        // The interface says what was added, as a pick does and as Rhino says it ("1 curve added
        // to selection."), whether the box was dragged or its corners typed.
        [Value::Objects(taken)] | [Value::Point(_), Value::Objects(taken)] if !taken.is_empty() => {
            Made {
                message: None,
                ..adding(cx.doc, taken.iter().copied())
            }
        }
        [Value::Point(a), Value::Point(b)] => Made {
            view: Some(ViewRequest::SelectInBox(*a, *b, mode)),
            ..Made::default()
        },
        _ => Made::default(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{BoxMode, Processor, ViewRequest};
    use curva_document::Document;
    use curva_kernel::Curve;

    fn line(doc: &mut Document, y: f64) -> u64 {
        doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap())
    }

    #[test]
    fn a_box_dragged_adds_what_it_took_to_the_selection() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        let b = line(&mut doc, 1.0);
        let c = line(&mut doc, 2.0);
        doc.select(&[a]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelWindow");
        let request = processor.current_request().unwrap();
        // Rhino 8: "Drag a window to select objects", always a window.
        assert_eq!(request.prompt.key, "prompt.selwindow.first");
        assert_eq!(request.in_box, Some(BoxMode::Window));
        processor.select_in_box(&mut doc, vec![b, c]);
        assert!(!processor.is_running());
        assert_eq!(doc.selection(), vec![a, b, c]);
        // The interface says what was added, as a pick does; the command adds no count of its own.
        let said = processor.log().join("\n");
        assert!(!said.contains("Selected"), "{said}");
    }

    #[test]
    fn selcrossing_and_selvisible_drag_crossing_boxes() {
        let mut doc = Document::default();
        line(&mut doc, 0.0);
        for name in ["SelCrossing", "SelVisible"] {
            let mut processor = Processor::default();
            processor.submit(&mut doc, name);
            let request = processor.current_request().unwrap();
            assert_eq!(request.in_box, Some(BoxMode::Crossing), "{name}");
            processor.cancel(&mut doc);
        }
    }

    #[test]
    fn typed_corners_ask_the_interface_to_take_the_box_from_the_view() {
        let mut doc = Document::default();
        line(&mut doc, 0.0);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelCrossing");
        processor.submit(&mut doc, "10,10,0");
        // Rhino 8: "Other corner".
        let request = processor.current_request().unwrap();
        assert_eq!(request.prompt.key, "prompt.selwindow.other");
        processor.submit(&mut doc, "0,0,0");
        assert!(!processor.is_running());
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::SelectInBox(
                [10.0, 10.0, 0.0],
                [0.0, 0.0, 0.0],
                BoxMode::Crossing
            ))
        );
    }

    #[test]
    fn selvisible_enter_takes_the_whole_view() {
        let mut doc = Document::default();
        line(&mut doc, 0.0);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelVisible");
        // Rhino 8: "Drag a window to select objects. Press Enter to use entire view".
        let request = processor.current_request().unwrap();
        assert_eq!(request.prompt.key, "prompt.selvisible.first");
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::SelectVisible)
        );
    }

    #[test]
    fn a_box_that_takes_nothing_says_nothing_and_changes_nothing() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        doc.select(&[a]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelWindow");
        let said = processor.log().len();
        processor.select_in_box(&mut doc, Vec::new());
        assert!(!processor.is_running());
        assert_eq!(doc.selection(), vec![a]);
        assert_eq!(processor.log().len(), said);
        assert_eq!(processor.take_view_request(), None);
    }

    #[test]
    fn enter_at_selwindow_ends_it_with_nothing_added() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        doc.select(&[a]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "SelWindow");
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.selection(), vec![a]);
        assert_eq!(processor.take_view_request(), None);
    }
}
