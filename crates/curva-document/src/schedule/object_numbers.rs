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

/// How a number is built: a sequence with the kind's prefix (`D01`), or the level's number and a
/// sequence on it (`2.03`, for the second level up), or the room's number and a sequence in it
/// (`1.02-03`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    /// One sequence for the kind, with its prefix: `D01`, `D02`.
    Sequence,
    /// The level's number, then a sequence on that level: `1.01`, `1.02`, `2.01`.
    Level,
    /// The number of the room the object is in, then a sequence in that room: `1.02-01`.
    Room,
}

/// The scheme a choice names; a sequence when the name is unknown.
#[must_use]
pub fn scheme_of(word: &str) -> Scheme {
    match word {
        "Level" => Scheme::Level,
        "Room" => Scheme::Room,
        _ => Scheme::Sequence,
    }
}

/// The numbers for the objects of `types` in `scheme`: blank ones only when `blank`, which continue
/// after the highest number the group already has; otherwise all of them afresh, from 1, in plan
/// order. A sequence is `numbering` and `renumbering`. An object with no level, or in no numbered
/// room, is left without a number in those schemes.
#[must_use]
pub fn numbers_in(
    doc: &Document,
    scheme: Scheme,
    prefix: &str,
    types: &[&str],
    blank: bool,
) -> Vec<(u64, String)> {
    if scheme == Scheme::Sequence {
        return numbers(doc, prefix, types, blank);
    }
    let rooms = numbered_rooms(doc);
    let number_of = |object: &std::sync::Arc<crate::Object>| {
        object
            .user_text
            .get(NUMBER_KEY)
            .map_or("", String::as_str)
            .to_owned()
    };
    // Each object with its group (the level's index, or the room's number), its place and its order.
    let mut listed: Vec<(String, [f64; 2], usize, u64)> = Vec::new();
    for (order, object) in doc.state().objects.iter().enumerate() {
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        if !types.contains(&opo.opo_type.as_str()) || (blank && !number_of(object).is_empty()) {
            continue;
        }
        let plan = plan_point(doc, opo);
        let group = match scheme {
            Scheme::Level => opo
                .level
                .as_ref()
                .and_then(|on| level_index(doc, on.id))
                .map(|index| index.to_string()),
            Scheme::Room => rooms
                .iter()
                .find(|(_, outline)| inside(outline, plan))
                .map(|(number, _)| number.clone()),
            Scheme::Sequence => None,
        };
        if let Some(group) = group {
            listed.push((group, plan, order, object.id));
        }
    }
    listed.sort_by(|a, b| {
        group_order(&a.0, &b.0)
            .then(a.1[0].total_cmp(&b.1[0]))
            .then(b.1[1].total_cmp(&a.1[1]))
            .then(a.2.cmp(&b.2))
    });
    let mut out = Vec::new();
    let mut groups: Vec<String> = listed.iter().map(|(g, ..)| g.clone()).collect();
    groups.dedup();
    for group in groups {
        let base = match scheme {
            Scheme::Level => format!("{prefix}{group}."),
            _ => format!("{group}-"),
        };
        let mut next = if blank {
            doc.state()
                .objects
                .iter()
                .filter_map(|object| number_of(object).strip_prefix(&base)?.parse::<usize>().ok())
                .max()
                .unwrap_or(0)
                + 1
        } else {
            1
        };
        for (_, _, _, id) in listed.iter().filter(|(g, ..)| *g == group) {
            out.push((*id, format!("{base}{next:02}")));
            next += 1;
        }
    }
    out
}

/// The level's index from the lowest up, from 1; None when there is no such level.
fn level_index(doc: &Document, id: u64) -> Option<usize> {
    let mut levels: Vec<(f64, u64)> = doc
        .state()
        .levels
        .highest_first()
        .iter()
        .map(|level| (level.elevation, level.id))
        .collect();
    levels.sort_by(|a, b| a.0.total_cmp(&b.0));
    levels.iter().position(|(_, level)| *level == id).map(|at| at + 1)
}

/// The rooms that have a number, each with its number and its outline's points in x and y.
fn numbered_rooms(doc: &Document) -> Vec<(String, Vec<[f64; 2]>)> {
    doc.state()
        .objects
        .iter()
        .filter(|object| object.user_text.contains_key(super::listing::ROOM_KEY))
        .filter_map(|object| {
            let number = object.user_text.get(NUMBER_KEY).filter(|n| !n.is_empty())?.clone();
            let id: u64 = object.user_text.get(super::listing::ROOM_OUTLINE_KEY)?.parse().ok()?;
            let outline = doc.state().objects.iter().find(|o| o.id == id)?;
            let Shape::Curve(curve) = &outline.shape else {
                return None;
            };
            let points = curve.sample().ok()?;
            Some((number, points.iter().map(|p| [p[0], p[1]]).collect()))
        })
        .collect()
}

