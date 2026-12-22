//! `WallSplit`: pick a wall, then a point on it, and the wall becomes two walls meeting at that
//! point, with the same settings on both. A door or window stays with the half it stands in. A
//! point at the wall's end, or inside an opening, is refused with the reason. It is one undo step.

use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Derived, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::{DoorSize, FIT_WIDTH_MM};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// Lengths within this of a split point count as the point itself, in the model's unit.
const SAME: f64 = 1e-9;

/// The recipe.
#[derive(Default)]
pub struct WallSplit;

impl Recipe for WallSplit {
    const NAME: &'static str = "wallsplit";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallsplit.wall").one(),
            StepDef::point("prompt.wallsplit.point"),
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
            return Err(Message::new("error.wallsplit.not_wall"));
        };
        if object.opo_type != WALL_TYPE {
            return Err(Message::new("error.wallsplit.not_wall"));
        }
        let path: Vec<Point> = object
            .inputs
            .get(PATH)
            .cloned()
            .ok_or_else(|| Message::new("error.wallsplit.not_wall"))?;
        let unit = cx.doc.state().unit.millimetres();
        let (distance, on_path) =
            locate(&path, at).ok_or_else(|| Message::new("error.wallsplit.short"))?;
        // A point more than a millimetre off the wall is not on it.
        if distance.gap > 1.0 / unit {
            return Err(Message::new("error.wallsplit.off_wall"));
        }
        let length = total_length(&path);
        if distance.along <= SAME || distance.along >= length - SAME {
            return Err(Message::new("error.wallsplit.end"));
        }
        // Each opening's half-width, as the fit check measures it: its nominal width over two.
        let mut moved = Vec::new();
        for opening in cx.doc.hosted_by(wall) {
            let Some(item) = cx.doc.opo_object(opening) else {
                continue;
            };
            let Some(host) = item.host.clone() else {
                continue;
            };
            let size = DoorSize::of(&item.opo_type, &item.values);
            let half = size.width.unwrap_or(FIT_WIDTH_MM) / unit / 2.0;
            if host.distance - half < distance.along && distance.along < host.distance + half {
                return Err(Message::new("error.wallsplit.opening"));
            }
            if host.distance > distance.along {
                let mut shifted = item.clone();
                shifted.host = Some(curva_document::opo::Host {
                    wall: 0,
                    distance: host.distance - distance.along,
                    ..host
                });
                moved.push((opening, shifted));
            }
        }
        let (first, second) = split_path(&path, distance.along, on_path);
        // The far half is a new wall on the same layer as the first, with the same settings.
        let mut far: OpoObject = object.clone();
        far.inputs.insert(PATH.to_owned(), second);
        far.host = None;
        far.built = None;
        let far_id = cx.doc.state().next_id;
        let replace = moved
            .into_iter()
            .map(|(id, mut item)| {
                if let Some(host) = item.host.as_mut() {
                    host.wall = far_id;
                }
                (id, Shape::Opo(item))
            })
            .collect();
        Ok(Made {
            replace,
            derived: vec![Derived {
                shape: Shape::Opo(far),
                from: wall,
                history: None,
            }],
            edits: vec![Edit::WallPath(wall, first)],
            message: Some(Message::new("done.wallsplit")),
            ..Made::default()
        })
    }
}

/// Where a point lies along a path: how far from its start, and how far from the path.
struct Along {
    along: f64,
    gap: f64,
}

/// The point on the path nearest `at`, in plan, with its distance along the path from the start.
fn locate(path: &[Point], at: Point) -> Option<(Along, Point)> {
    let mut best: Option<(Along, Point)> = None;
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
        if best.as_ref().is_none_or(|(b, _)| gap < b.gap) {
            best = Some((Along { along, gap }, on));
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

/// The two paths either side of the point `on` at `along`: each keeps the path's own points on its
/// side and ends (and starts) at the point, so the two meet there.
fn split_path(path: &[Point], along: f64, on: Point) -> (Vec<Point>, Vec<Point>) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut before = 0.0;
    for (i, &p) in path.iter().enumerate() {
        if i > 0 {
            before += (p[0] - path[i - 1][0]).hypot(p[1] - path[i - 1][1]);
        }
        if before < along - SAME {
            first.push(p);
        } else if before > along + SAME {
            second.push(p);
        }
    }
    first.push(on);
    second.insert(0, on);
    (first, second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_on_a_straight_wall_splits_it_in_two_at_that_point() {
        let path = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let (at, on) = locate(&path, [1000.0, 30.0, 0.0]).expect("located");
        assert!((at.along - 1000.0).abs() < 1e-9);
        assert!((at.gap - 30.0).abs() < 1e-9);
        assert_eq!(on, [1000.0, 0.0, 0.0]);
        let (first, second) = split_path(&path, at.along, on);
        assert_eq!(first, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        assert_eq!(second, vec![[1000.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_point_past_a_corner_keeps_the_corner_on_the_right_half() {
        let path = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]];
        let (at, on) = locate(&path, [4000.0, 1000.0, 0.0]).expect("located");
        assert!((at.along - 5000.0).abs() < 1e-9);
        let (first, second) = split_path(&path, at.along, on);
        assert_eq!(first.last(), Some(&[4000.0, 1000.0, 0.0]));
        assert!(
            first.contains(&[4000.0, 0.0, 0.0]),
            "the corner stays on the first half"
        );
        assert_eq!(second, vec![[4000.0, 1000.0, 0.0], [4000.0, 3000.0, 0.0]]);
        assert!((total_length(&path) - 7000.0).abs() < 1e-9);
    }
}
