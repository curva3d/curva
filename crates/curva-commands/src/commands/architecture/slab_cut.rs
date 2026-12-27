//! Cutting a slab by a closed curve, for `SlabSubtract` and `SlabAdd`. The faces that the slab's
//! outline and the curve make are found by the shared outline join, and each face kept becomes a
//! slab of its own, with the same style, level and layers as the slab it came from.

use crate::Message;
use curva_architecture::slabs::{self, BOUNDARY};
use curva_document::opo::OpoObject;
use curva_document::outline_join::{RegionError, face_picks, inside_ring, regions};
use curva_kernel::{Curve, Point, crossings};

/// Which faces to keep: inside the slab and outside the curve, or inside either.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    Subtract,
    Add,
}

/// What a cut of one piece does.
pub(crate) enum Cut {
    /// The curve lies wholly inside the piece and meets none of its holes: it becomes a hole in place.
    Hole(Vec<Point>),
    /// The piece is replaced by these pieces (none when it is used up).
    Replace { add: Vec<OpoObject> },
}

/// The cut of one piece of a slab by `cutter`, or `None` when the curve changes nothing there.
pub(crate) fn cut_piece(
    object: &OpoObject,
    cutter: &[Point],
    keep: Keep,
) -> Result<Option<Cut>, Message> {
    let Some(outline) = object.inputs.get(BOUNDARY).cloned() else {
        return Ok(None);
    };
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let closed = |points: &[Point]| {
        Curve::polyline(points.to_vec(), true)
            .map_err(|_| Message::new("error.slabsubtract.closed"))
    };
    let outer = closed(&outline)?;
    let hole_curves = holes
        .iter()
        .map(|h| closed(h))
        .collect::<Result<Vec<_>, _>>()?;
    let cutter_curve = closed(cutter)?;

    let flat =
        |points: &[Point]| -> Vec<[f64; 2]> { points.iter().map(|p| [p[0], p[1]]).collect() };
    let ring_outline = flat(&outline);
    let ring_holes: Vec<Vec<[f64; 2]>> = holes.iter().map(|h| flat(h)).collect();
    let ring_cutter = flat(cutter);
    let in_slab = |p: [f64; 2]| {
        inside_ring(p, &ring_outline) && !ring_holes.iter().any(|h| inside_ring(p, h))
    };
    let in_cutter = |p: [f64; 2]| inside_ring(p, &ring_cutter);

    // Subtract with a curve wholly inside the piece, crossing neither its edge nor a hole, is a hole.
    let crossing = crossings(&outer, &cutter_curve).unwrap_or_default();
    if keep == Keep::Subtract
        && crossing.is_empty()
        && cutter.iter().all(|p| in_slab([p[0], p[1]]))
        && !meets_a_hole(
            &hole_curves,
            &ring_holes,
            cutter,
            &cutter_curve,
            &ring_cutter,
        )
    {
        let height = outline.first().map_or(0.0, |p| p[2]);
        return Ok(Some(Cut::Hole(
            cutter.iter().map(|p| [p[0], p[1], height]).collect(),
        )));
    }

    let mut curves = vec![outer];
    curves.extend(hole_curves);
    curves.push(cutter_curve);
    let size = outline
        .iter()
        .chain(cutter)
        .fold(0.0_f64, |m, p| m.max(p[0].abs()).max(p[1].abs()))
        .max(1.0);
    let picks = face_picks(&curves, size * 1e-4);

    // Whether the curve changes the piece at all: a pick inside both where subtracting, or inside
    // the curve but not the piece where adding.
    let changes = picks.iter().any(|p| {
        let q = [p[0], p[1]];
        match keep {
            Keep::Subtract => in_slab(q) && in_cutter(q),
            Keep::Add => in_cutter(q) && !in_slab(q),
        }
    });
    if !changes {
        return Ok(None);
    }
    let kept: Vec<Point> = picks
        .into_iter()
        .filter(|p| {
            let q = [p[0], p[1]];
            match keep {
                Keep::Subtract => in_slab(q) && !in_cutter(q),
                Keep::Add => in_slab(q) || in_cutter(q),
            }
        })
        .collect();
    let plane = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let groups = regions(&curves, &kept, plane, false).map_err(|e| match e {
        RegionError::Outside => Message::new("error.slabsubtract.outside"),
        RegionError::Join(e) => Message::with("error.geometry", vec![e.to_string()]),
    })?;
    let faces = distinct(groups);
    if keep == Keep::Add && faces.len() > 1 {
        return Err(Message::new("error.slabadd.apart"));
    }
    let height = outline.first().map_or(0.0, |p| p[2]);
    let add = faces
        .iter()
        .filter_map(|face| slab_from(object, face, height))
        .collect();
    Ok(Some(Cut::Replace { add }))
}

/// Whether a cutter meets one of a piece's holes: it crosses the hole's edge, or lies over it.
fn meets_a_hole(
    hole_curves: &[Curve],
    ring_holes: &[Vec<[f64; 2]>],
    cutter: &[Point],
    cutter_curve: &Curve,
    ring_cutter: &Vec<[f64; 2]>,
) -> bool {
    hole_curves.iter().zip(ring_holes).any(|(hole, ring)| {
        !crossings(hole, cutter_curve).unwrap_or_default().is_empty()
            || ring.iter().any(|p| inside_ring(*p, ring_cutter))
            || cutter.iter().any(|p| inside_ring([p[0], p[1]], ring))
    })
}

/// Each face once: one per region, keyed by its outer outline's box, so faces that touch at a
/// corner or have equal areas are not mistaken for one another.
pub(super) fn distinct(groups: Vec<Vec<Curve>>) -> Vec<Vec<Curve>> {
    let mut seen: Vec<[i64; 4]> = Vec::new();
    let mut faces = Vec::new();
    for group in groups {
        let Some(outer) = group.iter().max_by(|a, b| {
            area(a)
                .abs()
                .partial_cmp(&area(b).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            continue;
        };
        let Ok(points) = outer.sample() else {
            continue;
        };
        let key = bounds(&points);
        if !seen.contains(&key) {
            seen.push(key);
            faces.push(group);
        }
    }
    faces
}

fn bounds(points: &[Point]) -> [i64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in points {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    b.map(|v| (v * 10.0).round() as i64)
}

/// The signed area of a closed curve in plan, by the shoelace formula over its samples.
fn area(curve: &Curve) -> f64 {
    let Ok(points) = curve.sample() else {
        return 0.0;
    };
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// A copy of `object` whose outline is the face's outer curve and whose holes are its inner ones.
fn slab_from(object: &OpoObject, face: &[Curve], height: f64) -> Option<OpoObject> {
    let outer = face.iter().max_by(|a, b| {
        area(a)
            .abs()
            .partial_cmp(&area(b).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    let mut shape = object.clone();
    shape
        .inputs
        .retain(|key, _| key != BOUNDARY && !key.starts_with("hole"));
    shape
        .inputs
        .insert(BOUNDARY.to_owned(), ring_at(outer, height)?);
    let mut n = 0;
    for inner in face.iter().filter(|c| !std::ptr::eq(*c, outer)) {
        shape.inputs.insert(slabs::hole(n), ring_at(inner, height)?);
        n += 1;
    }
    Some(shape)
}

/// The curve's samples at the given height, without a repeated closing corner.
fn ring_at(curve: &Curve, height: f64) -> Option<Vec<Point>> {
    let mut points: Vec<Point> = curve.sample().ok()?;
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    Some(points.into_iter().map(|p| [p[0], p[1], height]).collect())
}
