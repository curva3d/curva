//! A profile the designer draws for a column or a beam (`ProfileFromCurve`). This module checks
//! the closed curve that gives it and works out its area and volume.
//!
//! Points come in the model's unit. `tolerance` is in the same unit (the caller converts a
//! millimetre into it), and `unit` is the model's unit in millimetres, as in `members`. Areas
//! come out in square millimetres and volumes in cubic millimetres.

use geo::{Area, Coord, LineString, Polygon};

/// A 3D point in the model's unit.
pub type Point3 = [f64; 3];
/// A 2D point in the profile's own plane, in the model's unit.
pub type Point2 = [f64; 2];

/// Why a curve cannot be a profile. Each reason has a locale key for its wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Fewer than three distinct points, or no three points that are not in one line.
    TooFewPoints,
    /// The curve does not close: its first and last points differ.
    Open,
    /// The points do not lie in one plane.
    NotFlat,
    /// Two sides of the curve cross each other.
    SelfCrossing,
    /// Not exactly one outline: the curves must be one outline with the curves inside it as holes.
    NotOneOutline,
    /// A curve that is not a polyline (its corners are not known).
    NotPolyline,
    /// A curve that cannot be moved into the profile's plane or drawn.
    Unreadable,
}

impl Refusal {
    /// The locale key of this reason, in `crates/curva-commands/locales/en.txt`.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Refusal::TooFewPoints => "error.profile_too_few",
            Refusal::Open => "error.profile_open",
            Refusal::NotFlat => "error.profile_not_flat",
            Refusal::SelfCrossing => "error.profile_self_crossing",
            Refusal::NotOneOutline => "error.profile_one_outline",
            Refusal::NotPolyline => "error.profile_not_polyline",
            Refusal::Unreadable => "error.profile_unreadable",
        }
    }
}

pub(crate) fn sub(a: Point3, b: Point3) -> Point3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: Point3, b: Point3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Point3, b: Point3) -> Point3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn length(a: Point3) -> f64 {
    dot(a, a).sqrt()
}

/// Drops each point that repeats the one before it (within `tolerance`).
pub(crate) fn without_repeats(points: &[Point3], tolerance: f64) -> Vec<Point3> {
    let mut out: Vec<Point3> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_none_or(|q| length(sub(*p, *q)) > tolerance) {
            out.push(*p);
        }
    }
    out
}

/// The plane through the points, as a point on it and its normal (not unit length), or `None`
/// when the points are all in one line. The normal is the largest cross product of the first
/// side with each other point, so a short or thin first side cannot hide the plane.
pub(crate) fn plane(points: &[Point3], tolerance: f64) -> Option<(Point3, Point3)> {
    let origin = points[0];
    let side = sub(points[1], origin);
    let mut normal: Point3 = [0.0; 3];
    for p in &points[2..] {
        let n = cross(side, sub(*p, origin));
        if length(n) > length(normal) {
            normal = n;
        }
    }
    (length(normal) > tolerance * length(side)).then_some((origin, normal))
}

/// Coordinates of each point in the plane's own frame: along the first side, and across it.
pub(crate) fn frame(points: &[Point3], origin: Point3, normal: Point3) -> Vec<Point2> {
    let along = sub(points[1], origin);
    let along = along.map(|c| c / length(along));
    let across = cross(normal, along);
    let across = across.map(|c| c / length(across));
    points
        .iter()
        .map(|p| {
            let d = sub(*p, origin);
            [dot(d, along), dot(d, across)]
        })
        .collect()
}

/// The turn of `c` as seen from the line `a` to `b`: positive on one side, negative on the
/// other, and zero (within `eps`) on the line.
fn turn(a: Point2, b: Point2, c: Point2, eps: f64) -> f64 {
    let v = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if v.abs() <= eps { 0.0 } else { v }
}

/// Whether `p` lies within the box of the segment `a` to `b` (used once `p` is on its line).
fn in_box(a: Point2, b: Point2, p: Point2) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

/// Whether the segments `a`–`b` and `c`–`d` meet, touching included.
fn meet(a: Point2, b: Point2, c: Point2, d: Point2, eps: f64) -> bool {
    let (d1, d2) = (turn(c, d, a, eps), turn(c, d, b, eps));
    let (d3, d4) = (turn(a, b, c, eps), turn(a, b, d, eps));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    (d1 == 0.0 && in_box(c, d, a))
        || (d2 == 0.0 && in_box(c, d, b))
        || (d3 == 0.0 && in_box(a, b, c))
        || (d4 == 0.0 && in_box(a, b, d))
}

