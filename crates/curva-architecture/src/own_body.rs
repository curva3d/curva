//! The solid of a column or a beam whose profile the designer drew (`own_profiles`). Curva makes
//! it itself: the closed outline with its holes, placed in the plane across the member's axis at
//! its first point (the profile's base point lands there), and extruded along the axis to the
//! second point. OPO is not asked for it.
//!
//! The profile is in millimetres; points and lengths are in the model's unit, and `unit` is that
//! unit in millimetres, as in `members`. Roll, justification and the ends of the member are not
//! applied here: the library profiles' functions take them, and this body will go through them
//! when OPO takes a profile of its own.

use crate::walls::{WallError, failed};
use curva_document::{OwnProfile, ProfileCurve};
use curva_kernel::{Body, Curve, Point};
use serde_json::{Map, Value};

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: Point, by: f64) -> Point {
    a.map(|c| c * by)
}

fn norm(a: Point) -> f64 {
    dot(a, a).sqrt()
}

/// The unit vector along `a`, or `None` when `a` is too short to have a direction.
fn unit(a: Point) -> Option<Point> {
    let n = norm(a);
    (n > 1e-12).then(|| scale(a, 1.0 / n))
}

/// The two directions across a member running along `axis` (a unit vector): `v` is as close to
/// up as the axis allows, and `u` is `v` turned to the axis, so `(u, v, axis)` is right-handed.
/// A vertical member takes the X direction for `v`.
fn across(axis: Point) -> Option<(Point, Point)> {
    let up = [0.0, 0.0, 1.0];
    let reference = if norm(cross(axis, up)) > 1e-9 {
        up
    } else {
        [1.0, 0.0, 0.0]
    };
    let v = unit(add(reference, scale(axis, -dot(reference, axis))))?;
    let u = cross(v, axis);
    Some((u, v))
}

/// A closed loop of the profile's plane, placed in the model as the curve it was picked as (a
/// circle stays a circle): the plane's point `(x, y)` in millimetres goes to
/// `origin + u (x - base) / unit + v (y - base) / unit`, where `unit` is the model's unit in mm.
fn loop_curve(
    ring: &ProfileCurve,
    base: [f64; 2],
    frame: (Point, Point, Point),
    unit_mm: f64,
) -> Result<Curve, WallError> {
    let (u, v, origin) = frame;
    let (bx, by) = (base[0] / unit_mm, base[1] / unit_mm);
    let offset = add(origin, add(scale(u, -bx), scale(v, -by)));
    let row = |p: Point, w: f64| [p[0], p[1], p[2], w];
    let map = [
        row(scale(u, 1.0 / unit_mm), 0.0),
        row(scale(v, 1.0 / unit_mm), 0.0),
        row([0.0; 3], 0.0),
        row(offset, 1.0),
    ];
    ring.curve().mapped_affine_keeping_kind(map).map_err(failed)
}

/// The anchor of the profile in its own plane, in millimetres. A justification that is centred
/// (or not given) anchors at the base point; `left`, `right`, `bottom` or `top` anchor at that
/// side of the outline's box, so that side sits on the member's axis.
fn anchor(profile: &OwnProfile, values: &Map<String, Value>) -> [f64; 2] {
    let Some((low, high)) = profile.outline.bounds() else {
        return profile.base;
    };
    let pick =
        |key: &str, low: f64, high: f64, base: f64| match values.get(key).and_then(Value::as_str) {
            Some("left" | "bottom") => low,
            Some("right" | "top") => high,
            _ => base,
        };
    [
        pick("justification_h", low[0], high[0], profile.base[0]),
        pick("justification_v", low[1], high[1], profile.base[1]),
    ]
}

/// The solids of a member with no roll or justification of its own: its profile's base point on
/// its first point. See [`solids_with`].
///
/// # Errors
///
/// As [`solids_with`].
pub fn solids(
    profile: &OwnProfile,
    points: [Point; 2],
    unit_mm: f64,
) -> Result<Vec<Body>, WallError> {
    solids_with(profile, points, unit_mm, &Map::new())
}

