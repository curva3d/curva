//! The outline of a profile made from several picked curves (`ProfileFromCurve`): one outline,
//! with the curves inside it as its holes, all in one plane. Points are in millimetres, as the
//! profile is kept; `tolerance` is in millimetres too.

use crate::own_profile::{
    Point2, Point3, Refusal, cross, crosses_itself, dot, length, plane, sub, without_repeats,
};

/// A profile's outline and holes in the plane of its curves, with the frame they are in.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The origin of the frame: the first point of the first curve.
    pub origin: Point3,
    /// The unit direction of the frame's X, along the first side of the first curve.
    pub along: Point3,
    /// The unit direction of the frame's Y.
    pub across: Point3,
    /// The outline, in order, in millimetres in the frame.
    pub outline: Vec<Point2>,
    /// The holes, each in order, in millimetres in the frame.
    pub holes: Vec<Vec<Point2>>,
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

/// The outline and holes of the curves picked for a profile: `loops[i]` is one curve's points,
/// closed when `closed[i]` says so. The curves must lie in one plane, cross nothing, and nest
/// as one outline with holes: exactly one curve is inside none of the others, and every other
/// curve is inside that one and no other.
///
/// # Errors
///
/// [`Refusal`] for the first reason the curves cannot be one profile.
pub fn shape_of(
    loops: &[Vec<Point3>],
    closed: &[bool],
    tolerance: f64,
) -> Result<Outline, Refusal> {
    let mut cleaned_loops = Vec::with_capacity(loops.len());
    for (points, closed) in loops.iter().zip(closed) {
        cleaned_loops.push(cleaned(points, *closed, tolerance)?);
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
    nest(planar, origin, along, across)
}

/// Sorts the rings into one outline and its holes, by how many other rings hold each.
fn nest(
    planar: Vec<Vec<Point2>>,
    origin: Point3,
    along: Point3,
    across: Point3,
) -> Result<Outline, Refusal> {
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
    let holes = (0..planar.len())
        .filter(|&i| i != outer)
        .map(|i| planar[i].clone())
        .collect();
    Ok(Outline {
        origin,
        along,
        across,
        outline: planar[outer].clone(),
        holes,
    })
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

    #[test]
    fn a_square_with_a_square_inside_is_an_outline_with_one_hole() {
        // 300 mm outline, 100 mm hole inside it: the hole is the second curve.
        let loops = vec![square(0.0, 0.0, 300.0), square(100.0, 100.0, 100.0)];
        let shape = shape_of(&loops, &[true, true], 0.001).expect("one outline with a hole");
        assert_eq!(shape.outline.len(), 4);
        assert_eq!(shape.holes.len(), 1);
    }

    #[test]
    fn two_separate_outlines_are_refused() {
        let loops = vec![square(0.0, 0.0, 100.0), square(500.0, 0.0, 100.0)];
        assert_eq!(
            shape_of(&loops, &[true, true], 0.001),
            Err(Refusal::NotOneOutline)
        );
    }

    #[test]
    fn a_curve_inside_a_hole_is_refused() {
        let loops = vec![
            square(0.0, 0.0, 300.0),
            square(50.0, 50.0, 200.0),
            square(100.0, 100.0, 50.0),
        ];
        assert_eq!(
            shape_of(&loops, &[true, true, true], 0.001),
            Err(Refusal::NotOneOutline)
        );
    }

    #[test]
    fn curves_in_two_planes_are_refused_as_not_flat() {
        let mut upright = square(0.0, 0.0, 100.0);
        upright[2][2] = 40.0;
        let loops = vec![square(0.0, 0.0, 300.0), upright];
        assert_eq!(
            shape_of(&loops, &[true, true], 0.001),
            Err(Refusal::NotFlat)
        );
    }

    #[test]
    fn a_picked_point_projects_into_the_frame() {
        let loops = vec![square(0.0, 0.0, 300.0)];
        let shape = shape_of(&loops, &[true], 0.001).expect("a square");
        assert_eq!(shape.project([150.0, 150.0, 0.0]), [150.0, 150.0]);
    }
}
