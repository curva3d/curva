//! `WallExtend` and `WallUnextend`: a wall follows an object above it. `WallExtend` picks the walls
//! and the object (a slab, a roof, another OPO object or a solid); each wall's top becomes the
//! object's underside over it, and the wall keeps following that object, so its top moves when the
//! object does. `WallUnextend` takes the following away: the wall goes back to its own height.
//! Where the object does not cover a wall, the wall keeps its own height there.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::curtain_walls::{CURTAIN_TYPE, HEIGHT, HEIGHT_BEFORE, follow_height};
use curva_architecture::wall_follow::{TOP_LINE, top_line_from};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::opo::PATH;
use serde_json::json;

/// `WallExtend`: the walls reach the underside of the picked object.
#[derive(Default)]
pub struct WallExtend;

impl Recipe for WallExtend {
    const NAME: &'static str = "WallExtend";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallextend.walls").at_least(1),
            StepDef::objects("prompt.wallextend.solid").one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walls = objects(cx, 0);
        let Some(&target) = objects(cx, 1).first() else {
            return Ok(Made::default());
        };
        if walls.is_empty() {
            return Ok(Made::default());
        }
        if cx
            .doc
            .opo_object(target)
            .is_some_and(|o| o.opo_type == WALL_TYPE)
        {
            return Err(Message::new("error.wallextend.solid"));
        }
        let unit = cx.doc.state().unit.millimetres();
        let mut replace = Vec::new();
        for &id in walls {
            let Some(wall) = cx
                .doc
                .opo_object(id)
                .filter(|o| o.opo_type == WALL_TYPE || o.opo_type == CURTAIN_TYPE)
            else {
                return Err(Message::new("error.wallextend.notwall"));
            };
            if wall.inputs.get(PATH).is_none_or(|path| path.len() != 2) {
                return Err(Message::new("error.wallextend.straight"));
            }
            if wall.opo_type == CURTAIN_TYPE {
                // A curtain wall takes one flat height from the object, and keeps its own to go back to.
                let mut moved = wall.clone();
                moved.follows = Some(target);
                let height = follow_height(cx.doc, &moved, unit)
                    .ok_or_else(|| Message::new("error.wallextend.not_flat"))?;
                if let Some(before) = moved.values.get(HEIGHT).cloned() {
                    moved.values.entry(HEIGHT_BEFORE.to_owned()).or_insert(before);
                }
                moved.values.insert(HEIGHT.to_owned(), json!(height));
                replace.push((id, Shape::Opo(moved)));
                continue;
            }
            let Some(top) = top_line_from(cx.doc.state(), target, wall, unit) else {
                return Err(Message::new("error.wallextend.none"));
            };
            let mut moved = wall.clone();
            moved.follows = Some(target);
            moved.inputs.insert(TOP_LINE.to_owned(), top);
            replace.push((id, Shape::Opo(moved)));
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.wallextend")),
            ..Made::default()
        })
    }
}

/// `WallUnextend`: the walls stop following and go back to their own height.
#[derive(Default)]
pub struct WallUnextend;

impl Recipe for WallUnextend {
    const NAME: &'static str = "WallUnextend";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallunextend.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut replace = Vec::new();
        for &id in objects(cx, 0) {
            let Some(wall) = cx
                .doc
                .opo_object(id)
                .filter(|o| o.opo_type == WALL_TYPE || o.opo_type == CURTAIN_TYPE)
            else {
                continue;
            };
            if wall.follows.is_none() && !wall.inputs.contains_key(TOP_LINE) {
                continue;
            }
            if wall.opo_type == CURTAIN_TYPE {
                let mut moved = wall.clone();
                moved.follows = None;
                if let Some(before) = moved.values.remove(HEIGHT_BEFORE) {
                    moved.values.insert(HEIGHT.to_owned(), before);
                }
                replace.push((id, Shape::Opo(moved)));
                continue;
            }
            let mut moved = wall.clone();
            moved.follows = None;
            moved.inputs.remove(TOP_LINE);
            replace.push((id, Shape::Opo(moved)));
        }
        if replace.is_empty() {
            return Ok(Made::default());
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.wallunextend")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::{Document, Shape};
    use curva_kernel::Body;

    /// A wall from x 0 to 4000 mm, and a slab above it at 2 m, from x -1000 to 5000.
    fn wall_and_slab() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let slab = doc.add_body(
            Body::cuboid([-1000.0, -500.0, 2000.0], [6000.0, 1000.0, 500.0]).expect("a box"),
        );
        (doc, wall, slab)
    }

    fn wall(doc: &Document, id: u64) -> &OpoObject {
        match &doc.state().object(id).expect("the wall").shape {
            Shape::Opo(object) => object,
            _ => panic!("not a wall"),
        }
    }

    #[test]
    fn extend_takes_the_underside_of_the_picked_solid_and_follows_it() {
        let (mut doc, wall_id, slab) = wall_and_slab();
        let mut processor = run(&mut doc, &["WallExtend"]);
        doc.select(&[wall_id]);
        processor.submit(&mut doc, "");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        let object = wall(&doc, wall_id);
        assert_eq!(object.follows, Some(slab));
        let top = object.inputs.get(super::TOP_LINE).expect("a top line");
        assert!((top[0][1] - 2.0).abs() < 1e-6, "{top:?}");
        assert!((top[top.len() - 1][1] - 2.0).abs() < 1e-6, "{top:?}");
    }

    #[test]
    fn unextend_takes_the_following_away() {
        let (mut doc, wall_id, slab) = wall_and_slab();
        let mut processor = run(&mut doc, &["WallExtend"]);
        doc.select(&[wall_id]);
        processor.submit(&mut doc, "");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        let mut processor = run(&mut doc, &["WallUnextend"]);
        doc.select(&[wall_id]);
        processor.submit(&mut doc, "");
        let object = wall(&doc, wall_id);
        assert_eq!(object.follows, None);
        assert!(!object.inputs.contains_key(super::TOP_LINE));
    }

    #[test]
    fn deleting_the_object_keeps_the_wall_top_and_undo_brings_both_back() {
        let (mut doc, wall_id, slab) = wall_and_slab();
        let mut processor = run(&mut doc, &["WallExtend"]);
        doc.select(&[wall_id]);
        processor.submit(&mut doc, "");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        let before = doc.state().clone();
        doc.remove(&[slab]);
        doc.record_change(before);
        let object = wall(&doc, wall_id);
        assert_eq!(
            object.follows, None,
            "the wall stops following the object it lost"
        );
        let top = object
            .inputs
            .get(super::TOP_LINE)
            .expect("its last top line");
        assert!((top[0][1] - 2.0).abs() < 1e-6, "{top:?}");
        assert!(doc.state().object(slab).is_none());
        assert!(doc.undo());
        assert!(
            doc.state().object(slab).is_some(),
            "undo brings the object back"
        );
        assert_eq!(
            wall(&doc, wall_id).follows,
            Some(slab),
            "and the following with it"
        );
    }

    #[test]
    fn an_object_exploded_in_place_is_gone_for_the_wall_that_follows_it() {
        let (mut doc, wall_id, slab) = wall_and_slab();
        let mut processor = run(&mut doc, &["WallExtend"]);
        doc.select(&[wall_id]);
        processor.submit(&mut doc, "");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        let before = doc.state().clone();
        doc.replace_shape(
            slab,
            Shape::Curve(
                curva_kernel::Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).expect("a line"),
            ),
        );
        doc.record_change(before);
        let object = wall(&doc, wall_id);
        assert_eq!(object.follows, None);
        assert!(object.inputs.contains_key(super::TOP_LINE));
    }
}
