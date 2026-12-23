//! Two walls brought to a corner, as the fillet of radius 0 does for two lines: the lines of the
//! two walls meet at a corner, and the end of each wall nearer that corner is moved to it. A wall
//! that reaches past it is trimmed, and one that stops short is extended. A door or window that
//! would hang past its wall's new end refuses the corner, and nothing changes.

use crate::Message;
use crate::recipe::{Context, Made, ON_CURVE};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// The distance in plan between a point and the segment from `a` to `b`.
fn distance_to_segment(at: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length_squared
    }
    .clamp(0.0, 1.0);
    (at[0] - (a[0] + t * dx)).hypot(at[1] - (a[1] + t * dy))
}

/// The wall a point lies on, by id, with its path.
fn wall_at(cx: &Context<'_>, at: Point) -> Option<(u64, Vec<Point>)> {
    cx.doc.selectable().into_iter().find_map(|id| {
        let wall = cx.doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE)?;
        let path = wall.inputs.get(PATH)?;
        let on = path
            .windows(2)
            .any(|pair| distance_to_segment(at, pair[0], pair[1]) <= ON_CURVE);
        on.then(|| (id, path.clone()))
    })
}

/// Where two lines given by a point and a direction in plan meet, if they are not parallel.
fn meet(p: Point, d: [f64; 2], q: Point, e: [f64; 2]) -> Option<[f64; 2]> {
    let cross = d[0] * e[1] - d[1] * e[0];
    if cross.abs() <= 1e-9 {
        return None;
    }
    let t = ((q[0] - p[0]) * e[1] - (q[1] - p[1]) * e[0]) / cross;
    Some([p[0] + t * d[0], p[1] + t * d[1]])
}

/// The length of a path in plan.
fn length_of(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// A wall's path, if it is one straight piece: its start, and the unit direction from start to end.
fn straight(path: &[Point]) -> Option<(Point, [f64; 2])> {
    let [start, end] = path else {
        return None;
    };
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx.hypot(dy);
    (length > f64::EPSILON).then(|| (*start, [dx / length, dy / length]))
}

/// The wall moved so that its `start` end, or its last end, is at `corner`, with the doors and
/// windows it holds moved along with it. Refused when one would hang past the new end.
fn move_end(
    cx: &Context<'_>,
    wall: u64,
    object: &OpoObject,
    path: &[Point],
    start: bool,
    corner: [f64; 2],
) -> Result<Vec<(u64, Shape)>, Message> {
    let (end_point, out) = if start {
        let (p, d) = straight(path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
        (p, [-d[0], -d[1]])
    } else {
        let (p, d) = straight(path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
        let end = [
            p[0] + d[0] * length_of(path),
            p[1] + d[1] * length_of(path),
            p[2],
        ];
        (end, d)
    };
    // How far past the end the corner lies, outward: negative when the wall is trimmed.
    let beyond = (corner[0] - end_point[0]) * out[0] + (corner[1] - end_point[1]) * out[1];
    let new_length = length_of(path) + beyond;
    let mut changed = Vec::new();
    for door in cx.doc.hosted_by(wall) {
        let Some(opening) = cx.doc.opo_object(door) else {
            continue;
        };
        let Some(host) = opening.host.as_ref() else {
            continue;
        };
        let distance = if start {
            host.distance + beyond
        } else {
            host.distance
        };
        if distance < 0.0 || distance > new_length {
            return Err(Message::new("error.wallcorner.door"));
        }
        let mut moved = opening.clone();
        if let Some(host) = moved.host.as_mut() {
            host.distance = distance;
        }
        changed.push((door, Shape::Opo(moved)));
    }
    let mut new_path = path.to_vec();
    let index = if start { 0 } else { path.len() - 1 };
    new_path[index] = [corner[0], corner[1], end_point[2]];
    let mut moved_wall = object.clone();
    moved_wall.inputs.insert(PATH.to_owned(), new_path);
    changed.push((wall, Shape::Opo(moved_wall)));
    Ok(changed)
}

/// The corner of two walls picked at `a` and `b`, with radius 0. `None` when either point is not
/// on a wall, so the caller goes on with curves.
pub(crate) fn corner(cx: &Context<'_>, a: Point, b: Point) -> Option<Result<Made, Message>> {
    let (first, first_path) = wall_at(cx, a)?;
    let (second, second_path) = wall_at(cx, b)?;
    Some(corner_of(cx, (first, &first_path), (second, &second_path)))
}

fn corner_of(
    cx: &Context<'_>,
    first: (u64, &Vec<Point>),
    second: (u64, &Vec<Point>),
) -> Result<Made, Message> {
    if first.0 == second.0 {
        return Err(Message::new("error.wallcorner.same"));
    }
    let (Some((p, d)), Some((q, e))) = (straight(first.1), straight(second.1)) else {
        return Err(Message::new("error.wallcorner.straight"));
    };
    let corner = meet(p, d, q, e).ok_or_else(|| Message::new("error.wallcorner.parallel"))?;
    let mut replace = Vec::new();
    for (wall, path) in [first, second] {
        let object = cx
            .doc
            .opo_object(wall)
            .ok_or_else(|| Message::new("error.wallcorner.straight"))?;
        let last = path.last().copied().unwrap_or_default();
        let nearer_start = dist(path[0], corner) <= dist(last, corner);
        replace.extend(move_end(cx, wall, object, path, nearer_start, corner)?);
    }
    Ok(Made {
        replace,
        ..Made::default()
    })
}

fn dist(a: Point, b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[cfg(test)]
mod tests {
    use crate::commands::run;

    use curva_document::Document;
    use curva_document::opo::PATH;

    #[test]
    fn two_walls_meet_at_their_corner_with_radius_zero() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "5000,-2000", "5000,3000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        run(&mut doc, &["fillet", "Radius=0", "3000,0", "5000,1000"]);
        let across = doc.opo_object(ids[0]).expect("the first wall");
        let up = doc.opo_object(ids[1]).expect("the second wall");
        let end = across.inputs.get(PATH).and_then(|p| p.last()).copied();
        assert!(end.is_some_and(|p| (p[0] - 5000.0).abs() < 1e-6 && p[1].abs() < 1e-6));
        let kept = up.inputs.get(PATH).and_then(|p| p.first()).copied();
        assert!(kept.is_some_and(|p| (p[0] - 5000.0).abs() < 1e-6 && p[1].abs() < 1e-6));
    }
}
