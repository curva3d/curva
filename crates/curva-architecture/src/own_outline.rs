//! The outline of a profile made from several picked curves (`ProfileFromCurve`): one outline,
//! with the curves inside it as its holes, all in one plane. Points and curves are in millimetres,
//! as the profile is kept; `tolerance` is in millimetres too. Each curve is kept as it was picked
//! (a circle stays a circle), placed in the profile's plane.

use crate::own_profile::{
    Point2, Point3, Refusal, cross, crosses_itself, dot, length, plane, sub, without_repeats,
};
use curva_document::ProfileCurve;
use curva_kernel::Curve;

/// One picked curve: its points in millimetres (for the checks), whether it closes, and the curve
/// itself in millimetres, as it was picked.
#[derive(Clone, Debug)]
pub struct Pick {
    /// The curve's drawn points, in order.
    pub points: Vec<Point3>,
    /// Whether the curve closes on itself.
    pub closed: bool,
    /// The curve as picked, in millimetres.
    pub curve: Curve,
}

/// A profile's outline and holes in the plane of its curves, with the frame they are in.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The origin of the frame: the first point of the first curve.
    pub origin: Point3,
    /// The unit direction of the frame's X, along the first side of the first curve.
    pub along: Point3,
    /// The unit direction of the frame's Y.
    pub across: Point3,
    /// The outline, as the curve was picked, in millimetres in the frame's plane (Z zero).
    pub outline: ProfileCurve,
    /// The holes, each as its curve was picked, in millimetres in the same plane.
    pub holes: Vec<ProfileCurve>,
}

impl Outline {
    /// A 3D point in this frame, in millimetres in the plane.
    #[must_use]
    pub fn project(&self, p: Point3) -> Point2 {
        let d = sub(p, self.origin);
        [dot(d, self.along), dot(d, self.across)]
    }
}

fn unit(a: Point3) -> Point3 {
    let n = length(a);
    a.map(|c| c / n)
}

/// Whether `p` is inside the ring, in its plane (the crossing count).
fn inside(ring: &[Point2], p: Point2) -> bool {
    let n = ring.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// One curve's points with the closing point taken off, or why it is not a closed curve.
fn cleaned(points: &[Point3], closed: bool, tolerance: f64) -> Result<Vec<Point3>, Refusal> {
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
    Ok(pts)
}

/// The outline and holes of the curves picked for a profile. The curves must lie in one plane,
/// cross nothing, and nest as one outline with holes: exactly one curve is inside none of the
/// others, and every other curve is inside that one and no other.
///
/// # Errors
///
/// [`Refusal`] for the first reason the curves cannot be one profile.
pub fn shape_of(picks: &[Pick], tolerance: f64) -> Result<Outline, Refusal> {
    let mut cleaned_loops = Vec::with_capacity(picks.len());
    for pick in picks {
        cleaned_loops.push(cleaned(&pick.points, pick.closed, tolerance)?);
    }
    let first = cleaned_loops.first().ok_or(Refusal::TooFewPoints)?;
    let (origin, normal) = plane(first, tolerance).ok_or(Refusal::TooFewPoints)?;
    let unit_normal = unit(normal);
    if cleaned_loops
        .iter()
        .flatten()
        .any(|p| dot(sub(*p, origin), unit_normal).abs() > tolerance)
    {
        return Err(Refusal::NotFlat);
    }
    let along = unit(sub(first[1], origin));
    let across = unit(cross(normal, along));
    let planar: Vec<Vec<Point2>> = cleaned_loops
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|p| {
                    let d = sub(*p, origin);
                    [dot(d, along), dot(d, across)]
                })
                .collect()
        })
        .collect();
    if planar
        .iter()
        .any(|ring| crosses_itself(ring, tolerance * tolerance))
    {
        return Err(Refusal::SelfCrossing);
    }
    let (outer, holes) = nest(&planar)?;
    let to = |i: usize| to_plane(&picks[i].curve, origin, along, across);
    Ok(Outline {
        origin,
        along,
        across,
        outline: to(outer)?,
        holes: holes.into_iter().map(to).collect::<Result<_, _>>()?,
    })
}

/// The index of the one ring that holds no other, and the indices of the rings inside it.
fn nest(planar: &[Vec<Point2>]) -> Result<(usize, Vec<usize>), Refusal> {
    let depth: Vec<usize> = (0..planar.len())
        .map(|i| {
            (0..planar.len())
                .filter(|&j| j != i && inside(&planar[j], planar[i][0]))
                .count()
        })
        .collect();
    let outers: Vec<usize> = (0..planar.len()).filter(|&i| depth[i] == 0).collect();
    if outers.len() != 1 || depth.iter().any(|&d| d > 1) {
        return Err(Refusal::NotOneOutline);
    }
    let outer = outers[0];
    Ok((outer, (0..planar.len()).filter(|&i| i != outer).collect()))
}

