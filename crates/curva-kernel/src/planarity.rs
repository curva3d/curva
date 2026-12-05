//! Whether curves and surfaces are flat, as Rhino 8's SelPlanarCrv and SelPlanarSrf find them
//! (#851): within a tolerance of one plane. A curve lies in any plane the points that shape it lie
//! in (its corners, its control points, or a circle's centre and two points round it), and those
//! points lie in any plane the curve lies in, so they are what is tried, as Rhino tries a NURBS
//! curve's control points. A surface is tried by its control net.

use crate::body::Body;
use crate::surface::NurbsSurface;
use crate::{Curve, KernelError, Point, cross, dot, gap, sub, unit};
use solidcore_record::brep::Surface;

/// The point of `points` that `measure` puts farthest out, the first of any tied, and how far;
/// `start` at no distance when none is farther.
fn farthest(points: &[Point], start: Point, measure: impl Fn(Point) -> f64) -> (Point, f64) {
    points.iter().fold((start, 0.0), |(best, most), p| {
        let distance = measure(*p);
        if distance > most {
            (*p, distance)
        } else {
            (best, most)
        }
    })
}

/// Whether every point lies within `tolerance` of the plane Rhino 8 tries (#851, measured 5
/// December 2026): the plane through the first point, the point farthest from it, and the point
/// farthest from the line through those two. Points all within `tolerance` of that line lie in
/// many planes. It is not a best fit: Rhino found a curve with one control point of six lifted
/// one and a half times the tolerance not planar, though a best-fit plane passes nearer than the
/// tolerance to every point.
pub(crate) fn points_are_planar(points: &[Point], tolerance: f64) -> bool {
    let Some(&first) = points.first() else {
        return true;
    };
    let (far, reach) = farthest(points, first, |p| gap(p, first));
    let Some(along) = unit(sub(far, first)).filter(|_| reach > tolerance) else {
        return true;
    };
    let off_line = |p: Point| {
        let from = sub(p, first);
        gap(from, along.map(|c| c * dot(from, along)))
    };
    let (wide, width) = farthest(points, first, off_line);
    let Some(normal) = unit(cross(along, sub(wide, first))).filter(|_| width > tolerance) else {
        return true;
    };
    points
        .iter()
        .all(|p| dot(sub(*p, first), normal).abs() <= tolerance)
}

impl Curve {
    /// The points that shape the curve: it lies in any plane they lie in, and they in any plane
    /// it lies in. A smooth curve through points gives its NURBS control points, as Rhino's
    /// curve is held by them.
    fn shaping_points(&self) -> Result<Vec<Point>, KernelError> {
        Ok(match self {
            Self::Point { at } => vec![*at],
            Self::Line { start, end } => vec![*start, *end],
            Self::Polyline { points, .. } | Self::Nurbs { points, .. } => points.clone(),
            Self::Circle {
                centre,
                radius,
                x,
                y,
            }
            | Self::Arc {
                centre,
                radius,
                x,
                y,
                ..
            } => {
                let round = |axis: Point| std::array::from_fn(|k| centre[k] + radius * axis[k]);
                vec![*centre, round(*x), round(*y)]
            }
            Self::Interpolated { .. } => self.to_nurbs()?.shaping_points()?,
            Self::Compound { segments } => segments
                .iter()
                .map(Self::shaping_points)
                .collect::<Result<Vec<_>, _>>()?
                .concat(),
        })
    }

    /// Whether the curve lies within `tolerance` of one plane, as Rhino 8's SelPlanarCrv finds
    /// (#851). A line does, lying in many.
    pub fn is_planar(&self, tolerance: f64) -> Result<bool, KernelError> {
        Ok(points_are_planar(&self.shaping_points()?, tolerance))
    }
}

