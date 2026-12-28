//! `RoofReach`: every wall beneath the picked object (a roof, or a slab) reaches its underside, as
//! `WallExtend` does for walls picked one by one, in one undo step. A wall the object does not
//! cover is left as it is. A wall that already follows something else, or that reaches a level
//! above, is left alone and counted in the message.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::wall_follow::{TOP_LINE, covers, top_line_from};
use curva_architecture::walls::{WALL_TYPE, WallSettings};
use curva_document::Shape;

/// The recipe.
#[derive(Default)]
pub struct RoofReach;

impl Recipe for RoofReach {
    const NAME: &'static str = "RoofReach";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.roofreach.roof").one()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&target) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let unit = cx.doc.state().unit.millimetres();
        let mut replace = Vec::new();
        let mut left = 0_usize;
        for object in &cx.doc.state().objects {
            let Shape::Opo(wall) = &object.shape else {
                continue;
            };
            if wall.opo_type != WALL_TYPE || wall.follows == Some(target) {
                continue;
            }
            // A wall the object does not reach, or that is bent, is not beneath it.
            let Some(top) = top_line_from(cx.doc.state(), target, wall, unit) else {
                continue;
            };
            if !covers(&top, WallSettings::from_values(&wall.values).height) {
                continue;
            }
            if wall.follows.is_some() || wall.level.is_some_and(|level| level.reaches_above) {
                left += 1;
                continue;
            }
            let mut moved = wall.clone();
            moved.follows = Some(target);
            moved.inputs.insert(TOP_LINE.to_owned(), top);
            replace.push((object.id, Shape::Opo(moved)));
        }
        if replace.is_empty() {
            return Err(Message::new("error.roofreach.none"));
        }
        Ok(Made {
            message: Some(Message::with(
                "done.roofreach",
                vec![replace.len().to_string(), left.to_string()],
            )),
            replace,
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

    /// A slab at 2 m from x -1000 to 5000 over y -500 to 500. Two walls under it (one of them
    /// already following another object), and one out from under it at y 5000.
    fn scene() -> (Document, u64, u64, u64, u64) {
        let mut doc = Document::default();
        let slab = doc.add_body(
            Body::cuboid([-1000.0, -500.0, 2000.0], [6000.0, 1000.0, 500.0]).expect("a box"),
        );
        let path = |y: f64| vec![[0.0, y, 0.0], [4000.0, y, 0.0]];
        let under = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path(0.0)));
        let mut following = OpoObject::new(WALL_TYPE).with_input(PATH, path(100.0));
        following.follows = Some(999);
        let following = doc.add_opo(following);
        let away = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path(5000.0)));
        (doc, slab, under, following, away)
    }

    fn follows(doc: &Document, id: u64) -> Option<u64> {
        match &doc.state().object(id).expect("a wall").shape {
            Shape::Opo(object) => object.follows,
            _ => panic!("not a wall"),
        }
    }

    #[test]
    fn walls_under_the_object_reach_it_and_the_others_are_left_alone() {
        let (mut doc, slab, under, following, away) = scene();
        let mut processor = run(&mut doc, &["RoofReach"]);
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        assert_eq!(follows(&doc, under), Some(slab));
        assert_eq!(
            follows(&doc, away),
            None,
            "a wall the slab does not cover is left as it is"
        );
        assert_eq!(
            follows(&doc, following),
            Some(999),
            "a wall already following another object is left alone"
        );
    }
}
