//! `DoorFlipHinge` and `DoorFlipSwing`: toggle the hinge side or the swing side of the selected
//! doors, each as one undo step per door. A selection with no doors changes nothing.

use crate::{Answer, Command, Message, Step};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::opo::DoorFlip;

/// Toggles one flip on every selected door.
fn flip_selected(doc: &mut Document, flip: DoorFlip) -> Step {
    let doors: Vec<u64> = doc
        .selection()
        .into_iter()
        .filter(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == DOOR_TYPE))
        .collect();
    let count = doors.iter().filter(|&&id| doc.flip_door(id, flip)).count();
    Step::Done(Some(Message::with(
        "done.flip_door",
        vec![count.to_string()],
    )))
}

/// The running hinge command.
#[derive(Default)]
pub struct DoorFlipHinge;

impl Command for DoorFlipHinge {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        flip_selected(doc, DoorFlip::Hinge)
    }
}

/// The running swing command.
#[derive(Default)]
pub struct DoorFlipSwing;

impl Command for DoorFlipSwing {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        flip_selected(doc, DoorFlip::Swing)
    }
}

/// `WindowFlip`: turns the selected windows to face the other side of their wall, as one undo step
/// per window. It changes only the windows' own swing, never a curve.
#[derive(Default)]
pub struct WindowFlip;

impl Command for WindowFlip {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let windows: Vec<u64> = doc
            .selection()
            .into_iter()
            .filter(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == WINDOW_TYPE)
            })
            .collect();
        let count = windows
            .iter()
            .filter(|&&id| doc.flip_door(id, DoorFlip::Swing))
            .count();
        Step::Done(Some(Message::with(
            "done.flip_door",
            vec![count.to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::WindowFlip;
    use crate::Command;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::opo::{Host, OpoObject};
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn shape_text(doc: &Document, id: u64) -> String {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| format!("{:?}", o.shape))
            .unwrap_or_default()
    }

    #[test]
    fn window_flip_turns_the_window_and_touches_no_curve() {
        let mut doc = Document::default();
        let curve = doc.add_shape(Shape::Curve(Curve::Point {
            at: [0.0, 0.0, 0.0],
        }));
        let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(curve, 1000.0)));
        doc.select(&[window, curve]);
        let before = shape_text(&doc, curve);
        let mut cmd = WindowFlip;
        cmd.step(&mut doc, None);
        let flipped = doc
            .opo_object(window)
            .and_then(|o| o.host)
            .map(|h| h.swing_flipped);
        assert_eq!(flipped, Some(true));
        assert_eq!(shape_text(&doc, curve), before);
    }
}