impl Body {
    /// Whether face `face`'s surface lies within `tolerance` of one plane, as Rhino 8's
    /// SelPlanarSrf finds (#851): a plane does; a cylinder, cone, sphere or torus does not; a
    /// NURBS surface does when its control net does, tried as a curve's control points are. The
    /// whole surface is tried, its trimmed parts too, as in Rhino.
    pub fn face_is_planar(&self, face: usize, tolerance: f64) -> Result<bool, KernelError> {
        let record = self.record()?;
        let Some(held) = record.faces.get(face) else {
            return Err(KernelError("no such face".to_owned()));
        };
        Ok(match held.nurbs.as_ref().unwrap_or(&held.surface) {
            Surface::Plane { .. } | Surface::PlaneThrough { .. } => true,
            Surface::Cylinder { .. }
            | Surface::Cone { .. }
            | Surface::Sphere { .. }
            | Surface::Torus { .. }
            | Surface::BallPatch { .. } => false,
            Surface::Spline { points, .. } => points_are_planar(&points.concat(), tolerance),
            _ => NurbsSurface::of_face(&record, face).is_ok_and(|surface| {
                let net: Vec<Point> = surface
                    .points
                    .iter()
                    .flatten()
                    .map(|[x, y, z, w]| [x / w, y / w, z / w])
                    .collect();
                points_are_planar(&net, tolerance)
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 0.001;

    #[test]
    fn points_on_a_tilted_plane_are_planar_and_one_lifted_past_the_tolerance_is_not() {
        let tilted = |x: f64, y: f64| [x, y, 0.3 * x - 0.2 * y + 4.0];
        let mut points = vec![
            tilted(0.0, 0.0),
            tilted(5.0, 1.0),
            tilted(2.0, 7.0),
            tilted(-3.0, 2.0),
            tilted(1.0, -4.0),
        ];
        assert!(points_are_planar(&points, TOLERANCE));
        points[2][2] += 0.0009;
        assert!(points_are_planar(&points, TOLERANCE));
        points[2][2] += 0.01;
        assert!(!points_are_planar(&points, TOLERANCE));
    }

    /// Rhino 8's answers of 5 December 2026 for cubic curves through these control points, at a
    /// tolerance of 0.001 (#851): one or two lifted off the plane of the rest. A best-fit plane
    /// would pass within the tolerance of every point in all of them.
    #[test]
    fn lifted_control_points_are_judged_as_rhino_judged_them() {
        let zigzag = [
            [0.0, 0.0],
            [1.0, 1.0],
            [2.0, 0.0],
            [3.0, 1.0],
            [4.0, 0.0],
            [5.0, 1.0],
        ];
        let long = [
            [0.0, 0.0],
            [1.0, 1.0],
            [3.0, 0.0],
            [5.0, 1.0],
            [7.0, 0.0],
            [10.0, 1.0],
        ];
        let back = [
            [0.0, 0.0],
            [10.0, 1.0],
            [9.0, 3.0],
            [5.0, 2.0],
            [3.0, 1.0],
            [1.0, 2.0],
        ];
        let lifted = |base: &[[f64; 2]; 6], heights: [f64; 6]| -> Vec<Point> {
            base.iter()
                .zip(heights)
                .map(|([x, y], z)| [*x, *y, z])
                .collect()
        };
        for (points, rhino) in [
            (lifted(&zigzag, [0.0, 0.0, 0.0009, 0.0, 0.0, 0.0]), true),
            (lifted(&zigzag, [0.0, 0.0, 0.0015, 0.0, 0.0, 0.0]), false),
            (lifted(&zigzag, [0.0009, 0.0, 0.0, 0.0, 0.0, 0.0]), true),
            (lifted(&zigzag, [0.0015, 0.0, 0.0, 0.0, 0.0, 0.0]), false),
            (lifted(&zigzag, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0009]), true),
            (lifted(&zigzag, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0015]), false),
            (lifted(&long, [0.0, 0.0009, 0.0, 0.0, 0.0, 0.0]), true),
            (lifted(&long, [0.0, 0.0008, 0.0, 0.0, 0.0005, 0.0]), false),
            (lifted(&long, [0.0, 0.0004, 0.0, 0.0, 0.0004, 0.0]), true),
            (lifted(&back, [0.0, 0.0, 0.0, 0.0, 0.0, 0.00095]), true),
            (lifted(&back, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0012]), false),
        ] {
            assert_eq!(points_are_planar(&points, TOLERANCE), rhino, "{points:?}");
        }
    }

    #[test]
    fn points_along_a_line_or_together_are_planar_and_a_cubes_corners_are_not() {
        let line: Vec<Point> = (0..6)
            .map(|i| [f64::from(i), 2.0 * f64::from(i), 1.0])
            .collect();
        assert!(points_are_planar(&line, TOLERANCE));
        assert!(points_are_planar(&[[1.0, 1.0, 1.0]; 5], TOLERANCE));
        let corners: Vec<Point> = (0..8)
            .map(|i| [f64::from(i & 1), f64::from((i >> 1) & 1), f64::from(i >> 2)])
            .collect();
        assert!(!points_are_planar(&corners, TOLERANCE));
    }

    /// Rhino 8's picks of 5 December 2026 (#851): a polyline through three points is flat
    /// though they are not level, and so is a figure of eight; a smooth curve rising through
    /// heights 0, 1, 0 and 2 is not.
    #[test]
    fn curves_are_planar_as_rhino_finds_them() {
        let flat = [
            Curve::line([0.0, 10.0, 0.0], [3.0, 10.0, 0.0]).unwrap(),
            Curve::polyline(
                vec![[8.0, 10.0, 0.0], [10.0, 10.0, 0.0], [10.0, 12.0, 1.0]],
                false,
            )
            .unwrap(),
            Curve::circle([13.0, 11.0, 0.0], 1.0).unwrap(),
            Curve::interpolated(
                vec![
                    [18.0, 10.0, 0.0],
                    [19.0, 11.0, 0.0],
                    [20.0, 10.0, 0.0],
                    [21.0, 11.0, 0.0],
                ],
                false,
            )
            .unwrap(),
        ];
        for curve in &flat {
            assert!(curve.is_planar(TOLERANCE).unwrap(), "{curve:?}");
        }
        let rising = Curve::interpolated(
            vec![
                [22.0, 10.0, 0.0],
                [23.0, 11.0, 1.0],
                [24.0, 10.0, 0.0],
                [25.0, 11.0, 2.0],
            ],
            false,
        )
        .unwrap();
        assert!(!rising.is_planar(TOLERANCE).unwrap());
        // A flat line joined to the rising curve: the parts are tried together.
        let lead = Curve::line([19.0, 10.0, 0.0], [22.0, 10.0, 0.0]).unwrap();
        let joined = Curve::compound(vec![lead.clone(), rising]).unwrap();
        assert!(!joined.is_planar(TOLERANCE).unwrap());
        let arc = Curve::arc(
            [23.0, 10.0, 0.0],
            [22.0, 10.0, 0.0],
            [24.0, 10.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        let level = Curve::compound(vec![lead, arc]).unwrap();
        assert!(level.is_planar(TOLERANCE).unwrap());
    }

    #[test]
    fn a_flat_face_is_planar_and_a_twisted_or_round_one_is_not() {
        let line = |a: Point, b: Point| Curve::line(a, b).unwrap();
        let square = Body::ruled(
            &line([13.0, 0.0, 0.0], [15.0, 0.0, 0.0]),
            &line([13.0, 2.0, 0.0], [15.0, 2.0, 0.0]),
            false,
        )
        .unwrap();
        assert!(square.face_is_planar(0, TOLERANCE).unwrap());
        let disc = Body::planar(&[Curve::circle([18.0, 1.0, 0.0], 1.0).unwrap()]).unwrap();
        assert!(disc.face_is_planar(0, TOLERANCE).unwrap());
        let twisted = Body::ruled(
            &line([21.0, 0.0, 0.0], [23.0, 0.0, 1.0]),
            &line([21.0, 2.0, 1.0], [23.0, 2.0, 0.0]),
            false,
        )
        .unwrap();
        assert!(!twisted.face_is_planar(0, TOLERANCE).unwrap());
        let sphere = Body::sphere([10.0, 1.0, 1.0], 1.0).unwrap();
        assert!(!sphere.face_is_planar(0, TOLERANCE).unwrap());
    }
}
