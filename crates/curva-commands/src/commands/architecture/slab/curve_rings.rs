//! Tests of slabs made from curves.

use super::*;

/// A rectangle 4000 by 2000 with its corners rounded by 300, as lines and arcs.
#[test]
fn a_rounded_rectangle_keeps_its_straight_sides_and_divides_only_its_arcs() {
    let rectangle = Curve::polyline(
        vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 2000.0, 0.0],
            [0.0, 2000.0, 0.0],
        ],
        true,
    )
    .expect("a rectangle");
    let rounded = rectangle.fillet_corners(300.0).expect("rounded corners");
    let corners = divided_ring(&rounded, 1.0).expect("a ring");
    let mut looped = corners.clone();
    looped.push(corners[0]);
    let side =
        |on: fn(&Point) -> bool| looped.windows(2).filter(|w| on(&w[0]) && on(&w[1])).count();
    assert_eq!(side(|p| p[1].abs() < 1e-6), 1, "the bottom is one side");
    assert_eq!(
        side(|p| (p[0] - 4000.0).abs() < 1e-6),
        1,
        "the right is one side"
    );
    assert_eq!(
        side(|p| (p[1] - 2000.0).abs() < 1e-6),
        1,
        "the top is one side"
    );
    assert_eq!(side(|p| p[0].abs() < 1e-6), 1, "the left is one side");
    assert!(corners.len() > 8, "the arcs are divided");
}
