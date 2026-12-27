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

/// The outline, holes and cutter of a piece as flat rings, for the inside tests.
struct Rings {
    outline: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
    cutter: Vec<[f64; 2]>,
}

impl Rings {
    fn new(outline: &[Point], holes: &[Vec<Point>], cutter: &[Point]) -> Self {
        let flat =
            |points: &[Point]| -> Vec<[f64; 2]> { points.iter().map(|p| [p[0], p[1]]).collect() };
        Self {
            outline: flat(outline),
            holes: holes.iter().map(|h| flat(h)).collect(),
            cutter: flat(cutter),
        }
    }

    /// Whether a point lies in the piece: inside its outline and in none of its holes.
    fn in_slab(&self, p: [f64; 2]) -> bool {
        inside_ring(p, &self.outline) && !self.holes.iter().any(|h| inside_ring(p, h))
    }

    fn in_cutter(&self, p: [f64; 2]) -> bool {
        inside_ring(p, &self.cutter)
    }

    /// Whether a pick shows the curve changes the piece: inside both where subtracting, or inside
    /// the curve but not the piece where adding.
    fn changes(&self, keep: Keep, p: [f64; 2]) -> bool {
        match keep {
            Keep::Subtract => self.in_slab(p) && self.in_cutter(p),
            Keep::Add => self.in_cutter(p) && !self.in_slab(p),
        }
    }

    /// Whether a pick is kept: inside the piece and outside the curve where subtracting, or inside
    /// either where adding.
    fn kept(&self, keep: Keep, p: [f64; 2]) -> bool {
        match keep {
            Keep::Subtract => self.in_slab(p) && !self.in_cutter(p),
            Keep::Add => self.in_slab(p) || self.in_cutter(p),
        }
    }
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
    let rings = Rings::new(&outline, &holes, cutter);
    let height = outline.first().map_or(0.0, |p| p[2]);

    // Subtract with a curve wholly inside the piece, crossing neither its edge nor a hole, is a hole.
    // A failed crossings check is refused for a subtract, rather than read as no crossings.
    let crossing = match (crossings(&outer, &cutter_curve), keep == Keep::Subtract) {
        (Ok(found), _) => found,
        (Err(e), true) => return Err(Message::with("error.geometry", vec![e.to_string()])),
        (Err(_), false) => Vec::new(),
    };
    if keep == Keep::Subtract
        && crossing.is_empty()
        && cutter.iter().all(|p| rings.in_slab([p[0], p[1]]))
        && !meets_a_hole(
            &hole_curves,
            &rings.holes,
            cutter,
            &cutter_curve,
            &rings.cutter,
        )?
    {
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
    let picks = face_picks(&curves, size * 1e-4).map_err(|e| match e {
        RegionError::Outside => Message::new("error.slabsubtract.outside"),
        RegionError::Join(e) => Message::with("error.geometry", vec![e.to_string()]),
    })?;
    if !picks.iter().any(|p| rings.changes(keep, [p[0], p[1]])) {
        return Ok(None);
    }
    let kept: Vec<Point> = picks
        .into_iter()
        .filter(|p| rings.kept(keep, [p[0], p[1]]))
        .collect();
    replace_with_faces(object, height, &curves, &kept, keep).map(Some)
}

/// The pieces that the kept faces of a cut make, each with the settings of the piece it came from.
fn replace_with_faces(
    object: &OpoObject,
    height: f64,
    curves: &Vec<Curve>,
    kept: &Vec<Point>,
    keep: Keep,
) -> Result<Cut, Message> {
    let plane = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let groups = regions(curves, kept, plane, false).map_err(|e| match e {
        RegionError::Outside => Message::new("error.slabsubtract.outside"),
        RegionError::Join(e) => Message::with("error.geometry", vec![e.to_string()]),
    })?;
    let faces = distinct(groups);
    if keep == Keep::Add && faces.len() > 1 {
        return Err(Message::new("error.slabadd.apart"));
    }
    let add = faces
        .iter()
        .filter_map(|face| slab_from(object, face, height))
        .collect();
    Ok(Cut::Replace { add })
}

/// Whether a cutter meets one of a piece's holes: it crosses the hole's edge, or lies over it.
fn meets_a_hole(
    hole_curves: &[Curve],
    ring_holes: &[Vec<[f64; 2]>],
    cutter: &[Point],
    cutter_curve: &Curve,
    ring_cutter: &Vec<[f64; 2]>,
) -> Result<bool, Message> {
    for (hole, ring) in hole_curves.iter().zip(ring_holes) {
        let crosses = crossings(hole, cutter_curve)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if !crosses.is_empty()
            || ring.iter().any(|p| inside_ring(*p, ring_cutter))
            || cutter.iter().any(|p| inside_ring([p[0], p[1]], ring))
        {
            return Ok(true);
        }
    }
    Ok(false)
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
