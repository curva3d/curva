//! `DoorFlipHinge`, `DoorFlipSwing` and `WindowFlip`: toggle the hinge side or the swing side of
//! the selected doors, or turn the selected windows' swing. Each command is one undo step for all
//! the objects it changes. A selection with none of them changes nothing.

use crate::{Answer, Command, Message, Step};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::opo::DoorFlip;

/// Flips every selected object of `kind`, as one undo step for all of them.
fn flip_selected(doc: &mut Document, kind: &str, flip: DoorFlip) -> Step {
    let ids: Vec<u64> = doc
        .selection()
        .into_iter()
        .filter(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == kind))
        .collect();
    done(flip_all(doc, &ids, flip))
}

/// Flips each object once, as one undo step for the whole group. Returns how many flipped.
fn flip_all(doc: &mut Document, ids: &[u64], flip: DoorFlip) -> usize {
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    let count = ids.iter().filter(|&&id| doc.flip_door(id, flip)).count();
    doc.squash_undo(mark, before);
    count
}

fn done(count: usize) -> Step {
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
        flip_selected(doc, DOOR_TYPE, DoorFlip::Hinge)
    }
}

/// The running swing command.
#[derive(Default)]
pub struct DoorFlipSwing;

impl Command for DoorFlipSwing {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        flip_selected(doc, DOOR_TYPE, DoorFlip::Swing)
    }
}

/// `WindowFlip`: turns the selected windows to face the other side of their wall, as one undo step
/// for all of them. It changes only the windows' own swing, never a curve.
#[derive(Default)]
pub struct WindowFlip;

impl Command for WindowFlip {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        flip_selected(doc, WINDOW_TYPE, DoorFlip::Swing)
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

    fn swing(doc: &Document, id: u64) -> Option<bool> {
        doc.opo_object(id)
            .and_then(|o| o.host)
            .map(|h| h.swing_flipped)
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
        assert_eq!(swing(&doc, window), Some(true));
        assert_eq!(shape_text(&doc, curve), before);
    }

    #[test]
    fn flipping_several_windows_is_one_undo_step() {
        let mut doc = Document::default();
        let wall = doc.add_shape(Shape::Curve(Curve::Point {
            at: [0.0, 0.0, 0.0],
        }));
        let first = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 1000.0)));
        let second = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 2000.0)));
        doc.select(&[first, second]);
        let mut cmd = WindowFlip;
        cmd.step(&mut doc, None);
        assert_eq!(
            (swing(&doc, first), swing(&doc, second)),
            (Some(true), Some(true))
        );
        assert!(doc.undo());
        assert_eq!(
            (swing(&doc, first), swing(&doc, second)),
            (Some(false), Some(false))
        );
    }
}
