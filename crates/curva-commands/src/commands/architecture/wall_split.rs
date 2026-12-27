//! `WallSplit`: pick a wall, then one or more points on it, and the wall becomes one wall for each
//! piece between the points, with the same settings on each. Enter ends the points. A door or
//! window stays with the piece it stands in. A point at the wall's end, or a door or window the
//! cut would pass through, is refused with the reason. It is one undo step.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Edit, Made, Recipe, StepDef, Value, run_points};
use curva_architecture::doors::{DoorSize, FIT_WIDTH_MM};
use curva_architecture::walls::WALL_TYPE;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::{Document, Shape};
use curva_kernel::Point;

/// Lengths within this of a split point count as the point itself, in the model's unit.
const SAME: f64 = 1e-9;

const WALL: &str = "prompt.wallsplit.wall";
const POINT: &str = "prompt.wallsplit.point";
const NEXT: &str = "prompt.wallsplit.next";

/// The recipe.
#[derive(Default)]
pub struct WallSplit;

impl Recipe for WallSplit {
    const NAME: &'static str = "wallsplit";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let values = cx.values;
        if values.is_empty() {
            return vec![StepDef::objects(WALL).one()];
        }
        // One step for the wall, then one for each point answered, then the next point.
        let mut steps = vec![StepDef::objects(WALL).one()];
        for i in 1..values.len() {
            steps.push(StepDef::point(if i == 1 { POINT } else { NEXT }).optional());
        }
        if values.last() == Some(&Value::Empty) {
            return steps;
        }
        let points = run_points(cx);
        let mut pending = StepDef::point(if points.is_empty() { POINT } else { NEXT }).optional();
        if let Some(last) = points.last() {
            pending = pending.from(*last);
        }
        steps.push(pending);
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&wall) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let Some(object) = cx.doc.opo_object(wall) else {
            return Err(not_wall());
        };
        if object.opo_type != WALL_TYPE {
            return Err(not_wall());
        }
        let path: Vec<Point> = object
            .inputs
            .get(PATH)
            .cloned()
            .ok_or_else(not_wall)?;
        let unit = cx.doc.state().unit.millimetres();
        let cuts = cuts(cx, &path, unit)?;
        if cuts.is_empty() {
            return Ok(Made::default());
        }
        let bounds = piece_bounds(&cuts, total_length(&path));
        // Each piece after the first is a new wall, which takes the next id made.
        let far_id = cx.doc.state().next_id;
        let replace = openings(cx.doc, wall, &bounds, far_id, unit)?;
        let pieces: Vec<Vec<Point>> = bounds
            .iter()
            .map(|&(from, to)| sub_path(&path, from, to))
            .collect();
        let Some((first, rest)) = pieces.split_first() else {
            return Ok(Made::default());
        };
        // The new walls are on the same layer as the first, with the same settings.
        let derived = rest
            .iter()
            .map(|piece| {
                let mut far: OpoObject = object.clone();
                far.inputs.insert(PATH.to_owned(), piece.clone());
                far.host = None;
                far.built = None;
                Derived {
                    shape: Shape::Opo(far),
                    from: wall,
                    history: None,
                }
            })
            .collect();
        Ok(Made {
            replace,
            derived,
            edits: vec![Edit::WallPath(wall, first.clone())],
            message: Some(Message::new("done.wallsplit")),
            ..Made::default()
        })
    }
}