/// The solids of a member along `points` (its two points in the model's unit) with the profile
/// `profile`, in the model's unit. `values` are the member's own settings: `roll` turns the
/// profile about the axis, in degrees, and `justification_h` and `justification_v` anchor it
/// (see [`anchor`]).
///
/// # Errors
///
/// When the two points are the same, or the solid cannot be made.
pub fn solids_with(
    profile: &OwnProfile,
    points: [Point; 2],
    unit_mm: f64,
    values: &Map<String, Value>,
) -> Result<Vec<Body>, WallError> {
    let axis_vector = add(points[1], scale(points[0], -1.0));
    let length = norm(axis_vector);
    let axis = unit(axis_vector)
        .ok_or_else(|| WallError("a member's path needs two different points".to_owned()))?;
    let (u0, v0) = across(axis)
        .ok_or_else(|| WallError("the member has no direction across it".to_owned()))?;
    let roll = values
        .get("roll")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .to_radians();
    let (c, s) = (roll.cos(), roll.sin());
    let u = add(scale(u0, c), scale(v0, s));
    let v = add(scale(u0, -s), scale(v0, c));
    let anchor = anchor(profile, values);
    let mut loops = vec![loop_curve(
        &profile.outline,
        anchor,
        (u, v, points[0]),
        unit_mm,
    )?];
    for hole in &profile.holes {
        loops.push(loop_curve(hole, anchor, (u, v, points[0]), unit_mm)?);
    }
    let body = Body::extruded(&loops, axis, length, true).map_err(failed)?;
    Ok(vec![body])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The L of the worked example: legs 300 mm long and 50 mm thick, so 27 500 mm² in all.
    fn l_profile(base: [f64; 2]) -> OwnProfile {
        OwnProfile {
            id: 1,
            name: "L".to_owned(),
            outline: poly(&[
                [0.0, 0.0],
                [300.0, 0.0],
                [300.0, 50.0],
                [50.0, 50.0],
                [50.0, 300.0],
                [0.0, 300.0],
            ]),
            holes: Vec::new(),
            base,
        }
    }

    /// A closed polyline of the profile's plane, in millimetres.
    fn poly(points: &[[f64; 2]]) -> ProfileCurve {
        ProfileCurve::from_points(points, true).expect("a polyline")
    }

    #[test]
    fn a_round_column_stays_round_and_has_its_circle_volume() {
        // A circle of radius 100 mm: its area is pi x 100^2, and 3 000 mm of it is
        // pi x 100^2 x 3000 = 94 247 780 mm3, checked within 0.01 per cent.
        let round = OwnProfile {
            id: 3,
            name: "Round".to_owned(),
            outline: ProfileCurve::new(
                curva_kernel::Curve::circle([0.0, 0.0, 0.0], 100.0).expect("a circle"),
            )
            .expect("in the plane"),
            holes: Vec::new(),
            base: [0.0, 0.0],
        };
        let bodies = solids(&round, [[0.0; 3], [0.0, 0.0, 3000.0]], 1.0).expect("a solid");
        let frame = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0; 3]);
        let placed = loop_curve(&round.outline, [0.0, 0.0], frame, 1.0).expect("a loop");
        assert!(matches!(placed, Curve::Circle { .. }), "the loop is kept as a circle");
        let expected = std::f64::consts::PI * 100.0 * 100.0 * 3000.0;
        assert!(
            (volume(&bodies) - expected).abs() / expected < 1e-4,
            "{}",
            volume(&bodies)
        );
    }

    fn volume(bodies: &[Body]) -> f64 {
        bodies.iter().map(|b| b.volume().expect("a solid")).sum()
    }

    #[test]
    fn an_l_column_in_millimetres_is_its_area_times_its_height() {
        // 27 500 mm² × 3 000 mm = 82 500 000 mm³.
        let bodies = solids(
            &l_profile([150.0, 150.0]),
            [[0.0; 3], [0.0, 0.0, 3000.0]],
            1.0,
        )
        .expect("the L makes a solid");
        assert!(
            (volume(&bodies) - 82_500_000.0).abs() < 1.0,
            "{}",
            volume(&bodies)
        );
    }

    #[test]
    fn the_same_column_in_a_metre_model_is_the_same_volume_in_metres() {
        // Path of 3 m in metres; the profile stays in millimetres. 0.0275 m² × 3 m = 0.0825 m³.
        let bodies = solids(
            &l_profile([150.0, 150.0]),
            [[0.0; 3], [0.0, 0.0, 3.0]],
            1000.0,
        )
        .expect("the L makes a solid");
        assert!(
            (volume(&bodies) - 0.0825).abs() < 1e-9,
            "{}",
            volume(&bodies)
        );
    }

    #[test]
    fn a_hole_is_cut_out_of_the_extrusion() {
        // 300 × 300 mm square less a 100 × 100 mm hole: 80 000 mm², over 3 000 mm.
        let mut square = l_profile([150.0, 150.0]);
        square.outline = poly(&[[0.0, 0.0], [300.0, 0.0], [300.0, 300.0], [0.0, 300.0]]);
        square.holes = vec![poly(&[
            [100.0, 100.0],
            [200.0, 100.0],
            [200.0, 200.0],
            [100.0, 200.0],
        ])];
        let bodies = solids(&square, [[0.0; 3], [0.0, 0.0, 3000.0]], 1.0).expect("a solid");
        assert!(
            (volume(&bodies) - 240_000_000.0).abs() < 1.0,
            "{}",
            volume(&bodies)
        );
    }

    #[test]
    fn a_base_point_at_the_first_point_puts_the_profile_centre_on_the_path() {
        // The base is the centre of the L's box: its box is then 150 mm either side of the axis.
        let bodies = solids(
            &l_profile([150.0, 150.0]),
            [[0.0; 3], [0.0, 0.0, 3000.0]],
            1.0,
        )
        .expect("a solid");
        let (low, high) = curva_document::Shape::Body(bodies[0].clone())
            .bounds()
            .expect("a box");
        assert!(
            (low[0] + 150.0).abs() < 1e-6 && (high[0] - 150.0).abs() < 1e-6,
            "{low:?} {high:?}"
        );
        assert!(
            (low[2]).abs() < 1e-6 && (high[2] - 3000.0).abs() < 1e-6,
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_quarter_turn_of_roll_swaps_the_width_and_depth_of_a_bar() {
        // A 300 × 50 mm bar standing on its base at its centre, rolled 90°: 300 mm along world x, where unrolled it runs along y.
        let bar = OwnProfile {
            id: 2,
            name: "Bar".to_owned(),
            outline: poly(&[[0.0, 0.0], [300.0, 0.0], [300.0, 50.0], [0.0, 50.0]]),
            holes: Vec::new(),
            base: [150.0, 25.0],
        };
        let mut values = Map::new();
        values.insert("roll".to_owned(), serde_json::json!(90.0));
        let bodies =
            solids_with(&bar, [[0.0; 3], [0.0, 0.0, 3000.0]], 1.0, &values).expect("a bar");
        let (low, high) = curva_document::Shape::Body(bodies[0].clone())
            .bounds()
            .expect("a box");
        assert!((high[0] - low[0] - 300.0).abs() < 1e-6, "{low:?} {high:?}");
        assert!((high[1] - low[1] - 50.0).abs() < 1e-6, "{low:?} {high:?}");
    }

    #[test]
    fn two_equal_points_are_refused() {
        let result = solids(&l_profile([0.0, 0.0]), [[1.0; 3], [1.0; 3]], 1.0);
        assert!(result.is_err());
    }
}