/// Whether a point lies inside a closed outline, in x and y, by counting the edges crossed.
fn inside(outline: &[[f64; 2]], at: [f64; 2]) -> bool {
    let mut inside = false;
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        if (a[1] > at[1]) != (b[1] > at[1]) {
            let x = a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if at[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

#[cfg(test)]
mod scheme_tests {
    use super::{Scheme, numbers_in};
    use crate::Document;
    use crate::levels::OnLevel;
    use crate::opo::{OpoObject, PATH};
    use crate::schedule::listing::{ROOM_KEY, ROOM_OUTLINE_KEY};
    use crate::schedule::NUMBER_KEY;
    use curva_kernel::Curve;

    fn door_at(doc: &mut Document, at: [f64; 2], level: Option<u64>) -> u64 {
        let id = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.edit_opo(id, |door| {
            door.inputs.insert(
                PATH.to_owned(),
                vec![[at[0] - 500.0, at[1], 0.0], [at[0] + 500.0, at[1], 0.0]],
            );
            door.level = level.map(|id| OnLevel {
                id,
                reaches_above: false,
            });
        });
        id
    }

    #[test]
    fn a_level_scheme_numbers_each_level_from_one_with_its_level_number() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let upper = doc.add_level("Upper", 3000.0).expect("a level");
        let a = door_at(&mut doc, [1000.0, 1000.0], Some(ground));
        let b = door_at(&mut doc, [2000.0, 1000.0], Some(ground));
        let c = door_at(&mut doc, [1000.0, 1000.0], Some(upper));
        let numbers = numbers_in(&doc, Scheme::Level, "", &["door-single-swing"], true);
        let of = |id: u64| numbers.iter().find(|(o, _)| *o == id).map(|(_, n)| n.clone());
        assert_eq!(of(a).as_deref(), Some("1.01"));
        assert_eq!(of(b).as_deref(), Some("1.02"));
        assert_eq!(of(c).as_deref(), Some("2.01"));
    }

    #[test]
    fn a_room_scheme_numbers_an_object_by_the_room_it_is_in_and_leaves_one_outside_unnumbered() {
        let mut doc = Document::default();
        let outline = doc.add_shape(crate::Shape::Curve(
            Curve::polyline(
                vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0], [0.0, 3000.0, 0.0]],
                true,
            )
            .expect("a room outline"),
        ));
        let room = doc.add_shape(crate::Shape::Curve(
            Curve::polyline(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], false).expect("a curve"),
        ));
        doc.set_user_text(&[room], ROOM_KEY, "1");
        doc.set_user_text(&[room], ROOM_OUTLINE_KEY, &outline.to_string());
        doc.set_user_text(&[room], NUMBER_KEY, "1.02");
        let inside = door_at(&mut doc, [2000.0, 1500.0], None);
        let outside = door_at(&mut doc, [9000.0, 1500.0], None);
        let numbers = numbers_in(&doc, Scheme::Room, "", &["door-single-swing"], true);
        assert!(numbers.contains(&(inside, "1.02-01".to_owned())), "{numbers:?}");
        assert!(!numbers.iter().any(|(id, _)| *id == outside));
    }

    #[test]
    fn a_blank_number_continues_after_the_numbers_a_level_already_has_and_a_given_one_stays() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let given = door_at(&mut doc, [1000.0, 1000.0], Some(ground));
        doc.set_user_text(&[given], NUMBER_KEY, "1.05");
        let blank = door_at(&mut doc, [2000.0, 1000.0], Some(ground));
        let numbers = numbers_in(&doc, Scheme::Level, "", &["door-single-swing"], true);
        assert_eq!(numbers, vec![(blank, "1.06".to_owned())]);
    }
}

/// The order of two groups: numbers as numbers (level 2 before level 10), anything else as text.
fn group_order(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<usize>(), b.parse::<usize>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        _ => a.cmp(b),
    }
}

#[cfg(test)]
mod group_order_tests {
    use super::group_order;
    #[test]
    fn levels_sort_as_numbers_not_as_text() {
        assert_eq!(group_order("2", "10"), std::cmp::Ordering::Less);
        assert_eq!(group_order("a", "b"), std::cmp::Ordering::Less);
    }
}
