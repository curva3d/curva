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
use curva_document::OwnProfile;
use curva_kernel::{Body, Curve, Point};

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

/// A closed loop of the profile's plane, placed in the model: its points are the base-relative
/// millimetres turned into the model's unit along `u` and `v` from `origin`.
fn loop_curve(
    ring: &[[f64; 2]],
    base: [f64; 2],
    frame: (Point, Point, Point),
    unit_mm: f64,
) -> Result<Curve, WallError> {
    let (u, v, origin) = frame;
    let points: Vec<Point> = ring
        .iter()
        .map(|p| {
            let (x, y) = ((p[0] - base[0]) / unit_mm, (p[1] - base[1]) / unit_mm);
            add(origin, add(scale(u, x), scale(v, y)))
        })
        .collect();
    Curve::polyline(points, true).map_err(failed)
}

/// The solids of a member along `points` (its two points in the model's unit) with the profile
/// `profile`, in the model's unit.
///
/// # Errors
///
/// When the two points are the same, the profile is not a closed outline the kernel accepts, or
/// the solid cannot be made.
pub fn solids(
    profile: &OwnProfile,
    points: [Point; 2],
    unit_mm: f64,
) -> Result<Vec<Body>, WallError> {
    let axis_vector = add(points[1], scale(points[0], -1.0));
    let length = norm(axis_vector);
    let axis = unit(axis_vector)
        .ok_or_else(|| WallError("a member's path needs two different points".to_owned()))?;
    let (u, v) = across(axis)
        .ok_or_else(|| WallError("the member has no direction across it".to_owned()))?;
    let mut loops = vec![loop_curve(
        &profile.outline,
        profile.base,
        (u, v, points[0]),
        unit_mm,
    )?];
    for hole in &profile.holes {
        loops.push(loop_curve(hole, profile.base, (u, v, points[0]), unit_mm)?);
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
            outline: vec![
                [0.0, 0.0],
                [300.0, 0.0],
                [300.0, 50.0],
                [50.0, 50.0],
                [50.0, 300.0],
                [0.0, 300.0],
            ],
            holes: Vec::new(),
            base,
        }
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
        square.outline = vec![[0.0, 0.0], [300.0, 0.0], [300.0, 300.0], [0.0, 300.0]];
        square.holes = vec![vec![
            [100.0, 100.0],
            [200.0, 100.0],
            [200.0, 200.0],
            [100.0, 200.0],
        ]];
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
    fn two_equal_points_are_refused() {
        let result = solids(&l_profile([0.0, 0.0]), [[1.0; 3], [1.0; 3]], 1.0);
        assert!(result.is_err());
    }
}
