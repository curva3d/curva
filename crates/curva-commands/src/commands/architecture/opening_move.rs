//! `OpeningMove`: asks for a point on a wall and moves the selected doors and windows onto it. The
//! wall picked is the one nearest the point within the reach Door and Window use when placed, and
//! an opening is kept whole in the wall with the same margin they use: half its width and 50 mm from
//! either end. Each move is one undo step for all the openings it moves.

use crate::commands::support::ask_point;
use crate::{Answer, Command, Message, Step};
use curva_architecture::builder::wall_near;
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;

/// How far from a wall a point may be and still pick it, in millimetres, as Door and Window pick.
const REACH: f64 = 1000.0;

/// The width of a door or window with none stored, in millimetres, as Door and Window take it.
const DOOR_WIDTH: f64 = 900.0;
const WINDOW_WIDTH: f64 = 1200.0;

/// The space kept between an opening and the end of its wall, beyond half its width, in mm.
const END_SPACE: f64 = 50.0;

/// The prompt for the new position.
const PROMPT: &str = "prompt.openingmove.point";

/// The width an opening of `opo_type` is taken to have when none is stored.
fn default_width(opo_type: &str) -> f64 {
    if opo_type == WINDOW_TYPE {
        WINDOW_WIDTH
    } else {
        DOOR_WIDTH
    }
}

/// The running command.
#[derive(Default)]
pub struct OpeningMove;

impl Command for OpeningMove {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(Answer::Point(p)) = answer else {
            return ask_point(PROMPT, Vec::new());
        };
        let unit = doc.state().unit.millimetres();
        let Some(pick) = wall_near(doc, p, REACH / unit) else {
            return Step::Done(None);
        };
        let Some(path) = doc
            .opo_object(pick.wall)
            .and_then(|wall| wall.inputs.get(PATH))
            .cloned()
        else {
            return Step::Done(None);
        };
        let length: f64 = path
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum();
        let openings: Vec<(u64, f64)> = doc
            .selection()
            .into_iter()
            .filter_map(|id| {
                let object = doc.opo_object(id)?;
                let is_opening = object.opo_type == DOOR_TYPE || object.opo_type == WINDOW_TYPE;
                if !is_opening || object.host.is_none() {
                    return None;
                }
                let width = DoorSize::of(&object.opo_type, &object.values)
                    .width
                    .unwrap_or(default_width(&object.opo_type));
                Some((id, width))
            })
            .collect();
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        for &(id, width) in &openings {
            // Half the width and the space beyond it, in the document's units, kept inside the wall.
            let margin = ((width / 2.0 + END_SPACE) / unit).min(length / 2.0);
            let distance = pick.distance.clamp(margin, length - margin);
            doc.edit_opo(id, |o| {
                if let Some(host) = o.host.as_mut() {
                    host.wall = pick.wall;
                    host.distance = distance;
                }
            });
        }
        doc.squash_undo(mark, before);
        Step::Done(Some(Message::with(
            "done.move_openings",
            vec![openings.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::OpeningMove;
    use crate::{Answer, Command};
    use curva_architecture::doors::DOOR_TYPE;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_document::{Document, Unit};

    /// A straight wall along x from 0 to `length` document units, and a door on it at `distance`.
    fn wall_with_door(doc: &mut Document, length: f64, distance: f64) -> u64 {
        let mut wall = OpoObject::new("IfcWall");
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
        let wall = doc.add_opo(wall);
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, distance)));
        doc.select(&[door]);
        door
    }

    fn distance_of(doc: &Document, id: u64) -> Option<f64> {
        doc.opo_object(id).and_then(|o| o.host).map(|h| h.distance)
    }

    #[test]
    fn a_door_near_an_end_stays_whole_in_a_millimetre_wall() {
        let mut doc = Document::default();
        let door = wall_with_door(&mut doc, 6000.0, 3000.0);
        let mut cmd = OpeningMove;
        cmd.step(&mut doc, Some(Answer::Point([100.0, 0.0, 0.0])));
        // Half of 900 mm and 50 mm beyond it: 500 mm from the start.
        assert_eq!(distance_of(&doc, door), Some(500.0));
        cmd.step(&mut doc, Some(Answer::Point([5950.0, 0.0, 0.0])));
        assert_eq!(distance_of(&doc, door), Some(5500.0));
    }

    #[test]
    fn a_door_near_an_end_stays_whole_in_a_metre_wall() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let door = wall_with_door(&mut doc, 6.0, 3.0);
        let mut cmd = OpeningMove;
        // 0.5 m is the same margin in metres: half of 900 mm and 50 mm.
        cmd.step(&mut doc, Some(Answer::Point([0.1, 0.0, 0.0])));
        assert!((distance_of(&doc, door).unwrap_or(-1.0) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_point_far_from_any_wall_moves_nothing() {
        let mut doc = Document::default();
        let door = wall_with_door(&mut doc, 6000.0, 3000.0);
        let mut cmd = OpeningMove;
        cmd.step(&mut doc, Some(Answer::Point([100.0, 50_000.0, 0.0])));
        assert_eq!(distance_of(&doc, door), Some(3000.0));
    }

    #[test]
    fn moving_several_openings_is_one_undo_step() {
        let mut doc = Document::default();
        let mut wall = OpoObject::new("IfcWall");
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        let wall = doc.add_opo(wall);
        let a = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        let b = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2000.0)));
        doc.select(&[a, b]);
        let mut cmd = OpeningMove;
        cmd.step(&mut doc, Some(Answer::Point([3000.0, 0.0, 0.0])));
        assert_eq!(
            (distance_of(&doc, a), distance_of(&doc, b)),
            (Some(3000.0), Some(3000.0))
        );
        assert!(doc.undo());
        assert_eq!(
            (distance_of(&doc, a), distance_of(&doc, b)),
            (Some(1000.0), Some(2000.0))
        );
    }
}
