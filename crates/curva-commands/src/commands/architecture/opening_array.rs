//! `OpeningArray` (VisualARQ's opening array, for doors and windows): copies of the picked door or
//! window along its wall, one undo step. The spacing is the distance along the wall from the base
//! point to the second point, so the copies follow the wall's direction, and `Count` sets how many.
//!
//! A door or window's `distance` is the middle of its opening. A copy is made only where its whole
//! width lies inside the wall's path and clear of every other opening on that wall, including the
//! copies made in the same run. A copy that does not fit is left out and counted in the reply.
//!
//! The wall's direction is taken from its path's first and last points, so on a bent wall the
//! spacing is measured along the chord. The source's hinge and swing flips carry to its copies.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

const COUNT: &str = "Count";
/// A door's and a window's width when the object keeps none of its own, in millimetres.
const DOOR_WIDTH_MM: f64 = 900.0;
const WINDOW_WIDTH_MM: f64 = 1200.0;
/// Tolerance for the fit and clearance tests, in model units.
const EPS: f64 = 1e-9;

/// The recipe: picks openings, then the base point and the second point.
#[derive(Default)]
pub struct OpeningArray;

/// Whether an object is a door or a window in a wall.
fn is_opening(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|o| o.host.is_some() && (o.opo_type == DOOR_TYPE || o.opo_type == WINDOW_TYPE))
}

/// The width of a door or window in model units. Doors keep `nominal_width` and windows `width`,
/// both in metres; without one, the type's own width is used.
fn width_of(doc: &Document, id: u64) -> f64 {
    let Some(object) = doc.opo_object(id) else {
        return 0.0;
    };
    let metres = object
        .values
        .get("nominal_width")
        .or_else(|| object.values.get("width"))
        .and_then(|v| v.as_f64());
    let mm = match metres {
        Some(m) => m * 1000.0,
        None if object.opo_type == WINDOW_TYPE => WINDOW_WIDTH_MM,
        None => DOOR_WIDTH_MM,
    };
    mm / doc.state().unit.millimetres()
}

/// The unit direction of a wall's path in plan, and the path's length, from its first and last
/// points; None for a wall without a path.
fn wall_run(doc: &Document, wall: u64) -> Option<([f64; 2], f64)> {
    let path: &Vec<Point> = doc.opo_object(wall)?.inputs.get(PATH)?;
    let (first, last) = (path.first()?, path.last()?);
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = dx.hypot(dy);
    (length > 0.0).then(|| ([dx / length, dy / length], length))
}

/// The openings already on a wall, as (middle, width) along it.
fn openings_on(doc: &Document, wall: u64) -> Vec<(f64, f64)> {
    doc.hosted_by(wall)
        .into_iter()
        .filter_map(|id| {
            let host = doc.opo_object(id)?.host?;
            Some((host.distance, width_of(doc, id)))
        })
        .collect()
}

/// Whether an opening of `width` with its middle at `middle` fits in a wall of `length` and is
/// clear of every opening in `taken`.
fn fits(middle: f64, width: f64, length: f64, taken: &[(f64, f64)]) -> bool {
    let half = width / 2.0;
    middle - half >= -EPS
        && middle + half <= length + EPS
        && taken
            .iter()
            .all(|&(at, other)| (middle - at).abs() + EPS >= (width + other) / 2.0)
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
        // Per wall, the openings a copy must clear: those already there, then the copies made.
        let mut on_wall: Vec<(u64, Vec<(f64, f64)>)> = Vec::new();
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
            if along.abs() < EPS {
                return Err(Message::new("error.openingarray.no_spacing"));
            }
            let width = width_of(cx.doc, *id);
            let slot = match on_wall.iter().position(|(wall, _)| *wall == host.wall) {
                Some(slot) => slot,
                None => {
                    on_wall.push((host.wall, openings_on(cx.doc, host.wall)));
                    on_wall.len() - 1
                }
            };
            for k in 1..=copies {
                let middle = host.distance + along * k as f64;
                let taken = &mut on_wall[slot].1;
                if !fits(middle, width, length, taken) {
                    left_out += 1;
                    continue;
                }
                taken.push((middle, width));
                let mut copy = OpoObject::new(source.opo_type.clone()).hosted(Host {
                    distance: middle,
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
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|d| d.opo_type == DOOR_TYPE)
            })
            .count()
    }

    /// A 4000 mm wall from (0, 0) to (4000, 0), and its id.
    fn a_wall(doc: &mut Document) -> u64 {
        run(doc, &["wall", "height", "3000", "0,0", "4000,0", ""]);
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|id| doc.opo_object(*id).is_some_and(|w| w.opo_type == WALL_TYPE))
            .expect("a wall")
    }

    #[test]
    fn a_door_copies_along_its_wall_by_the_spacing_from_the_base() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        doc.select(&[door]);
        run(&mut doc, &["openingarray", "0,0", "1000,0", ""]);
        // One copy, 1000 along the wall from the door's middle, clear of it and inside the wall.
        assert_eq!(doors(&doc), 2);
    }

    #[test]
    fn a_copy_that_would_land_on_another_door_is_left_out() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1500.0)));
        doc.select(&[door]);
        // The copy would sit at 2000, which is 500 from the door at 1500: under the widths, so no.
        run(&mut doc, &["openingarray", "0,0", "1000,0", ""]);
        assert_eq!(doors(&doc), 2);
    }
}
