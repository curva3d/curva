//! `WallSplit`: pick a wall, then a point on it, and the wall becomes two walls meeting at that
//! point, with the same settings on both. A door or window stays with the half it stands in. A
//! point at the wall's end, or inside an opening, is refused with the reason. It is one undo step.

use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Derived, Edit, Made, OptionDef, Recipe, StepDef, Target};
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
        let moved = move_openings(cx, wall, distance.along, unit)?;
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
            edits: vec![
                Edit::WallPath(wall, first),
                Edit::Follow(vec![(wall, vec![Target::Kept(wall), Target::Added(0)])]),
            ],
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

/// The openings the split at `along` leaves: each one past the cut moves onto the far wall, at its
/// distance from the cut. One the cut runs through is refused, since it cannot be on either half.
fn move_openings(
    cx: &Context<'_>,
    wall: u64,
    along: f64,
    unit: f64,
) -> Result<Vec<(u64, OpoObject)>, Message> {
    // Each opening's half-width, as the fit check measures it: its nominal width over two.
    let mut moved = Vec::new();
    for opening in cx.doc.hosted_by(wall) {
        let Some(item) = cx.doc.opo_object(opening) else {
            continue;
        };
        let Some(host) = item.host else {
            continue;
        };
        let size = DoorSize::of(&item.opo_type, &item.values);
        let half = size.width.unwrap_or(FIT_WIDTH_MM) / unit / 2.0;
        if host.distance - half < along && along < host.distance + half {
            return Err(Message::new("error.wallsplit.opening"));
        }
        if host.distance > along {
            let mut shifted = item.clone();
            shifted.host = Some(curva_document::opo::Host {
                wall: 0,
                distance: host.distance - along,
                ..host
            });
            moved.push((opening, shifted));
        }
    }
    Ok(moved)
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

    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE as WALL;
    use curva_document::Document;
    use curva_document::opo::Host;

    /// A straight wall 6 m long, with a door 900 mm wide at 1 m and another at 4 m.
    fn wall_with_doors() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let hosted = |distance: f64| {
            let mut door = OpoObject::new(DOOR_TYPE);
            door.host = Some(Host::new(wall, distance));
            door
        };
        let near = doc.add_opo(hosted(1000.0));
        let far = doc.add_opo(hosted(4000.0));
        (doc, wall, near, far)
    }

    fn walls(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == WALL))
            .map(|o| o.id)
            .collect()
    }

    fn host_of(doc: &Document, id: u64) -> Host {
        doc.opo_object(id).and_then(|o| o.host).expect("a host")
    }

    #[test]
    fn a_split_keeps_each_door_with_the_half_it_stands_in() {
        let (mut doc, wall, near, far) = wall_with_doors();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2500,0");
        let made: Vec<u64> = walls(&doc).into_iter().filter(|&w| w != wall).collect();
        assert_eq!(made.len(), 1, "one new wall takes the far half");
        let new = made[0];
        assert_eq!(host_of(&doc, near).wall, wall);
        assert!((host_of(&doc, near).distance - 1000.0).abs() < 1e-9);
        assert_eq!(
            host_of(&doc, far).wall,
            new,
            "the far door moves to the new wall"
        );
        assert!(
            (host_of(&doc, far).distance - 1500.0).abs() < 1e-9,
            "measured from its start"
        );
    }

    #[test]
    fn a_point_inside_a_door_is_refused_and_nothing_changes() {
        let (mut doc, wall, _, _) = wall_with_doors();
        let before = walls(&doc).len();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        // 1 m is the middle of the near door, which spans 550 to 1450 mm.
        processor.submit(&mut doc, "1000,0");
        assert_eq!(walls(&doc).len(), before);
        assert_eq!(
            doc.opo_object(wall)
                .and_then(|o| o.inputs.get(PATH).cloned())
                .map(|p| p.len()),
            Some(2)
        );
    }

    #[test]
    fn one_undo_takes_the_split_back_to_the_first_wall() {
        let (mut doc, wall, near, far) = wall_with_doors();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2500,0");
        assert_eq!(walls(&doc).len(), 2);
        assert!(doc.undo(), "one undo step");
        assert_eq!(walls(&doc), vec![wall]);
        assert_eq!(
            host_of(&doc, far).wall,
            wall,
            "the far door is back on the wall"
        );
        assert!((host_of(&doc, near).distance - 1000.0).abs() < 1e-9);
    }
}
