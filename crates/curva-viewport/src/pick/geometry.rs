//! Geometry for picking: on screen, boxes round points and whether they lie apart, whether a
//! point lies in a triangle or a box, whether a segment reaches a box, and how far a point is
//! from a segment; in the model, the box round a mesh and where it shows on screen, and where a
//! line of sight enters a box or crosses a triangle.

use curva_kernel::Point;

use crate::camera::Projector;

/// A box on screen: its lowest and highest corners.
pub(crate) type ScreenBox = ([f64; 2], [f64; 2]);

/// The box round some points on screen, if there are any.
pub(crate) fn box_round(points: impl Iterator<Item = [f64; 2]>) -> Option<ScreenBox> {
    points.fold(None, |held, p| {
        let (low, high) = held.unwrap_or((p, p));
        Some((
            [low[0].min(p[0]), low[1].min(p[1])],
            [high[0].max(p[0]), high[1].max(p[1])],
        ))
    })
}

/// Whether two boxes on screen lie apart, with no point in both: then nothing in one can reach
/// anything in the other.
pub(crate) fn apart((low, high): ScreenBox, (other_low, other_high): ScreenBox) -> bool {
    (0..2).any(|axis| high[axis] < other_low[axis] || other_high[axis] < low[axis])
}

/// The box on screen round a box in the model, when all its corners are in front of the
/// camera: all of it then shows inside, as a box is convex and so is what it projects to.
pub(crate) fn box_on_screen(view: &Projector, (low, high): (Point, Point)) -> Option<ScreenBox> {
    let mut corners = [[0.0; 2]; 8];
    for (index, corner) in corners.iter_mut().enumerate() {
        let pick = |axis: usize| {
            if (index >> axis) & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        };
        *corner = view.project([pick(0), pick(1), pick(2)])?;
    }
    box_round(corners.into_iter())
}

/// Whether `p` is inside the triangle `a`, `b`, `c` on screen, whichever way round it runs.
pub(crate) fn inside_triangle(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let side =
        |u: [f64; 2], v: [f64; 2]| (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0]);
    let (ab, bc, ca) = (side(a, b), side(b, c), side(c, a));
    (ab >= 0.0 && bc >= 0.0 && ca >= 0.0) || (ab <= 0.0 && bc <= 0.0 && ca <= 0.0)
}

pub(crate) fn inside_box(p: [f64; 2], low: [f64; 2], high: [f64; 2]) -> bool {
    (0..2).all(|axis| low[axis] <= p[axis] && p[axis] <= high[axis])
}

/// Whether a segment reaches a box, by clipping it to the box one axis at a time
/// (the Liang-Barsky method).
pub(crate) fn touches_box(a: [f64; 2], b: [f64; 2], low: [f64; 2], high: [f64; 2]) -> bool {
    let (mut start, mut end) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        let step = b[axis] - a[axis];
        if step.abs() < 1e-12 {
            if a[axis] < low[axis] || a[axis] > high[axis] {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((low[axis] - a[axis]) / step, (high[axis] - a[axis]) / step);
        start = start.max(t0.min(t1));
        end = end.min(t0.max(t1));
        if start > end {
            return false;
        }
    }
    true
}

pub(crate) fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length < 1e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

/// The lowest and highest corners of a mesh.
pub(crate) fn mesh_box(mesh: &curva_kernel::BodyMesh) -> (Point, Point) {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for p in &mesh.positions {
        for axis in 0..3 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    (low, high)
}

/// How far along the line from `origin` in `direction` it enters the box, if it meets it.
pub(crate) fn enters_box(
    origin: Point,
    direction: Point,
    (low, high): (Point, Point),
) -> Option<f64> {
    let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
    for axis in 0..3 {
        if direction[axis].abs() < 1e-15 {
            if origin[axis] < low[axis] || origin[axis] > high[axis] {
                return None;
            }
            continue;
        }
        let a = (low[axis] - origin[axis]) / direction[axis];
        let b = (high[axis] - origin[axis]) / direction[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && far >= 0.0).then_some(near)
}

/// How far along the line from `origin` in `direction` it crosses the triangle, if it does
/// (Möller and Trumbore's method).
pub(crate) fn crosses_triangle(
    origin: Point,
    direction: Point,
    [a, b, c]: [Point; 3],
) -> Option<f64> {
    let sub = |p: Point, q: Point| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: Point, q: Point| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: Point, q: Point| {
        [
            p[1] * q[2] - p[2] * q[1],
            p[2] * q[0] - p[0] * q[2],
            p[0] * q[1] - p[1] * q[0],
        ]
    };
    let (ab, ac) = (sub(b, a), sub(c, a));
    let side = cross(direction, ac);
    let det = dot(ab, side);
    if det.abs() < 1e-15 {
        return None;
    }
    let to = sub(origin, a);
    let u = dot(to, side) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let up = cross(to, ab);
    let v = dot(direction, up) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some(dot(ac, up) / det)
}
