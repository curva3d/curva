//! `DoorMove`: asks for a point on a wall and moves the selected doors and windows to it, along the
//! wall they sit in or onto the nearest wall. A door moved on its own slides along the wall, as
//! `Host::at` records. Each move is one undo step for all the openings it moves. A point that is not
//! near any wall changes nothing.

use crate::commands::support::ask_point;
use crate::{Answer, Command, Message, Step};
use curva_architecture::builder::wall_near;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;

/// How far from a wall a point may be and still pick it, in document units.
const REACH: f64 = 1000.0;

/// The prompt for the new position.
const PROMPT: &str = "prompt.doormove.point";

/// The running command.
#[derive(Default)]
pub struct DoorMove;

impl Command for DoorMove {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(Answer::Point(p)) = answer else {
            return ask_point(PROMPT, Vec::new());
        };
        let Some(pick) = wall_near(doc, p, REACH) else {
            return Step::Done(None);
        };
        let openings: Vec<u64> = doc
            .selection()
            .into_iter()
            .filter(|&id| {
                doc.opo_object(id).is_some_and(|o| {
                    (o.opo_type == DOOR_TYPE || o.opo_type == WINDOW_TYPE) && o.host.is_some()
                })
            })
            .collect();
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        for &id in &openings {
            doc.edit_opo(id, |o| {
                if let Some(host) = o.host.as_mut() {
                    host.wall = pick.wall;
                    host.distance = pick.distance;
                }
            });
        }
        doc.squash_undo(mark, before);
        Step::Done(Some(Message::with(
            "done.move_door",
            vec![openings.len().to_string()],
        )))
    }
}
