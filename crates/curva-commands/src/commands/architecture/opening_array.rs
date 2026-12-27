//! `OpeningArray` (VisualARQ's opening array, for doors and windows): copies of the picked door or
//! window along its wall, one undo step. The spacing is the distance along the wall from the base
//! point to the second point, so the copies follow the wall's direction, and `Count` sets how many.
//! A copy that would not fit in its wall is left out, and the reply says how many were made.
//!
//! The wall's direction is taken from its path's first and last points, so on a bent wall the
//! spacing is measured along the chord. The source's hinge and swing flips carry to its copies.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

const COUNT: &str = "Count";

/// The recipe: picks openings, then the base point and the second point.
#[derive(Default)]
pub struct OpeningArray;

/// Whether an object is a door or a window in a wall.
fn is_opening(doc: &curva_document::Document, id: u64) -> bool {
    doc.opo_object(id).is_some_and(|o| {
        o.host.is_some() && (o.opo_type == DOOR_TYPE || o.opo_type == WINDOW_TYPE)
    })
}

/// The unit direction of a wall's path in plan, and the path's length, from its first and last
/// points; None for a wall without a path.
fn wall_run(doc: &curva_document::Document, wall: u64) -> Option<([f64; 2], f64)> {
    let path: &Vec<Point> = doc.opo_object(wall)?.inputs.get(PATH)?;
    let (first, last) = (path.first()?, path.last()?);
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = dx.hypot(dy);
    (length > 0.0).then(|| ([dx / length, dy / length], length))
}

impl Recipe for OpeningArray {
    const NAME: &'static str = "openingarray";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::whole(COUNT, 1, 1, 20)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.openingarray.openings").at_least(1)];
        if !cx.values.is_empty() {
            steps.extend(point_run(
                cx,
                "prompt.openingarray.base",
                "prompt.openingarray.to",
                2,
            ));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(chosen)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let openings: Vec<u64> = chosen
            .iter()
            .copied()
            .filter(|id| is_opening(cx.doc, *id))
            .collect();
        let points: Vec<Point> = cx.values.iter().filter_map(Value::point).collect();
        let (Some(&base), Some(&to)) = (points.first(), points.get(1)) else {
            return Ok(Made::default());
        };
        if openings.is_empty() {
            return Ok(Made::default());
        }
        let mut made = Made::default();
        let mut placed = 0;
        let mut left_out = 0;
        let copies = cx.number(COUNT).round().max(1.0) as u64;
        for id in &openings {
            let Some(source) = cx.doc.opo_object(*id) else {
                continue;
            };
            let Some(host) = source.host else {
                continue;
            };
            let Some((dir, length)) = wall_run(cx.doc, host.wall) else {
                continue;
            };
            // The spacing: how far along the wall the second point is from the base.
            let along = (to[0] - base[0]) * dir[0] + (to[1] - base[1]) * dir[1];
            if along.abs() < 1e-9 {
                return Err(Message::new("error.openingarray.no_spacing"));
            }
            for k in 1..=copies {
                let distance = host.distance + along * k as f64;
                // Only where the copy starts is checked: its width is not read here yet.
                if distance < 0.0 || distance > length {
                    left_out += 1;
                    continue;
                }
                let mut copy = OpoObject::new(source.opo_type.clone()).hosted(Host {
                    distance,
                    at: None,
                    ..host
                });
                copy.values = source.values.clone();
                copy.level = source.level.clone();
                made.add.push(Shape::Opo(copy));
                placed += 1;
            }
        }
        made.message = Some(Message::with(
            "done.openingarray",
            vec![placed.to_string(), left_out.to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject};

    fn doors(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| doc.opo_object(o.id).is_some_and(|d| d.opo_type == DOOR_TYPE))
            .count()
    }

    #[test]
    fn a_door_copies_along_its_wall_by_the_spacing_from_the_base() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "4000,0", ""]);
        let wall = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|id| doc.opo_object(*id).is_some_and(|w| w.opo_type == WALL_TYPE))
            .expect("a wall");
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        assert_eq!(doors(&doc), 1);
        doc.select(&[door]);
        run(&mut doc, &["openingarray", "0,0", "1000,0", ""]);
        // One copy, 1000 along the wall from the door: 2000 from the wall's start.
        assert_eq!(doors(&doc), 2);
    }
}
