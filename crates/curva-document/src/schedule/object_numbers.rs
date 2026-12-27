//! Object numbers: the numbers a schedule gives its objects, from the highest given or renumbered in plan.

use super::*;

/// The prefix the numbers of a schedule's objects start with: D for doors, W for windows, WL for
/// walls and S for slabs.
#[must_use]
pub fn prefix_of(schedule: &str) -> &'static str {
    match schedule {
        "windows" => "W",
        "walls" => "WL",
        "slabs" => "S",
        "columns" => "C",
        "beams" => "B",
        _ => "D",
    }
}

/// The numbers the objects of `types` need: each object with no number gets the next after the
/// highest number already given with `prefix`, in level order (lowest first) and then in the
/// document's order. A number that is there is never changed.
#[must_use]
pub fn numbering(doc: &Document, prefix: &str, types: &[&str]) -> Vec<(u64, String)> {
    numbers(doc, prefix, types, true)
}

/// Numbers every object of `types` afresh from 1: in level order (lowest first), then left to right
/// and top to bottom in plan, so that the numbers read as the plan does.
#[must_use]
pub fn renumbering(doc: &Document, prefix: &str, types: &[&str]) -> Vec<(u64, String)> {
    numbers(doc, prefix, types, false)
}

/// The numbers for the objects of `types`: those with none only when `blank`, after the highest
/// given; otherwise all of them, from 1, in plan order.
fn numbers(doc: &Document, prefix: &str, types: &[&str], blank: bool) -> Vec<(u64, String)> {
    let number_of = |object: &std::sync::Arc<crate::Object>| {
        object
            .user_text
            .get(NUMBER_KEY)
            .map_or("", String::as_str)
            .to_owned()
    };
    let highest = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| {
            number_of(object)
                .strip_prefix(prefix)?
                .parse::<usize>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    let mut listed: Vec<(f64, [f64; 2], usize, u64)> = doc
        .state()
        .objects
        .iter()
        .enumerate()
        .filter_map(|(order, object)| {
            let Shape::Opo(opo) = &object.shape else {
                return None;
            };
            if !types.contains(&opo.opo_type.as_str()) || (blank && !number_of(object).is_empty()) {
                return None;
            }
            let elevation = opo
                .level
                .as_ref()
                .and_then(|on| doc.state().levels.get(on.id))
                .map_or(f64::MAX, |level| level.elevation);
            let plan = if blank {
                [0.0, 0.0]
            } else {
                plan_point(doc, opo)
            };
            Some((elevation, plan, order, object.id))
        })
        .collect();
    listed.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1[0].total_cmp(&b.1[0]))
            .then(b.1[1].total_cmp(&a.1[1]))
            .then(a.2.cmp(&b.2))
    });
    let first = if blank { highest + 1 } else { 1 };
    (first..)
        .zip(listed)
        .map(|(next, (_, _, _, id))| (id, format!("{prefix}{next:02}")))
        .collect()
}

/// Where an object is in plan, in x and y: an opening's place along its wall, or else the middle of
/// its path or boundary.
fn plan_point(doc: &Document, opo: &OpoObject) -> [f64; 2] {
    let along = opo.host.as_ref().and_then(|host| {
        let path = doc.opo_object(host.wall)?.inputs.get(PATH)?;
        point_along(path, host.distance)
    });
    along.unwrap_or_else(|| middle(opo.inputs.get(PATH).or_else(|| opo.inputs.get(BOUNDARY))))
}

/// The point `distance` along a path from its first point, in x and y.
fn point_along(path: &[Point], distance: f64) -> Option<[f64; 2]> {
    let mut walked = 0.0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if length > 0.0 && walked + length >= distance {
            let t = (distance - walked) / length;
            return Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
        walked += length;
    }
    path.last().map(|p| [p[0], p[1]])
}

/// The middle of some points, in x and y: their mean, or the origin when there are none.
fn middle(points: Option<&Vec<Point>>) -> [f64; 2] {
    let Some(points) = points.filter(|points| !points.is_empty()) else {
        return [0.0, 0.0];
    };
    let count = points.len() as f64;
    let (x, y) = points
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    [x / count, y / count]
}
