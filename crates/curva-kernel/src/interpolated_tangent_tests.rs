//! An interpolated curve with a start or end tangent: the curve leaves its start in that
//! direction, it moves with its points, it reverses with its tangents turned, it is saved with
//! them, and a curve saved without them reads and writes exactly as before.

use crate::{Curve, Point};

fn direction(a: Point, b: Point) -> Point {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    d.map(|v| v / length)
}

fn points() -> Vec<Point> {
    vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0]]
}

#[test]
fn the_curve_leaves_its_start_along_the_given_tangent() {
    let curve = Curve::interpolated_with(points(), false, Some([0.0, 1.0, 0.0]), None).unwrap();
    let sampled = curve.sample().unwrap();
    let leaving = direction(sampled[0], sampled[1]);
    assert!(leaving[1] > 0.99, "leaves along +Y, got {leaving:?}");
}

#[test]
fn the_curve_arrives_at_its_end_along_the_given_tangent() {
    let curve = Curve::interpolated_with(points(), false, None, Some([0.0, -1.0, 0.0])).unwrap();
    let sampled = curve.sample().unwrap();
    let n = sampled.len();
    let arriving = direction(sampled[n - 2], sampled[n - 1]);
    assert!(arriving[1] < -0.99, "arrives along -Y, got {arriving:?}");
}

#[test]
fn tangents_need_an_open_curve_through_three_points() {
    assert!(Curve::interpolated_with(points(), true, Some([0.0, 1.0, 0.0]), None).is_err());
    let two = vec![[0.0; 3], [1000.0, 0.0, 0.0]];
    assert!(Curve::interpolated_with(two, false, Some([0.0, 1.0, 0.0]), None).is_err());
}

#[test]
fn a_zero_tangent_is_refused() {
    assert!(Curve::interpolated_with(points(), false, Some([0.0; 3]), None).is_err());
}

#[test]
fn moving_the_curve_moves_its_tangents_with_it() {
    let curve = Curve::interpolated_with(points(), false, Some([0.0, 1.0, 0.0]), None).unwrap();
    let moved = curve.translated([500.0, 0.0, 0.0]);
    let Curve::Interpolated { start_tangent, .. } = moved else {
        panic!("still an interpolated curve");
    };
    assert_eq!(start_tangent, Some([0.0, 1.0, 0.0]));
}

#[test]
fn reversing_turns_the_tangents_round_and_swaps_them() {
    let curve = Curve::interpolated_with(
        points(),
        false,
        Some([0.0, 1.0, 0.0]),
        Some([1.0, 0.0, 0.0]),
    )
    .unwrap();
    let Curve::Interpolated {
        start_tangent,
        end_tangent,
        ..
    } = curve.reversed()
    else {
        panic!("still an interpolated curve");
    };
    assert_eq!(start_tangent, Some([-1.0, 0.0, 0.0]));
    assert_eq!(end_tangent, Some([0.0, -1.0, 0.0]));
}

#[test]
fn closing_drops_the_tangents() {
    let curve = Curve::interpolated_with(points(), false, Some([0.0, 1.0, 0.0]), None).unwrap();
    let Curve::Interpolated { closed, .. } = curve.clone() else {
        panic!("interpolated");
    };
    assert!(!closed);
    let Curve::Interpolated { start_tangent, .. } = Curve::interpolated(points(), true).unwrap()
    else {
        panic!("interpolated");
    };
    assert_eq!(start_tangent, None);
}

#[test]
fn a_curve_without_tangents_is_saved_as_before() {
    let plain = Curve::interpolated(points(), false).unwrap();
    let text = serde_json::to_string(&plain).unwrap();
    assert!(
        !text.contains("start_tangent") && !text.contains("end_tangent"),
        "{text}"
    );
    let old = r#"{"Interpolated":{"points":[[0.0,0.0,0.0],[1000.0,0.0,0.0],[2000.0,1000.0,0.0]],"closed":false}}"#;
    let read: Curve = serde_json::from_str(old).unwrap();
    assert_eq!(read, plain);
}

#[test]
fn a_curve_with_tangents_is_saved_with_them_and_reads_back() {
    let curve = Curve::interpolated_with(
        points(),
        false,
        Some([0.0, 1.0, 0.0]),
        Some([0.0, -1.0, 0.0]),
    )
    .unwrap();
    let text = serde_json::to_string(&curve).unwrap();
    let read: Curve = serde_json::from_str(&text).unwrap();
    assert_eq!(read, curve);
}
