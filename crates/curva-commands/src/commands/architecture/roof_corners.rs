//! The four corners of a roof drawn by two corners, or by three points: its edge and the width
//! it reaches from that edge. Both are plan outlines of `Roof`, read by its steps.

use curva_kernel::Point;

/// The four corners of a rectangle on the plan, from two opposite corners, in order around it.
/// Empty while there are fewer than two, or when the two are in line.
pub(super) fn two_corners(points: &[Point]) -> Vec<Point> {
    let [a, b, ..] = points else {
        return Vec::new();
    };
    if a[0] == b[0] || a[1] == b[1] {
        return Vec::new();
    }
    vec![*a, [b[0], a[1], a[2]], *b, [a[0], b[1], a[2]]]
}

/// The four corners of a roof drawn by three points: the start and end of one edge, then the third
/// point, which sets how far the roof reaches from that edge, on the side it is picked. Empty
/// while fewer than three points are given, or the edge has no length or the third point lies on it.
pub(super) fn three_point_corners(points: &[Point]) -> Vec<Point> {
    let [a, b, c] = match points {
        [a, b, c, ..] => [*a, *b, *c],
        _ => return Vec::new(),
    };
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return Vec::new();
    }
    // The unit normal to the edge, and how far the third point lies along it.
    let normal = [-dy / length, dx / length];
    let width = (c[0] - a[0]) * normal[0] + (c[1] - a[1]) * normal[1];
    if width == 0.0 {
        return Vec::new();
    }
    let across = |p: Point| -> Point { [p[0] + normal[0] * width, p[1] + normal[1] * width, p[2]] };
    vec![a, b, across(b), across(a)]
}

#[cfg(test)]
mod two_corner_tests {
    use super::two_corners;

    #[test]
    fn two_opposite_corners_make_the_four_corners_of_their_rectangle() {
        let corners = two_corners(&[[0.0, 0.0, 0.0], [6000.0, 4000.0, 0.0]]);
        assert_eq!(
            corners,
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ]
        );
    }

    #[test]
    fn corners_in_line_or_one_corner_make_no_roof() {
        assert!(two_corners(&[[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]).is_empty());
        assert!(two_corners(&[[0.0, 0.0, 0.0]]).is_empty());
    }
}
