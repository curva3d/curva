//! `DoorFlipHinge` and `DoorFlipSwing`: toggle the hinge side or the swing side of the selected
//! doors, each as one undo step per door. A selection with no doors changes nothing.

use crate::{Answer, Command, Message, Step};
use curva_architecture::doors::DOOR_TYPE;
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