/// The curve, moved from the model into the profile's plane: its point `origin + x along + y
/// across` becomes `(x, y, 0)`. Its kind stays (a circle stays a circle).
fn to_plane(
    curve: &Curve,
    origin: Point3,
    along: Point3,
    across: Point3,
) -> Result<ProfileCurve, Refusal> {
    // The flat frame: a point goes to (its distance along, its distance across, 0). A projection
    // is not a similarity, so a circle or an arc is written in that frame directly, which keeps
    // it a circle or an arc.
    let local = |p: Point3| [dot(sub(p, origin), along), dot(sub(p, origin), across), 0.0];
    let direction = |d: Point3| {
        let l = [dot(d, along), dot(d, across), 0.0];
        unit(l)
    };
    let flat = match curve {
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => Curve::Circle {
            centre: local(*centre),
            radius: *radius,
            x: direction(*x),
            y: direction(*y),
        },
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => Curve::Arc {
            centre: local(*centre),
            radius: *radius,
            x: direction(*x),
            y: direction(*y),
            sweep: *sweep,
        },
        _ => {
            let mut map = [[0.0; 4]; 4];
            for i in 0..3 {
                map[i][0] = along[i];
                map[i][1] = across[i];
            }
            map[3][0] = -dot(origin, along);
            map[3][1] = -dot(origin, across);
            curve
                .mapped_affine_keeping_kind(map)
                .map_err(|_| Refusal::Unreadable)?
        }
    };
    ProfileCurve::new(flat).map_err(|_| Refusal::NotFlat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f64, y0: f64, side: f64) -> Vec<Point3> {
        vec![
            [x0, y0, 0.0],
            [x0 + side, y0, 0.0],
            [x0 + side, y0 + side, 0.0],
            [x0, y0 + side, 0.0],
        ]
    }

    /// A closed polyline pick through `points`.
    fn pick(points: Vec<Point3>) -> Pick {
        Pick {
            curve: Curve::polyline(points.clone(), true).expect("a polyline"),
            points,
            closed: true,
        }
    }

    #[test]
    fn a_square_with_a_square_inside_is_an_outline_with_one_hole() {
        // 300 mm outline, 100 mm hole inside it: the hole is the second curve.
        let picks = vec![
            pick(square(0.0, 0.0, 300.0)),
            pick(square(100.0, 100.0, 100.0)),
        ];
        let shape = shape_of(&picks, 0.001).expect("one outline with a hole");
        assert_eq!(shape.holes.len(), 1);
        // 300 x 300 less 100 x 100 is 80 000 mm2 (the outline's own area is 90 000 mm2).
        let outline = shape.outline.area().expect("a closed outline");
        let hole = shape.holes[0].area().expect("a closed hole");
        assert!((outline - hole - 80_000.0).abs() < 1e-6);
    }

    #[test]
    fn a_circle_is_kept_as_a_circle_in_the_plane() {
        // A circle of radius 100 mm in the plane z = 0, picked as a circle.
        let circle = Curve::circle([0.0, 0.0, 0.0], 100.0).expect("a circle");
        let pick = Pick {
            points: circle.sample().expect("drawn"),
            closed: true,
            curve: circle,
        };
        let shape = shape_of(&[pick], 0.001).expect("a circle is a profile");
        assert!(matches!(shape.outline.curve(), Curve::Circle { .. }));
    }

    #[test]
    fn two_separate_outlines_are_refused() {
        let picks = vec![
            pick(square(0.0, 0.0, 100.0)),
            pick(square(500.0, 0.0, 100.0)),
        ];
        assert_eq!(shape_of(&picks, 0.001), Err(Refusal::NotOneOutline));
    }

    #[test]
    fn a_curve_inside_a_hole_is_refused() {
        let picks = vec![
            pick(square(0.0, 0.0, 300.0)),
            pick(square(50.0, 50.0, 200.0)),
            pick(square(100.0, 100.0, 50.0)),
        ];
        assert_eq!(shape_of(&picks, 0.001), Err(Refusal::NotOneOutline));
    }

    #[test]
    fn curves_in_two_planes_are_refused_as_not_flat() {
        let mut upright = square(0.0, 0.0, 100.0);
        upright[2][2] = 40.0;
        let picks = vec![pick(square(0.0, 0.0, 300.0)), pick(upright)];
        assert_eq!(shape_of(&picks, 0.001), Err(Refusal::NotFlat));
    }

    #[test]
    fn a_picked_point_projects_into_the_frame() {
        let shape = shape_of(&[pick(square(0.0, 0.0, 300.0))], 0.001).expect("a square");
        assert_eq!(shape.project([150.0, 150.0, 0.0]), [150.0, 150.0]);
    }
}
