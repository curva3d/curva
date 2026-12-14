//! Bad numbers through Curva's public API come back as errors. None of them may reach a curve, a
//! body or a placement as NaN or infinity: the kernel refuses most of them, but Curva's own checks
//! decide before the kernel is asked, and some of those checks were missing.

use curva_kernel::{Body, Carry, Curve, Spacing};

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;

fn identity() -> [[f64; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn unit_box() -> Body {
    Body::cuboid([0.0; 3], [1.0; 3]).unwrap()
}

#[test]
fn a_box_with_a_bad_corner_or_size_is_refused() {
    assert!(Body::cuboid([NAN, 0.0, 0.0], [1.0; 3]).is_err());
    assert!(Body::cuboid([0.0; 3], [INF, 1.0, 1.0]).is_err());
    assert!(Body::cuboid([0.0; 3], [1.0, NAN, 1.0]).is_err());
    assert!(Body::cuboid([0.0; 3], [1.0; 3]).is_ok());
}

#[test]
fn a_box_on_a_bad_frame_is_refused() {
    assert!(Body::cuboid_on([NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0; 3]).is_err());
    assert!(Body::cuboid_on([0.0; 3], [INF, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0; 3]).is_err());
    assert!(Body::cuboid_on([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [NAN, 1.0, 1.0]).is_err());
}

#[test]
fn a_sphere_with_a_bad_centre_or_radius_is_refused() {
    assert!(Body::sphere([NAN, 0.0, 0.0], 1.0).is_err());
    assert!(Body::sphere([0.0; 3], INF).is_err());
    assert!(Body::sphere([0.0; 3], NAN).is_err());
}

#[test]
fn a_bad_extension_ask_is_refused() {
    let b = unit_box();
    for d in [0.0, -1.0, NAN, INF] {
        assert!(b.extended_at(0, d, Carry::Tangent).is_err(), "distance {d}");
    }
    assert!(b.extended_at(99, 1.0, Carry::Tangent).is_err());
}

#[test]
fn a_map_with_a_nan_or_infinite_entry_is_refused() {
    let b = unit_box();
    for row in 0..4 {
        for col in 0..4 {
            for v in [NAN, INF] {
                let mut m = identity();
                m[row][col] = v;
                assert!(b.transformed(m).is_err(), "entry [{row}][{col}] = {v}");
            }
        }
    }
}

#[test]
fn a_stretch_with_a_bad_number_is_refused() {
    let b = unit_box();
    assert!(b.stretched([NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0).is_err());
    assert!(b.stretched([0.0; 3], [INF, 0.0, 0.0], 2.0).is_err());
    assert!(b.stretched([0.0; 3], [1.0, 0.0, 0.0], NAN).is_err());
    assert!(b.stretched([0.0; 3], [1.0, 0.0, 0.0], INF).is_err());
}

#[test]
fn a_line_with_a_bad_end_is_refused() {
    assert!(Curve::line([NAN, 0.0, 0.0], [1.0, 0.0, 0.0]).is_err());
    assert!(Curve::line([0.0; 3], [1.0, INF, 0.0]).is_err());
    assert!(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).is_ok());
}

#[test]
fn a_circle_with_a_bad_centre_radius_or_axis_is_refused() {
    assert!(Curve::circle([NAN, 0.0, 0.0], 1.0).is_err());
    assert!(Curve::circle([0.0, INF, 0.0], 1.0).is_err());
    assert!(Curve::circle([0.0; 3], INF).is_err());
    assert!(Curve::circle_on([0.0; 3], 1.0, [NAN, 0.0, 0.0], [0.0, 1.0, 0.0]).is_err());
    assert!(Curve::circle([0.0; 3], 1.0).is_ok());
}

#[test]
fn an_arc_with_a_bad_point_is_refused() {
    let (centre, start, end) = ([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert!(Curve::arc([NAN, 0.0, 0.0], start, end, x, y).is_err());
    assert!(Curve::arc(centre, [INF, 0.0, 0.0], end, x, y).is_err());
    assert!(Curve::arc(centre, start, [0.0, NAN, 0.0], x, y).is_err());
    assert!(Curve::arc(centre, start, end, x, y).is_ok());
}

#[test]
fn a_polyline_with_a_bad_point_is_refused() {
    assert!(Curve::polyline(vec![[0.0; 3], [NAN, 0.0, 0.0]], false).is_err());
    assert!(Curve::polyline(vec![[0.0; 3], [1.0, INF, 0.0]], true).is_err());
    assert!(Curve::polyline(vec![[0.0; 3], [1.0, 0.0, 0.0]], false).is_ok());
}

#[test]
fn a_nurbs_curve_with_a_bad_point_weight_or_knot_is_refused() {
    let knots = vec![0.0, 0.0, 1.0, 1.0];
    let points = vec![[0.0; 3], [1.0, 0.0, 0.0]];
    assert!(Curve::nurbs(1, knots.clone(), vec![[0.0; 3], [NAN, 0.0, 0.0]], vec![]).is_err());
    assert!(Curve::nurbs(1, knots.clone(), vec![[0.0; 3], [INF, 0.0, 0.0]], vec![]).is_err());
    assert!(Curve::nurbs(1, knots.clone(), points.clone(), vec![1.0, NAN]).is_err());
    assert!(Curve::nurbs(1, vec![0.0, NAN, 1.0, 1.0], points.clone(), vec![]).is_err());
    assert!(Curve::nurbs(1, knots, points, vec![]).is_ok());
}

#[test]
fn an_interpolated_curve_with_a_bad_point_is_refused() {
    let bad = vec![[0.0; 3], [1.0, NAN, 0.0], [2.0, 0.0, 0.0]];
    assert!(Curve::interpolated(bad, false).is_err());
    let bad = vec![[0.0; 3], [1.0, 0.0, 0.0], [2.0, INF, 0.0]];
    assert!(Curve::interpolated(bad, false).is_err());
    let good = vec![[0.0; 3], [1.0, 0.0, 0.0], [2.0, 1.0, 0.0]];
    assert!(Curve::interpolated(good, false).is_ok());
}

#[test]
fn a_fitted_curve_with_a_bad_point_or_end_is_refused() {
    let good = vec![[0.0; 3], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0]];
    let bad = vec![[0.0; 3], [NAN, 1.0, 0.0], [2.0, 0.0, 0.0]];
    assert!(Curve::fitted(bad.clone(), false, None, None, Spacing::Chord).is_err());
    assert!(Curve::fitted(bad, true, None, None, Spacing::Uniform).is_err());
    let nan_start = Some([NAN, 0.0, 0.0]);
    assert!(Curve::fitted(good.clone(), false, nan_start, None, Spacing::Chord).is_err());
    let inf_end = Some([0.0, INF, 0.0]);
    assert!(Curve::fitted(good.clone(), false, None, inf_end, Spacing::Uniform).is_err());
    assert!(Curve::fitted(good, false, None, None, Spacing::Chord).is_ok());
}

#[test]
fn a_curve_mapped_by_a_bad_number_is_refused() {
    let line = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
    let mut m = identity();
    m[3][0] = NAN;
    assert!(line.mapped_affine(m).is_err());
    let mut m = identity();
    m[0][0] = INF;
    assert!(line.mapped_affine(m).is_err());
}

#[test]
fn dividing_by_a_bad_length_is_refused() {
    let line = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
    assert!(line.divided_by_length(NAN).is_err());
    assert!(line.divided_by_length(INF).is_err());
    assert!(line.divided_by_length(3.0).is_ok());
}