/// Whether any two sides that are not next to each other meet.
pub(crate) fn crosses_itself(pts: &[Point2], eps: f64) -> bool {
    let n = pts.len();
    (0..n).any(|i| {
        ((i + 2)..n)
            .filter(|&j| !(i == 0 && j == n - 1))
            .any(|j| meet(pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n], eps))
    })
}

/// Checks a curve given as points in order and returns its outline in the plane's own 2D frame.
/// `closed` says whether the curve itself is closed: a list of points cannot tell that alone,
/// since the last point of a closed curve need not repeat the first. The closing point may be
/// left out or repeated.
///
/// # Errors
///
/// [`Refusal`] for a curve that is open, not flat, crosses itself, or has too few points.
pub fn check_loop(points: &[Point3], closed: bool, tolerance: f64) -> Result<Vec<Point2>, Refusal> {
    if !closed {
        return Err(Refusal::Open);
    }
    if points.len() < 3 {
        return Err(Refusal::TooFewPoints);
    }
    let mut pts = without_repeats(points, tolerance);
    if pts.len() >= 2 && length(sub(pts[0], pts[pts.len() - 1])) <= tolerance {
        pts.pop();
    }
    if pts.len() < 3 {
        return Err(Refusal::TooFewPoints);
    }
    let (origin, normal) = plane(&pts, tolerance).ok_or(Refusal::TooFewPoints)?;
    let unit_normal = normal.map(|c| c / length(normal));
    if pts
        .iter()
        .any(|p| dot(sub(*p, origin), unit_normal).abs() > tolerance)
    {
        return Err(Refusal::NotFlat);
    }
    let flat = frame(&pts, origin, normal);
    // The turns are cross products of lengths, so the zero band is the tolerance squared.
    if crosses_itself(&flat, tolerance * tolerance) {
        return Err(Refusal::SelfCrossing);
    }
    Ok(flat)
}

/// The area of a profile in the model's unit squared: its outline less its holes. The outline and
/// each hole are closed by their own first point when that is not already given.
#[must_use]
pub fn area(outer: &[Point2], holes: &[Vec<Point2>]) -> f64 {
    let exterior = ring(outer);
    let interiors = holes.iter().map(|h| ring(h)).collect();
    Polygon::new(exterior, interiors).unsigned_area()
}

/// A ring of points as a closed line string.
fn ring(points: &[Point2]) -> LineString<f64> {
    let mut coords: Vec<Coord<f64>> = points.iter().map(|p| Coord { x: p[0], y: p[1] }).collect();
    if let (Some(first), Some(last)) = (coords.first().copied(), coords.last().copied())
        && first != last
    {
        coords.push(first);
    }
    LineString::new(coords)
}

/// A model area converted to square millimetres, for a model whose unit is `unit` millimetres.
#[must_use]
pub fn area_mm2(area_in_model: f64, unit: f64) -> f64 {
    area_in_model * unit * unit
}

/// The volume of a profile swept along a length, in cubic millimetres. `area_mm2` is in square
/// millimetres and `length_mm` in millimetres.
#[must_use]
pub fn volume_mm3(area_mm2: f64, length_mm: f64) -> f64 {
    area_mm2 * length_mm
}

