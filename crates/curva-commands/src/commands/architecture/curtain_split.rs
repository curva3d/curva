//! `CurtainSplit`: pick a curtain wall, then a point on it, and the wall becomes two curtain walls
//! meeting at that point, with the same settings on both. A bay count is shared out by the length
//! of each part; a bay size is kept. A point at the wall's end is refused with the reason. It is one
//! undo step. The bays' own choices (`CurtainPanel`) are not carried over yet.

use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_architecture::curtain_walls::{CURTAIN_TYPE, share_columns};
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// Lengths within this of a split point count as the point itself, in the model's unit.
const SAME: f64 = 1e-9;

/// The recipe.
#[derive(Default)]
pub struct CurtainSplit;

impl Recipe for CurtainSplit {
    const NAME: &'static str = "curtainsplit";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.curtainsplit.wall").one(),
            StepDef::point("prompt.curtainsplit.point"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&wall) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let Some(at) = point(cx, 1) else {
            return Ok(Made::default());
        };
        let Some(object) = cx.doc.opo_object(wall) else {
            return Err(Message::new("error.curtainsplit.not_curtain"));
        };
        if object.opo_type != CURTAIN_TYPE {
            return Err(Message::new("error.curtainsplit.not_curtain"));
        }
        let path: Vec<Point> = object
            .inputs
            .get(PATH)
            .cloned()
            .ok_or_else(|| Message::new("error.curtainsplit.not_curtain"))?;
        let unit = cx.doc.state().unit.millimetres();
        let (along, gap, on) =
            locate(&path, at).ok_or_else(|| Message::new("error.curtainsplit.short"))?;
        if gap > 1.0 / unit {
            return Err(Message::new("error.curtainsplit.off_wall"));
        }
        let length = total_length(&path);
        if along <= SAME || along >= length - SAME {
            return Err(Message::new("error.curtainsplit.end"));
        }
        let (first, second) = split_path(&path, along, on);
        let (near, far) = (along / length, (length - along) / length);
        let mut first_wall: OpoObject = object.clone();
        first_wall.inputs.insert(PATH.to_owned(), first);
        first_wall.built = None;
        share_columns(&mut first_wall.values, near);
        let mut far_wall: OpoObject = object.clone();
        far_wall.inputs.insert(PATH.to_owned(), second);
        far_wall.built = None;
        share_columns(&mut far_wall.values, far);
        Ok(Made {
            replace: vec![(wall, Shape::Opo(first_wall))],
            derived: vec![Derived {
                shape: Shape::Opo(far_wall),
                from: wall,
                history: None,
            }],
            message: Some(Message::new("done.curtainsplit")),
            ..Made::default()
        })
    }
}

/// The point on the path nearest `at`: its distance along the path from the start, how far it is
/// from the path, and the point itself.
fn locate(path: &[Point], at: Point) -> Option<(f64, f64, Point)> {
    let mut best: Option<(f64, f64, Point)> = None;
    let mut before = 0.0;
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        if len2 <= 0.0 {
            continue;
        }
        let t = (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
        let on = [a[0] + t * dx, a[1] + t * dy, a[2] + t * (b[2] - a[2])];
        let gap = (at[0] - on[0]).hypot(at[1] - on[1]);
        let along = before + t * len2.sqrt();
        if best.is_none_or(|(_, g, _)| gap < g) {
            best = Some((along, gap, on));
        }
        before += len2.sqrt();
    }
    best
}

/// The length of a path in plan.
fn total_length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// The two paths either side of the point `on`: each keeps the path's own points on its side and
/// ends, or starts, at the point, so the two meet there.
fn split_path(path: &[Point], along: f64, on: Point) -> (Vec<Point>, Vec<Point>) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut before = 0.0;
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            before += (p[0] - path[i - 1][0]).hypot(p[1] - path[i - 1][1]);
        }
        if before < along - SAME {
            first.push(*p);
        } else if before > along + SAME {
            second.push(*p);
        }
    }
    first.push(on);
    second.insert(0, on);
    (first, second)
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_architecture::curtain_walls::CURTAIN_TYPE;
    use curva_document::Document;
    use curva_document::opo::PATH;

    fn curtains(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
            })
            .collect()
    }

    #[test]
    fn a_split_makes_two_curtain_walls_meeting_at_the_point() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "curtainwall");
        processor.submit(&mut doc, "0,3000");
        processor.submit(&mut doc, "6000,3000");
        processor.submit(&mut doc, "");
        let wall = curtains(&doc)[0];
        processor.submit(&mut doc, "curtainsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2000,3000");
        let all = curtains(&doc);
        assert_eq!(all.len(), 2, "two curtain walls after the split");
        let ends: Vec<_> = all
            .iter()
            .map(|&id| doc.opo_object(id).expect("opo").inputs[PATH].clone())
            .collect();
        assert_eq!(ends[0].last().copied(), Some([2000.0, 3000.0, 0.0]));
        assert_eq!(ends[1][0], [2000.0, 3000.0, 0.0]);
        assert!(doc.undo(), "one undo step");
        assert_eq!(curtains(&doc).len(), 1, "the undo takes the split back");
    }
}
