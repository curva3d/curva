//! A rectangle drawn as a closed outline (a floor opening, a shaft), changed by its grips and sizes. Each change
//! keeps it a rectangle at any angle: a corner moves with the two sides at it turning to meet it, a side moves
//! parallel to itself, the whole moves as one, and a side's length is set with the far side moving with it. Pure
//! geometry in plan (the z of the outline is kept), in the outline's own units. A side shorter than the least
//! allowed is refused.

use curva_kernel::Point;

/// The four corners of a closed rectangle, in order, when `points` is one: four corners, or the four with the
/// closing point repeated. None for any other outline, or one whose corners are not right angles.
#[must_use]
pub fn rectangle(points: &[Point]) -> Option<[Point; 4]> {
    let corners: [Point; 4] = match points {
        [a, b, c, d] => [*a, *b, *c, *d],
        [a, b, c, d, e] if same_plan(*a, *e) => [*a, *b, *c, *d],
        _ => return None,
    };
    for k in 0..4 {
        let a = plan(corners[(k + 1) % 4], corners[k]);
        let b = plan(corners[(k + 3) % 4], corners[k]);
        let (la, lb) = (length(a), length(b));
        if la <= 0.0 || lb <= 0.0 || dot(a, b).abs() > 1e-6 * la * lb {
            return None;
        }
    }
    Some(corners)
}

/// Moves corner `k` to `to` in plan, keeping the rectangle: the corner opposite stays, and the two sides at it
/// turn to meet the point. None when a side would be shorter than `least`.
#[must_use]
pub fn move_corner(c: [Point; 4], k: usize, to: Point, least: f64) -> Option<[Point; 4]> {
    let j = (k + 2) % 4;
    let o = c[j];
    let u = unit(plan(c[(j + 1) % 4], o))?;
    let v = unit(plan(c[(j + 3) % 4], o))?;
    let d = plan(to, o);
    let (a, b) = (dot(d, u), dot(d, v));
    if a.abs() < least || b.abs() < least {
        return None;
    }
    let along = shift(o, u, a);
    let mut out = c;
    out[j] = o;
    out[(j + 1) % 4] = along;
    out[k] = shift(along, v, b);
    out[(j + 3) % 4] = shift(o, v, b);
    Some(out)
}

/// The unit normal of side `s` (the side from corner `s` to corner `s + 1`), in plan. None for a side with no
/// length.
#[must_use]
pub fn side_normal(c: [Point; 4], s: usize) -> Option<[f64; 2]> {
    let e = plan(c[(s + 1) % 4], c[s]);
    let n = unit([-e[1], e[0], 0.0])?;
    Some([n[0], n[1]])
}

/// Moves side `s` by `distance` along its normal, parallel to itself: its two corners move, and the rectangle
/// stays. None for a side with no length.
#[must_use]
pub fn move_side(c: [Point; 4], s: usize, distance: f64) -> Option<[Point; 4]> {
    let n = side_normal(c, s)?;
    let step = [n[0] * distance, n[1] * distance, 0.0];
    let mut out = c;
    out[s] = add(out[s], step);
    out[(s + 1) % 4] = add(out[(s + 1) % 4], step);
    Some(out)
}

/// Moves the whole rectangle by `offset` in plan.
#[must_use]
pub fn move_all(c: [Point; 4], offset: [f64; 2]) -> [Point; 4] {
    c.map(|p| add(p, [offset[0], offset[1], 0.0]))
}

/// Sets the length of side `s` to `length`, keeping its first corner: the side's second corner and the far corner
/// of the opposite side move along the side. None for a length not above zero, or a side with no length.
#[must_use]
pub fn set_side_length(c: [Point; 4], s: usize, length: f64) -> Option<[Point; 4]> {
    if !(length > 0.0) {
        return None;
    }
    let e = plan(c[(s + 1) % 4], c[s]);
    let dir = unit(e)?;
    let delta = scale(dir, length - self::length(e));
    let mut out = c;
    out[(s + 1) % 4] = add(out[(s + 1) % 4], delta);
    out[(s + 2) % 4] = add(out[(s + 2) % 4], delta);
    Some(out)
}

/// The side lengths of a rectangle, from corner 0 to corner 1 (the first side) and from corner 1 to corner 2.
#[must_use]
pub fn side_lengths(c: [Point; 4]) -> [f64; 2] {
    [length(plan(c[1], c[0])), length(plan(c[2], c[1]))]
}

fn same_plan(a: Point, b: Point) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

fn plan(a: Point, b: Point) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], 0.0]
}

fn add(p: Point, v: [f64; 3]) -> Point {
    [p[0] + v[0], p[1] + v[1], p[2] + v[2]]
}

