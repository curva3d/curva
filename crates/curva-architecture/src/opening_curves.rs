//! An opening drawn from curves (VisualARQ's `FromCurves`): a door, window or opening made from a
//! closed upright rectangle picked in the model. The rectangle gives the opening's width (its
//! horizontal side), its height (its vertical side) and where it stands. Only a rectangle is taken
//! for now; any other closed shape is refused with the reason, as is a rectangle that is not upright.

use curva_kernel::Point;

/// An upright rectangle, in the model's unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The width, along the horizontal side.
    pub width: f64,
    /// The height, along the vertical side.
    pub height: f64,
    /// The middle of the bottom side, in plan (x, y), with its height as `base`.
    pub centre: [f64; 2],
    /// The height of the bottom side.
    pub base: f64,
    /// The unit direction of the horizontal side, in plan.
    pub along: [f64; 2],
}

/// Why a curve cannot be an opening: each reason is a message the command shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveRefusal {
    /// The curve is not closed.
    NotClosed,
    /// The curve has other than four corners: only a rectangle is taken for now.
    NotRectangle,
    /// The rectangle is not upright: its sides are not vertical and horizontal.
    NotUpright,
}

/// The upright rectangle a closed curve of four corners makes.
///
/// # Errors
///
/// [`CurveRefusal`] for a curve that is open, has other than four corners, or is not upright.
pub fn rectangle_of(points: &[Point]) -> Result<Rect, CurveRefusal> {
    let mut corners: Vec<Point> = points.to_vec();
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    } else {
        return Err(CurveRefusal::NotClosed);
    }
    if corners.len() != 4 {
        return Err(CurveRefusal::NotRectangle);
    }
    const TOL: f64 = 1e-6;
    // Each side is horizontal (level, in plan) or vertical (the same plan point at two heights).
    // The four sides must alternate, or the shape is not an upright rectangle.
    let mut sides: Vec<(bool, Point, Point)> = Vec::with_capacity(4);
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        let plan = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let dz = (b[2] - a[2]).abs();
        if plan <= TOL && dz > TOL {
            sides.push((false, a, b));
        } else if dz <= TOL && plan > TOL {
            sides.push((true, a, b));
        } else {
            return Err(CurveRefusal::NotUpright);
        }
    }
    let alternate = (0..4).all(|i| sides[i].0 != sides[(i + 1) % 4].0);
    if !alternate {
        return Err(CurveRefusal::NotUpright);
    }
    // The horizontal sides 0 and 2 are the bottom and the top; both vertical sides must span
    // exactly those two heights.
    let (_, a, b) = sides[0];
    let bottom = a[2];
    let top = sides[2].1[2];
    let plan = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let spans = |p: Point, q: Point| {
        ((p[2].min(q[2]) - bottom).abs() < TOL * 10.0)
            && ((p[2].max(q[2]) - top).abs() < TOL * 10.0)
    };
    if !(spans(sides[1].1, sides[1].2) && spans(sides[3].1, sides[3].2))
        || (bottom - top).abs() < TOL
    {
        return Err(CurveRefusal::NotUpright);
    }
    Ok(Rect {
        width: plan,
        height: (top - bottom).abs(),
        centre: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
        base: bottom.min(top),
        along: [(b[0] - a[0]) / plan, (b[1] - a[1]) / plan],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upright(x0: f64, x1: f64, z0: f64, z1: f64) -> Vec<Point> {
        vec![
            [x0, 0.0, z0],
            [x1, 0.0, z0],
            [x1, 0.0, z1],
            [x0, 0.0, z1],
            [x0, 0.0, z0],
        ]
    }

    #[test]
    fn an_upright_rectangle_gives_its_width_height_and_base() {
        let rect = rectangle_of(&upright(1000.0, 1900.0, 0.0, 2100.0)).expect("a rectangle");
        assert!((rect.width - 900.0).abs() < 1e-9);
        assert!((rect.height - 2100.0).abs() < 1e-9);
        assert!((rect.centre[0] - 1450.0).abs() < 1e-9);
        assert!(rect.base.abs() < 1e-9);
    }

    #[test]
    fn an_open_curve_or_another_shape_is_refused_with_the_reason() {
        let open = upright(0.0, 900.0, 0.0, 2100.0)[..4].to_vec();
        assert_eq!(rectangle_of(&open), Err(CurveRefusal::NotClosed));
        let mut five = upright(0.0, 900.0, 0.0, 2100.0);
        five.insert(2, [450.0, 0.0, 2100.0]);
        assert_eq!(rectangle_of(&five), Err(CurveRefusal::NotRectangle));
    }

    #[test]
    fn a_tilted_rectangle_is_not_upright() {
        let tilted = vec![
            [0.0, 0.0, 0.0],
            [900.0, 0.0, 0.0],
            [900.0, 0.0, 2000.0],
            [0.0, 0.0, 2100.0],
            [0.0, 0.0, 0.0],
        ];
        assert_eq!(rectangle_of(&tilted), Err(CurveRefusal::NotUpright));
    }
}
