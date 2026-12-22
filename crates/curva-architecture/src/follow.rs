//! A wall that follows the object above it (`WallExtend`): its top line is the underside of that
//! object, cut by the upright surface through the wall's path. Where the object covers the wall the
//! top is its underside; where it does not, the wall keeps its own height. A wall keeps its last top
//! line when the object goes, and a wall cannot follow an object whose own shape comes from it.

use crate::builder::scaled;
use crate::convert::MM;
use crate::levels::values_on_level;
use curva_document::opo::{PATH, TOP_LINE};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use serde_json::Value;

/// The bins along a wall that its top line is worked out in.
const BINS: usize = 64;
/// The points sampled along each cut curve.
const SAMPLES: usize = 400;
/// Slack on the wall's ends, in mm.
const EDGE: f64 = 1.0;

/// Whether wall `wall` may follow object `object`: not itself, and not an opening in the wall or
/// an object that follows the wall, whose shape comes from the wall.
#[must_use]
pub fn can_follow(doc: &Document, wall: u64, object: u64) -> bool {
    object != wall
        && doc
            .opo_object(object)
            .is_some_and(|o| o.host.is_none() && o.follows != Some(wall))
}

/// The solids of object `id`'s built copy, in the model's unit; none when it is not built.
#[must_use]
pub fn solids_of(doc: &Document, id: u64) -> Vec<Body> {
    let Some(built) = doc.opo_object(id).and_then(|o| o.built) else {
        return Vec::new();
    };
    doc.definitions()
        .iter()
        .find(|d| d.id == built)
        .map(|copy| {
            copy.objects
                .iter()
                .filter_map(|o| match &o.shape {
                    Shape::Body(b) => Some(b.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The top line a wall `a`–`b` (in mm) takes from the solids above it: the lowest point of the cut
/// through its path in each bin along it, above the wall's base `a[2]`; bins the solids do not cover
/// keep `own`, the wall's own height, in mm. Returned as OPO's top line, points (s, h) in metres.
/// None for a wall with no length.
#[must_use]
pub fn top_line_under(solids: &[Body], a: Point, b: Point, own: f64) -> Option<Vec<Point>> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < EDGE {
        return None;
    }
    let along = [dx / length, dy / length, 0.0];
    // The upright surface through the path: its normal lies across the path, level.
    let across = [-along[1], along[0], 0.0];
    let mut lowest: Vec<Option<f64>> = vec![None; BINS];
    for solid in solids {
        let Ok(curves) = solid.section(a, across) else {
            continue;
        };
        for curve in &curves {
            let Ok(points) = curve.divided(SAMPLES) else {
                continue;
            };
            for p in points {
                let s = (p[0] - a[0]) * along[0] + (p[1] - a[1]) * along[1];
                if s < -EDGE || s > length + EDGE {
                    continue;
                }
                let bin =
                    ((s.clamp(0.0, length) / length) * BINS as f64).min(BINS as f64 - 1.0) as usize;
                lowest[bin] = Some(lowest[bin].map_or(p[2], |z| z.min(p[2])));
            }
        }
    }
    let base = a[2];
    let height = |bin: usize| lowest[bin].map_or(own, |z| (z - base).max(0.0));
    let width = length / BINS as f64;
    let mut line = Vec::with_capacity(BINS + 2);
    line.push([0.0, height(0), 0.0]);
    for bin in 0..BINS {
        line.push([(bin as f64 + 0.5) * width, height(bin), 0.0]);
    }
    line.push([length, height(BINS - 1), 0.0]);
    Some(
        line.into_iter()
            .map(|[s, h, _]| [s / MM, h / MM, 0.0])
            .collect(),
    )
}

/// The top line wall `wall` takes from the object it follows, in OPO's metres, for the document's
/// `unit`. None when the wall follows nothing, its object is gone or not built, or its path is not
/// a single straight piece (the only one the top line is worked out for).
#[must_use]
pub fn line_for(doc: &Document, wall: u64, unit: f64) -> Option<Vec<Point>> {
    let target = doc.opo_object(wall)?.follows?;
    line_between(doc, wall, target, unit)
}

/// The top line wall `wall` would take from object `target` now (see [`line_for`]), before any is
/// stored: what the extend command shows and keeps. None when the wall's path is not one straight
/// piece or `target` is not built.
#[must_use]
pub fn line_between(doc: &Document, wall: u64, target: u64, unit: f64) -> Option<Vec<Point>> {
    let object = doc.opo_object(wall)?;
    let path = object.inputs.get(PATH)?;
    let [first, last] = path.as_slice() else {
        return None;
    };
    let scale = |p: &Point| p.map(|c| c * unit);
    let (a, b) = (scale(first), scale(last));
    let solids: Vec<Body> = solids_of(doc, target)
        .iter()
        .filter_map(|body| body.transformed(scaled(unit, 0.0)).ok())
        .collect();
    if solids.is_empty() {
        return None;
    }
    // The wall's own height, as its values give it (on a level, the level's height), in metres.
    let levels = &doc.state().levels;
    let values = values_on_level(levels, unit, object.level, &object.values, first[2]);
    let own = values
        .get("unconnected_height")
        .and_then(Value::as_f64)
        .map_or(3000.0, |h| h * MM);
    top_line_under(&solids, a, b, own)
}

/// Each wall in `walls` with the top line it takes now (see [`line_for`]), in OPO's metres: `Some`
/// with the line, or `None` to keep the wall's last one.
#[must_use]
pub fn tops(doc: &Document, walls: &[u64], unit: f64) -> Vec<(u64, Option<Vec<Point>>)> {
    walls
        .iter()
        .map(|&wall| (wall, line_for(doc, wall, unit)))
        .collect()
}

/// The top line a wall keeps, if it has one, as OPO's input.
#[must_use]
pub fn kept(doc: &Document, wall: u64) -> Option<Vec<Point>> {
    doc.opo_object(wall)?.inputs.get(TOP_LINE).cloned()
}

/// The walls that follow an object in `stale`: they are out of date with it.
#[must_use]
pub fn followers_of(doc: &Document, stale: &[u64]) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .map(|object| object.id)
        .filter(|&id| {
            doc.opo_object(id)
                .and_then(|o| o.follows)
                .is_some_and(|followed| stale.contains(&followed))
        })
        .collect()
}

/// Puts wall `id`'s top line into its run `values`: the line it takes now (`tops`), or else the one
/// it keeps from before, when its object is gone.
pub fn with_top(
    doc: &Document,
    id: u64,
    tops: &[(u64, Option<Vec<Point>>)],
    values: &mut serde_json::Map<String, Value>,
) {
    let line = tops
        .iter()
        .find(|(wall, _)| *wall == id)
        .and_then(|(_, line)| line.clone())
        .or_else(|| kept(doc, id));
    if let Some(line) = line {
        values.insert(TOP_LINE.to_owned(), serde_json::json!(line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    /// A slab over x 0..`to`, y -500..500, its underside at `z`, 300 mm thick.
    fn slab(to: f64, z: f64) -> Body {
        Body::cuboid([-1000.0, -500.0, z], [to + 1000.0, 1000.0, 300.0]).unwrap()
    }

    /// The heights of a top line, in mm, from its OPO metres.
    fn heights_mm(line: &[Point]) -> Vec<f64> {
        line.iter().map(|p| p[1] * MM).collect()
    }

    #[test]
    fn a_flat_slab_above_gives_a_flat_top_at_its_underside() {
        let line = top_line_under(
            &[slab(5000.0, 3000.0)],
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            2700.0,
        )
        .expect("a line");
        assert!((line[0][0]).abs() < 1e-9, "starts at the wall start");
        assert!(
            (line.last().unwrap()[0] - 4.0).abs() < 1e-9,
            "ends at the wall end"
        );
        for h in heights_mm(&line) {
            assert!((h - 3000.0).abs() < 1.0, "{h}");
        }
    }

    #[test]
    fn a_slab_over_part_of_the_wall_leaves_the_rest_at_its_own_height() {
        // The slab covers x from 2000 mm on: its underside 2400 mm, the wall's own 3000 mm before.
        let part = Body::cuboid([2000.0, -500.0, 2400.0], [4000.0, 1000.0, 300.0]).unwrap();
        let line =
            top_line_under(&[part], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 3000.0).expect("a line");
        let heights = heights_mm(&line);
        assert!((heights[0] - 3000.0).abs() < 1.0, "{heights:?}");
        assert!(
            (heights.last().unwrap() - 2400.0).abs() < 1.0,
            "{heights:?}"
        );
    }

    #[test]
    fn a_pitched_underside_is_followed_along_the_wall() {
        // A roof whose underside runs from 3000 mm at x = 0 up to 3500 mm at x = 4000 mm.
        let profile = Curve::polyline(
            vec![
                [0.0, -500.0, 3000.0],
                [4000.0, -500.0, 3500.0],
                [4000.0, -500.0, 3800.0],
                [0.0, -500.0, 3300.0],
            ],
            true,
        )
        .unwrap();
        let roof = Body::extruded(&[profile], [0.0, 1.0, 0.0], 1000.0, true).unwrap();
        let line =
            top_line_under(&[roof], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 3000.0).expect("a line");
        let heights = heights_mm(&line);
        assert!((heights[0] - 3000.0).abs() < 60.0, "{heights:?}");
        assert!(
            (heights.last().unwrap() - 3500.0).abs() < 60.0,
            "{heights:?}"
        );
        let middle = heights[heights.len() / 2];
        assert!((middle - 3250.0).abs() < 60.0, "{middle}");
    }

    #[test]
    fn a_wall_with_no_length_has_no_line() {
        assert!(top_line_under(&[slab(5000.0, 3000.0)], [0.0; 3], [0.0; 3], 3000.0).is_none());
    }

    #[test]
    fn a_wall_keeps_its_last_line_when_the_object_is_gone() {
        use curva_document::opo::OpoObject;
        use curva_document::opo::TOP_LINE;
        let mut doc = Document::default();
        let last = vec![[0.0, 2.4, 0.0], [4.0, 2.4, 0.0]];
        let wall = doc.add_opo(
            OpoObject::new(crate::walls::WALL_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]])
                .with_input(TOP_LINE, last.clone()),
        );
        doc.edit_opo(wall, |o| o.follows = Some(987_654));
        assert_eq!(line_for(&doc, wall, 1.0), None, "the object is not there");
        assert_eq!(kept(&doc, wall), Some(last), "the last line stays");
    }

    #[test]
    fn a_wall_cannot_follow_itself_or_an_opening_in_it() {
        use curva_document::opo::{Host, OpoObject};
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new(crate::walls::WALL_TYPE));
        let door = doc.add_opo(OpoObject::new("door").hosted(Host::new(wall, 1000.0)));
        assert!(!can_follow(&doc, wall, wall), "not itself");
        assert!(!can_follow(&doc, wall, door), "not an opening in it");
        let other = doc.add_opo(OpoObject::new(crate::walls::WALL_TYPE));
        assert!(can_follow(&doc, wall, other));
    }
}