fn not_wall() -> Message {
    Message::new("error.wallsplit.not_wall")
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

/// The distances along the wall where it is cut, in order: one for each point picked. A point
/// off the wall, or at one of its ends, is refused. Points that coincide are one cut.
fn cuts(cx: &Context<'_>, path: &[Point], unit: f64) -> Result<Vec<f64>, Message> {
    let mut cuts = Vec::new();
    for at in run_points(cx) {
        let (distance, _) =
            locate(path, at).ok_or_else(|| Message::new("error.wallsplit.short"))?;
        // A point more than a millimetre off the wall is not on it.
        if distance.gap > 1.0 / unit {
            return Err(Message::new("error.wallsplit.off_wall"));
        }
        cuts.push(distance.along);
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() <= SAME);
    let length = total_length(path);
    if cuts.iter().any(|&c| c <= SAME || c >= length - SAME) {
        return Err(Message::new("error.wallsplit.end"));
    }
    Ok(cuts)
}

/// The length of a path in plan.
fn total_length(path: &[Point]) -> f64 {
    path.windows(2).map(|w| seg_len(w[0], w[1])).sum()
}

fn seg_len(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The `(from, to)` distances of each piece the cuts make along a wall of length `length`.
fn piece_bounds(cuts: &[f64], length: f64) -> Vec<(f64, f64)> {
    let starts = std::iter::once(0.0).chain(cuts.iter().copied());
    let ends = cuts.iter().copied().chain(std::iter::once(length));
    starts.zip(ends).collect()
}

/// The point of a path at `along` from its start, in plan.
fn point_at(path: &[Point], along: f64) -> Point {
    let mut before = 0.0;
    let mut last = path[0];
    for w in path.windows(2) {
        let len = seg_len(w[0], w[1]);
        if len <= 0.0 {
            continue;
        }
        if along <= before + len {
            let t = ((along - before) / len).clamp(0.0, 1.0);
            return lerp(w[0], w[1], t);
        }
        before += len;
        last = w[1];
    }
    last
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    [
        a[0] + t * (b[0] - a[0]),
        a[1] + t * (b[1] - a[1]),
        a[2] + t * (b[2] - a[2]),
    ]
}

/// The part of a path between the distances `from` and `to`: it starts and ends on the path, and
/// keeps the path's own corners between them.
fn sub_path(path: &[Point], from: f64, to: f64) -> Vec<Point> {
    let mut out = vec![point_at(path, from)];
    let mut before = 0.0;
    for (i, &p) in path.iter().enumerate() {
        if i > 0 {
            before += seg_len(path[i - 1], p);
        }
        if before > from + SAME && before < to - SAME {
            out.push(p);
        }
    }
    out.push(point_at(path, to));
    out
}

/// The openings of `wall` once it is cut into the pieces `bounds`: each keeps the piece it stands
/// in, measured from that piece's start. The piece after the first is the wall `far_id` plus one
/// less than its number. An opening a cut would pass through is refused.
fn openings(
    doc: &Document,
    wall: u64,
    bounds: &[(f64, f64)],
    far_id: u64,
    unit: f64,
) -> Result<Vec<(u64, Shape)>, Message> {
    let cuts: Vec<f64> = bounds.iter().skip(1).map(|b| b.0).collect();
    let mut replace = Vec::new();
    for opening in doc.hosted_by(wall) {
        let Some(item) = doc.opo_object(opening) else {
            continue;
        };
        let Some(host) = item.host else {
            continue;
        };
        let size = DoorSize::of(&item.opo_type, &item.values);
        let half = size.width.unwrap_or(FIT_WIDTH_MM) / unit / 2.0;
        if cuts
            .iter()
            .any(|&c| host.distance - half < c && c < host.distance + half)
        {
            return Err(Message::new("error.wallsplit.opening"));
        }
        // Pieces before the opening's own: the number of cuts before it.
        let k = cuts.iter().filter(|&&c| c < host.distance).count();
        if k == 0 {
            continue;
        }
        let mut shifted = item.clone();
        shifted.host = Some(Host {
            wall: far_id + k as u64 - 1,
            distance: host.distance - bounds[k].0,
            ..host
        });
        replace.push((opening, Shape::Opo(shifted)));
    }
    Ok(replace)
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
        let bounds = piece_bounds(&[at.along], total_length(&path));
        assert_eq!(
            sub_path(&path, bounds[0].0, bounds[0].1),
            vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]
        );
        assert_eq!(
            sub_path(&path, bounds[1].0, bounds[1].1),
            vec![[1000.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]
        );
    }

    #[test]
    fn a_point_past_a_corner_keeps_the_corner_on_the_right_half() {
        let path = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]];
        let (at, _) = locate(&path, [4000.0, 1000.0, 0.0]).expect("located");
        assert!((at.along - 5000.0).abs() < 1e-9);
        let first = sub_path(&path, 0.0, at.along);
        let second = sub_path(&path, at.along, total_length(&path));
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
        doc.opo_object(id)
            .and_then(|o| o.host)
            .expect("a host")
    }

    #[test]
    fn a_split_keeps_each_door_with_the_half_it_stands_in() {
        let (mut doc, wall, near, far) = wall_with_doors();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2500,0");
        processor.submit(&mut doc, "");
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
    fn three_points_cut_a_plain_wall_into_four_walls() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        for at in ["1500,0", "3000,0", "4500,0"] {
            processor.submit(&mut doc, at);
        }
        processor.submit(&mut doc, "");
        assert_eq!(walls(&doc).len(), 4, "the wall and three new ones");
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
        processor.submit(&mut doc, "");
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
        processor.submit(&mut doc, "");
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
