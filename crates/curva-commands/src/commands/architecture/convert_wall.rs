//! `ConvertWall`: turns a wall into a curtain wall, and a curtain wall back into a wall, keeping its
//! line, its height and its level. A wall with doors or windows in it is refused with their number,
//! since a curtain wall takes no openings yet; they are removed first.

use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_architecture::convert::MM;
use curva_architecture::curtain_walls::{
    self, Anchor, Bays, CURTAIN_TYPE, DEFAULT_ACROSS, DEFAULT_HEIGHT, DEFAULT_UP, Rows,
};
use curva_architecture::walls::WALL_TYPE;
use curva_document::opo::{OpoObject, PATH};
use curva_document::{Document, Shape};
use serde_json::{Value, json};

/// The height key both a wall and a curtain wall keep, in metres for a wall and millimetres for a
/// curtain wall.
const HEIGHT: &str = "height";

/// `ConvertWall`: the chosen walls, each turned to the other kind.
#[derive(Default)]
pub struct ConvertWall;

impl Command for ConvertWall {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            Some(Answer::Objects(list)) => convert(doc, &list),
            _ => Step::Ask(Request::new("prompt.convertwall", Kind::Objects)),
        }
    }
}

/// Converts each wall in `list` to the other kind, as one undo step. Nothing changes when a wall
/// has openings in it: they are counted and refused together.
fn convert(doc: &mut Document, list: &[u64]) -> Step {
    let mut replace = Vec::new();
    let mut openings = 0;
    for &id in list {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        match converted(doc, id, object) {
            Ok(Some(new)) => replace.push((id, Shape::Opo(new))),
            Ok(None) => {}
            Err(count) => openings += count,
        }
    }
    if openings > 0 {
        return Step::Failed(Message::with(
            "error.convertwall.openings",
            vec![openings.to_string()],
        ));
    }
    if replace.is_empty() {
        return Step::Failed(Message::new("error.convertwall.none"));
    }
    let (mark, before) = (doc.undo_mark(), doc.state().clone());
    for (id, shape) in replace {
        doc.replace_shape(id, shape);
    }
    doc.squash_undo(mark, before);
    Step::Done(Some(Message::new("done.convertwall")))
}

/// The other kind of `object` (stored as `id`), with its line and level kept. `Ok(None)` for an
/// object that is neither a wall nor a curtain wall. `Err(count)` for a wall with `count` doors or
/// windows in it.
fn converted(doc: &Document, id: u64, object: &OpoObject) -> Result<Option<OpoObject>, usize> {
    let Some(path) = object.inputs.get(PATH).cloned() else {
        return Ok(None);
    };
    let mut new = if object.opo_type == WALL_TYPE {
        let openings = doc.hosted_by(id).len();
        if openings > 0 {
            return Err(openings);
        }
        let height_m = object
            .values
            .get(HEIGHT)
            .and_then(Value::as_f64)
            .unwrap_or(DEFAULT_HEIGHT / MM);
        let mut values = curtain_walls::settings(
            "Centre",
            0.0,
            height_m * MM,
            Bays::Module(DEFAULT_ACROSS),
            Rows::Size {
                size: DEFAULT_UP,
                from: Anchor::Start,
            },
        );
        values = curtain_walls::glazing(values, "front", 0.0);
        let mut curtain = OpoObject::new(CURTAIN_TYPE).with_input(PATH, path);
        curtain.values = values;
        curtain
    } else if object.opo_type == CURTAIN_TYPE {
        let height_mm = object
            .values
            .get(HEIGHT)
            .and_then(Value::as_f64)
            .unwrap_or(DEFAULT_HEIGHT);
        let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        wall.values.insert(HEIGHT.to_owned(), json!(height_mm / MM));
        wall
    } else {
        return Ok(None);
    };
    new.level.clone_from(&object.level);
    Ok(Some(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;

    /// A wall of 6 m, 3 m high, along x.
    fn wall() -> OpoObject {
        let mut object =
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        object.values.insert(HEIGHT.to_owned(), json!(3.0));
        object
    }

    #[test]
    fn a_wall_becomes_a_curtain_wall_on_the_same_line_at_the_same_height() {
        let doc = Document::default();
        let new = converted(&doc, 1, &wall()).expect("no openings").expect("a wall");
        assert_eq!(new.opo_type, CURTAIN_TYPE);
        assert_eq!(new.inputs.get(PATH), wall().inputs.get(PATH), "the line is kept");
        // 3 m is 3000 mm, the curtain wall's height.
        assert_eq!(new.values.get(HEIGHT), Some(&json!(3000.0)));
    }

    #[test]
    fn a_curtain_wall_becomes_a_wall_at_the_same_height_in_metres() {
        let doc = Document::default();
        let mut curtain = OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        curtain.values.insert(HEIGHT.to_owned(), json!(2700.0));
        let new = converted(&doc, 1, &curtain).expect("no openings").expect("a curtain wall");
        assert_eq!(new.opo_type, WALL_TYPE);
        // 2700 mm is 2.7 m, the wall's height.
        assert_eq!(new.values.get(HEIGHT), Some(&json!(2.7)));
    }

    #[test]
    fn a_wall_with_a_door_in_it_is_refused_with_the_number_of_openings() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["door", "2000,300"]);
        let wall_id = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|id| doc.opo_object(*id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .expect("the wall");
        let object = doc.opo_object(wall_id).expect("an OPO wall").clone();
        assert_eq!(converted(&doc, wall_id, &object).err(), Some(1));
    }

    #[test]
    fn an_object_that_is_neither_a_wall_nor_a_curtain_wall_is_left_alone() {
        let doc = Document::default();
        let other =
            OpoObject::new("IfcSlab").with_input(PATH, vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
        assert!(converted(&doc, 1, &other).expect("no openings").is_none());
    }
}