fn shift(p: Point, v: [f64; 2], by: f64) -> Point {
    [p[0] + v[0] * by, p[1] + v[1] * by, p[2]]
}

fn scale(v: [f64; 3], by: f64) -> [f64; 3] {
    [v[0] * by, v[1] * by, v[2] * by]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn length(v: [f64; 3]) -> f64 {
    v[0].hypot(v[1])
}

/// The unit vector of a plan vector, or None for no length.
fn unit(v: [f64; 3]) -> Option<[f64; 2]> {
    let l = length(v);
    (l > 0.0).then(|| [v[0] / l, v[1] / l])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `width` by `depth` rectangle turned by `turn` radians about the origin, corners in order.
    fn turned(width: f64, depth: f64, turn: f64) -> [Point; 4] {
        let (s, c) = turn.sin_cos();
        [[0.0, 0.0], [width, 0.0], [width, depth], [0.0, depth]]
            .map(|[x, y]| [x * c - y * s, x * s + y * c, 0.0])
    }

    fn right_angles(c: [Point; 4]) -> bool {
        (0..4).all(|k| {
            let a = plan(c[(k + 1) % 4], c[k]);
            let b = plan(c[(k + 3) % 4], c[k]);
            dot(a, b).abs() < 1e-6 * length(a) * length(b)
        })
    }

    fn close(a: Point, b: Point) -> bool {
        (0..2).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    #[test]
    fn a_turned_rectangle_is_recognised_and_a_trapezoid_is_not() {
        let r = turned(4000.0, 2700.0, 0.5);
        assert_eq!(rectangle(&r), Some(r));
        let mut closed = r.to_vec();
        closed.push(r[0]);
        assert_eq!(rectangle(&closed), Some(r));
        assert_eq!(
            rectangle(&[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [3.0, 2.0, 0.0],
                [0.0, 2.0, 0.0]
            ]),
            None
        );
    }

    #[test]
    fn a_corner_moves_with_its_sides_turning_and_the_opposite_corner_stays_at_any_angle() {
        let c = turned(4000.0, 2700.0, 0.5);
        let k = 2;
        let to = add(c[k], [600.0, 300.0, 0.0]);
        let moved = move_corner(c, k, to, 100.0).expect("a rectangle");
        assert!(right_angles(moved), "still a rectangle");
        assert!(
            close(moved[(k + 2) % 4], c[(k + 2) % 4]),
            "the opposite corner stays"
        );
        assert!(
            close(moved[k], to),
            "the dragged corner lands on the pointer"
        );
    }

    #[test]
    fn a_corner_pulled_too_near_its_opposite_is_refused() {
        let c = turned(4000.0, 2700.0, 0.0);
        let to = [c[0][0] + 50.0, c[0][1] + 50.0, 0.0];
        // Corner 2 is opposite corner 0: pulling it to 50 mm from corner 0 is under the least side.
        assert_eq!(move_corner(c, 2, to, 100.0), None);
    }

    #[test]
    fn a_side_moves_parallel_and_the_rectangle_stays() {
        let c = turned(4000.0, 2700.0, 0.3);
        let n = side_normal(c, 0).expect("a normal");
        let moved = move_side(c, 0, 500.0).expect("a side");
        assert!(right_angles(moved));
        assert!(close(
            moved[0],
            add(c[0], [n[0] * 500.0, n[1] * 500.0, 0.0])
        ));
        assert!(close(moved[2], c[2]), "the far side stays");
    }

    #[test]
    fn the_whole_moves_by_the_offset() {
        let c = turned(4000.0, 2700.0, 0.3);
        let moved = move_all(c, [1000.0, -500.0]);
        assert!(close(moved[1], add(c[1], [1000.0, -500.0, 0.0])));
        assert!(right_angles(moved));
    }

    #[test]
    fn a_typed_side_length_keeps_the_first_corner_and_the_rectangle_in_both_units() {
        // In millimetres: a 4000 by 2700 opening, its first side typed to 5000 mm.
        let mm = turned(4000.0, 2700.0, 0.0);
        let widened = set_side_length(mm, 0, 5000.0).expect("a side");
        assert!(right_angles(widened));
        assert!((side_lengths(widened)[0] - 5000.0).abs() < 1e-6);
        assert!(close(widened[0], mm[0]), "the first corner stays");
        // In metres the same opening is 4.0 by 2.7, and 5000 mm is 5.0 model units.
        let m = turned(4.0, 2.7, 0.0);
        let widened_m = set_side_length(m, 0, 5.0).expect("a side");
        assert!((side_lengths(widened_m)[0] - 5.0).abs() < 1e-9);
        assert!(set_side_length(m, 0, 0.0).is_none());
    }
}
