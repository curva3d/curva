//! An opening drawn from curves (VisualARQ's `FromCurves`): a door, window or opening made from a
//! closed rectangle picked in the model. The rectangle gives the opening's width (its horizontal
//! side), its height (its vertical side) and where it stands. It must be closed, upright (in one
//! vertical plane, with some height) and a rectangle. Any other curve is refused with the reason:
//! a round or arched curve waits for the library's shapes.

use curva_kernel::Point;

/// An upright curve's bounding box, in the model's unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The width, along the curve's horizontal extent.
    pub width: f64,
    /// The height, from its lowest to its highest point.
    pub height: f64,
    /// The middle of the bottom of the box, in plan (x, y), with its height as `base`.
    pub centre: [f64; 2],
    /// The height of the lowest point.
    pub base: f64,
    /// The unit direction of the horizontal extent, in plan.
    pub along: [f64; 2],
}

/// Why a curve cannot be an opening: each reason is a message the command shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveRefusal {
    /// The curve is not closed, or has fewer than three corners.
    NotClosed,
    /// The curve is not upright: it is flat, or leaves its vertical plane.
    NotUpright,
    /// The curve is upright but not a rectangle: a round or other shape waits for the library's shapes.
    NotRectangle,
}

/// The upright box a closed curve makes.
///
/// # Errors
///
/// [`CurveRefusal`] for a curve that is open, or that is not upright.
pub fn outline_of(points: &[Point]) -> Result<Rect, CurveRefusal> {
    if points.len() < 4 || points.first() != points.last() {
        return Err(CurveRefusal::NotClosed);
    }
    const TOL: f64 = 1e-6;
    let corners = &points[..points.len() - 1];
    let origin = corners[0];
    // The horizontal direction of the curve: towards its plan point farthest from the first.
    let far = corners
        .iter()
        .copied()
        .max_by(|a, b| plan_gap(*a, origin).total_cmp(&plan_gap(*b, origin)))
        .unwrap_or(origin);
    let reach = plan_gap(far, origin);
    if reach <= TOL {
        return Err(CurveRefusal::NotUpright);
    }
    let along = [(far[0] - origin[0]) / reach, (far[1] - origin[1]) / reach];
    let (mut t_min, mut t_max) = (f64::MAX, f64::MIN);
    let (mut z_min, mut z_max) = (f64::MAX, f64::MIN);
    for p in corners {
        let dx = p[0] - origin[0];
        let dy = p[1] - origin[1];
        // Off the line through the origin along `along`: the curve is not in one vertical plane.
        if (dx * along[1] - dy * along[0]).abs() > TOL * 10.0 {
            return Err(CurveRefusal::NotUpright);
        }
        let t = dx * along[0] + dy * along[1];
        t_min = t_min.min(t);
        t_max = t_max.max(t);
        z_min = z_min.min(p[2]);
        z_max = z_max.max(p[2]);
    }
    let width = t_max - t_min;
    let height = z_max - z_min;
    if width <= TOL || height <= TOL {
        return Err(CurveRefusal::NotUpright);
    }
    if !at_box_corners(corners, origin, along, [t_min, t_max, z_min, z_max]) {
        return Err(CurveRefusal::NotRectangle);
    }
    let mid = (t_min + t_max) / 2.0;
    Ok(Rect {
        width,
        height,
        centre: [origin[0] + along[0] * mid, origin[1] + along[1] * mid],
        base: z_min,
        along,
    })
}

/// Whether the corners are the four corners of the box `bounds` (`[t_min, t_max, z_min, z_max]`,
/// along `along` from `origin`), each one once.
fn at_box_corners(corners: &[Point], origin: Point, along: [f64; 2], bounds: [f64; 4]) -> bool {
    const TOL: f64 = 1e-6;
    let [t_min, t_max, z_min, z_max] = bounds;
    if corners.len() != 4 {
        return false;
    }
    let mut seen = [false; 4];
    for p in corners {
        let t = (p[0] - origin[0]) * along[0] + (p[1] - origin[1]) * along[1];
        let across = if (t - t_max).abs() < TOL {
            1
        } else if (t - t_min).abs() < TOL {
            0
        } else {
            return false;
        };
        let up = if (p[2] - z_max).abs() < TOL {
            1
        } else if (p[2] - z_min).abs() < TOL {
            0
        } else {
            return false;
        };
        if seen[across * 2 + up] {
            return false;
        }
        seen[across * 2 + up] = true;
    }
    true
}

/// The distance between two points in plan, ignoring height.
fn plan_gap(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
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
        let rect = outline_of(&upright(1000.0, 1900.0, 0.0, 2100.0)).expect("a rectangle");
        assert!((rect.width - 900.0).abs() < 1e-9);
        assert!((rect.height - 2100.0).abs() < 1e-9);
        assert!((rect.centre[0] - 1450.0).abs() < 1e-9);
        assert!(rect.base.abs() < 1e-9);
    }

    #[test]
    fn a_round_or_arched_upright_curve_is_refused_as_not_a_rectangle() {
        // A triangle standing in the wall's plane: closed and upright, but not a rectangle.
        let triangle = vec![
            [0.0, 0.0, 0.0],
            [900.0, 0.0, 0.0],
            [450.0, 0.0, 2100.0],
            [0.0, 0.0, 0.0],
        ];
        assert_eq!(outline_of(&triangle), Err(CurveRefusal::NotRectangle));
        // An arch: a rectangle with a curved top, five corners.
        let arch = vec![
            [0.0, 0.0, 0.0],
            [900.0, 0.0, 0.0],
            [900.0, 0.0, 2000.0],
            [450.0, 0.0, 2100.0],
            [0.0, 0.0, 2000.0],
            [0.0, 0.0, 0.0],
        ];
        assert_eq!(outline_of(&arch), Err(CurveRefusal::NotRectangle));
    }

    #[test]
    fn an_open_curve_is_refused_as_not_closed() {
        let open = upright(0.0, 900.0, 0.0, 2100.0)[..4].to_vec();
        assert_eq!(outline_of(&open), Err(CurveRefusal::NotClosed));
    }

    #[test]
    fn a_flat_curve_or_one_that_leaves_its_plane_is_not_upright() {
        let flat = upright(0.0, 900.0, 0.0, 0.0);
        assert_eq!(outline_of(&flat), Err(CurveRefusal::NotUpright));
        let bent = vec![
            [0.0, 0.0, 0.0],
            [900.0, 0.0, 0.0],
            [900.0, 300.0, 2100.0],
            [0.0, 0.0, 2100.0],
            [0.0, 0.0, 0.0],
        ];
        assert_eq!(outline_of(&bent), Err(CurveRefusal::NotUpright));
    }
}