/// The centre of the box around the outline: the default base point of a profile.
#[must_use]
pub fn bounding_centre(outline: &[Point2]) -> Point2 {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in outline {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    if lo[0] > hi[0] {
        return [0.0, 0.0];
    }
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The L shape of the worked example, in millimetres, in the plane z = 0. Its legs are
    /// 300 mm long and 50 mm thick, so its area is 300 × 50 + 250 × 50 = 27 500 mm².
    fn l_mm() -> Vec<Point3> {
        vec![
            [0.0, 0.0, 0.0],
            [300.0, 0.0, 0.0],
            [300.0, 50.0, 0.0],
            [50.0, 50.0, 0.0],
            [50.0, 300.0, 0.0],
            [0.0, 300.0, 0.0],
        ]
    }

    fn scaled(points: &[Point3], by: f64) -> Vec<Point3> {
        points.iter().map(|p| p.map(|c| c * by)).collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn an_l_shape_in_millimetres_has_its_hand_worked_area_and_volume() {
        // Area 27 500 mm² (above). Swept 50 mm: volume 27 500 × 50 = 1 375 000 mm³.
        let outline = check_loop(&l_mm(), true, 0.001).expect("the L is a closed flat curve");
        let a = area_mm2(area(&outline, &[]), 1.0);
        assert!(close(a, 27_500.0), "area {a}");
        assert!(close(volume_mm3(a, 50.0), 1_375_000.0));
    }

    #[test]
    fn the_same_l_in_a_metre_model_has_the_same_area_and_volume_in_mm() {
        // Points in metres (0.3 m legs), unit 1000 mm. Tolerance 0.001 mm = 0.000001 m.
        let outline = check_loop(&scaled(&l_mm(), 0.001), true, 0.000_001).expect("the L is valid");
        let a = area_mm2(area(&outline, &[]), 1000.0);
        assert!(close(a, 27_500.0), "area {a}");
        // The sweep is 0.05 m = 50 mm long.
        assert!(close(volume_mm3(a, 50.0), 1_375_000.0));
    }

    #[test]
    fn a_flat_curve_in_a_vertical_plane_is_checked_in_its_own_plane() {
        // The same L with its y and z swapped round: it lies in the plane y = 0.
        let upright: Vec<Point3> = l_mm().iter().map(|p| [p[0], 0.0, p[1]]).collect();
        let outline =
            check_loop(&upright, true, 0.001).expect("a flat curve in any plane is valid");
        assert!(close(area_mm2(area(&outline, &[]), 1.0), 27_500.0));
    }

    #[test]
    fn a_hole_is_taken_away_from_the_outline() {
        // 300 × 300 mm square less a 100 × 100 mm hole: 90 000 − 10 000 = 80 000 mm².
        let square = [[0.0, 0.0], [300.0, 0.0], [300.0, 300.0], [0.0, 300.0]];
        let hole = vec![
            [100.0, 100.0],
            [200.0, 100.0],
            [200.0, 200.0],
            [100.0, 200.0],
        ];
        assert!(close(area(&square, &[hole]), 80_000.0));
    }

    #[test]
    fn an_open_curve_is_refused() {
        // The same points, but the curve is not closed.
        assert_eq!(check_loop(&l_mm(), false, 0.001), Err(Refusal::Open));
    }

    #[test]
    fn a_curve_that_crosses_itself_is_refused() {
        // A bow tie: its sides from (0,0) to (100,100) and from (100,0) to (0,100) cross.
        let bow = [
            [0.0, 0.0, 0.0],
            [100.0, 100.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 100.0, 0.0],
        ];
        assert_eq!(check_loop(&bow, true, 0.001), Err(Refusal::SelfCrossing));
    }

    #[test]
    fn a_curve_out_of_its_plane_is_refused_as_not_flat() {
        // The last corner is 100 mm above the other three.
        let bent = [
            [0.0, 0.0, 0.0],
            [300.0, 0.0, 0.0],
            [300.0, 300.0, 0.0],
            [0.0, 300.0, 100.0],
        ];
        assert_eq!(check_loop(&bent, true, 0.001), Err(Refusal::NotFlat));
    }

    #[test]
    fn two_points_or_points_in_one_line_are_too_few() {
        assert_eq!(
            check_loop(&[[0.0; 3], [1.0, 0.0, 0.0]], true, 0.001),
            Err(Refusal::TooFewPoints)
        );
        let line = [[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        assert_eq!(check_loop(&line, true, 0.001), Err(Refusal::TooFewPoints));
    }

    #[test]
    fn a_repeated_closing_point_is_not_a_second_corner() {
        let mut closed = l_mm();
        closed.push(closed[0]);
        let outline =
            check_loop(&closed, true, 0.001).expect("the L closed by repeating its first point");
        assert_eq!(outline.len(), 6);
    }

    #[test]
    fn the_default_base_point_is_the_centre_of_the_box() {
        let outline = check_loop(&l_mm(), true, 0.001).expect("the L is valid");
        assert_eq!(bounding_centre(&outline), [150.0, 150.0]);
    }
}
