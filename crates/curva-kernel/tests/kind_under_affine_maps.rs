//! A curve keeps its kind under the maps Rhino 8 keeps it under (`curva3d/curva#1188`): a line
//! and a polyline under any affine map, a circle and an arc under a similarity (a move, a turn, a
//! mirror or a uniform scale), and a joined curve part by part. The other maps give NURBS, as
//! before. The table is in `docs/commands/rhino-reference.md`.

use curva_kernel::{Curve, Point};

type Map = [[f64; 4]; 4];

const ZERO: Point = [0.0; 3];
const AXES: [Point; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A map given by the images of x, y and z (the rows of its linear part) and the move.
fn from_images(images: [Point; 3], by: Point) -> Map {
    let mut m = [[0.0; 4]; 4];
    for (row, image) in m.iter_mut().zip(images) {
        row[..3].copy_from_slice(&image);
    }
    m[3] = [by[0], by[1], by[2], 1.0];
    m
}

/// A turn by `angle` about an axis through the origin, scaled by `factor`, then moved by `by`.
fn turned(axis: Point, angle: f64, factor: f64, by: Point) -> Map {
    let length = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
    let k = axis.map(|v| v / length);
    let (sin, cos) = angle.sin_cos();
    let image = |v: Point| -> Point {
        let cross = [
            k[1] * v[2] - k[2] * v[1],
            k[2] * v[0] - k[0] * v[2],
            k[0] * v[1] - k[1] * v[0],
        ];
        let along = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
        std::array::from_fn(|i| factor * (v[i] * cos + cross[i] * sin + k[i] * along * (1.0 - cos)))
    };
    from_images(AXES.map(image), by)
}

/// The maps of Rhino's table, by name.
fn every_map() -> Vec<(&'static str, Map)> {
    vec![
        ("move", from_images(AXES, [5.0, -2.0, 1.0])),
        ("turn about Z", turned([0.0, 0.0, 1.0], 0.8, 1.0, ZERO)),
        (
            "turn about a tilted axis",
            turned([1.0, 2.0, 2.0], 1.1, 1.0, [3.0, 0.0, -4.0]),
        ),
        (
            "mirror",
            from_images([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]], ZERO),
        ),
        ("uniform scale", turned([0.0, 0.0, 1.0], 0.0, 2.5, ZERO)),
        (
            "scale in X only",
            from_images([[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ZERO),
        ),
        (
            "shear",
            from_images([[1.0, 0.0, 0.0], [0.5, 1.0, 0.0], [0.0, 0.0, 1.0]], ZERO),
        ),
        (
            "flatten to Z = 0",
            from_images([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]], ZERO),
        ),
    ]
}

fn map_named(name: &str) -> Map {
    every_map().into_iter().find(|(n, _)| *n == name).unwrap().1
}

/// The maps that are similarities: a move, a turn about an axis, a mirror and a uniform scale.
fn similarities() -> Vec<(&'static str, Map)> {
    every_map()
        .into_iter()
        .filter(|(name, _)| {
            matches!(
                *name,
                "move" | "turn about Z" | "turn about a tilted axis" | "mirror" | "uniform scale"
            )
        })
        .collect()
}

fn apply(m: Map, p: Point) -> Point {
    std::array::from_fn(|j| p[0] * m[0][j] + p[1] * m[1][j] + p[2] * m[2][j] + m[3][j])
}

/// The length of the image of x, which is the scale of a similarity.
fn scale_of(m: Map) -> f64 {
    (0..3).map(|j| m[0][j] * m[0][j]).sum::<f64>().sqrt()
}

fn same(a: Point, b: Point) {
    for (x, y) in a.iter().zip(b) {
        assert!(
            (x - y).abs() <= 1e-9 * y.abs().max(1.0),
            "{a:?} is not {b:?}"
        );
    }
}

/// The start, middle and end of an arc, worked out from its frame.
fn arc_points(c: &Curve) -> [Point; 3] {
    let Curve::Arc {
        centre,
        radius,
        x,
        y,
        sweep,
    } = c
    else {
        panic!("not an arc");
    };
    let at = |t: f64| -> Point {
        std::array::from_fn(|i| centre[i] + radius * (t.cos() * x[i] + t.sin() * y[i]))
    };
    [at(0.0), at(sweep / 2.0), at(*sweep)]
}

fn quarter_arc() -> Curve {
    Curve::arc(
        [1.0, 2.0, 3.0],
        [3.0, 2.0, 3.0],
        [1.0, 4.0, 3.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    )
    .unwrap()
}

fn whole_circle() -> Curve {
    Curve::circle_on([1.0, 2.0, 3.0], 2.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap()
}

#[test]
fn lines_and_polylines_keep_their_kind_under_every_affine_map() {
    let line = Curve::line([0.0, 0.0, 1.0], [3.0, 4.0, 2.0]).unwrap();
    let points = vec![
        [0.0, 0.0, 0.0],
        [4.0, 0.0, 1.0],
        [4.0, 3.0, 0.0],
        [0.0, 3.0, 2.0],
    ];
    let poly = Curve::polyline(points.clone(), false).unwrap();
    for (name, m) in every_map() {
        let Curve::Line { start, end } = line.mapped_affine_keeping_kind(m).unwrap() else {
            panic!("a line became something else under {name}");
        };
        same(start, apply(m, [0.0, 0.0, 1.0]));
        same(end, apply(m, [3.0, 4.0, 2.0]));
        let Curve::Polyline {
            points: mapped,
            closed,
        } = poly.mapped_affine_keeping_kind(m).unwrap()
        else {
            panic!("a polyline became something else under {name}");
        };
        assert!(!closed);
        assert_eq!(mapped.len(), points.len());
        for (got, p) in mapped.iter().zip(&points) {
            same(*got, apply(m, *p));
        }
    }
}

#[test]
fn arcs_and_circles_keep_their_kind_under_a_similarity() {
    let arc = quarter_arc();
    let circle = whole_circle();
    for (name, m) in similarities() {
        let kept = arc.mapped_affine_keeping_kind(m).unwrap();
        assert!(
            matches!(kept, Curve::Arc { .. }),
            "an arc became something else under {name}"
        );
        let [start, middle, end] = arc_points(&arc);
        let [k_start, k_middle, k_end] = arc_points(&kept);
        same(k_start, apply(m, start));
        same(k_middle, apply(m, middle));
        same(k_end, apply(m, end));

        let Curve::Circle { centre, radius, .. } = circle.mapped_affine_keeping_kind(m).unwrap()
        else {
            panic!("a circle became something else under {name}");
        };
        same(centre, apply(m, [1.0, 2.0, 3.0]));
        assert!(
            (radius - 2.0 * scale_of(m)).abs() <= 1e-9 * radius,
            "{name}"
        );
    }
}

#[test]
fn arcs_and_circles_become_nurbs_under_the_other_maps() {
    let arc = quarter_arc();
    let circle = whole_circle();
    for name in ["scale in X only", "shear", "flatten to Z = 0"] {
        let m = map_named(name);
        assert!(
            matches!(
                arc.mapped_affine_keeping_kind(m).unwrap(),
                Curve::Nurbs { .. }
            ),
            "an arc under {name}"
        );
        assert!(
            matches!(
                circle.mapped_affine_keeping_kind(m).unwrap(),
                Curve::Nurbs { .. }
            ),
            "a circle under {name}"
        );
    }
}

#[test]
fn a_mirrored_arc_keeps_its_start_middle_and_end() {
    let arc = Curve::arc(
        [0.0; 3],
        [2.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    )
    .unwrap();
    let kept = arc.mapped_affine_keeping_kind(map_named("mirror")).unwrap();
    let [start, middle, end] = arc_points(&kept);
    let h = 2.0 * std::f64::consts::FRAC_1_SQRT_2;
    same(start, [2.0, 0.0, 0.0]);
    same(middle, [h, -h, 0.0]);
    same(end, [0.0, -2.0, 0.0]);
}

#[test]
fn a_joined_curve_keeps_the_kind_of_each_part() {
    let line = Curve::line([0.0; 3], [2.0, 0.0, 0.0]).unwrap();
    let arc = Curve::arc(
        [2.0, 2.0, 0.0],
        [2.0, 0.0, 0.0],
        [4.0, 2.0, 0.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
    )
    .unwrap();
    let joined = Curve::compound(vec![line, arc]).unwrap();
    let moved = joined
        .mapped_affine_keeping_kind(map_named("move"))
        .unwrap();
    let Curve::Compound { segments } = &moved else {
        panic!("the joined curve lost its parts");
    };
    assert!(matches!(segments[0], Curve::Line { .. }));
    assert!(matches!(segments[1], Curve::Arc { .. }));
    let scaled = joined
        .mapped_affine_keeping_kind(map_named("scale in X only"))
        .unwrap();
    let Curve::Compound { segments } = &scaled else {
        panic!("the joined curve lost its parts");
    };
    assert!(matches!(segments[0], Curve::Line { .. }));
    assert!(matches!(segments[1], Curve::Nurbs { .. }));
}

#[test]
fn a_segment_that_a_map_flattens_to_nothing_falls_back_to_what_mapping_gives() {
    let flatten = map_named("flatten to Z = 0");
    let vertical = Curve::line([0.0, 0.0, 0.0], [0.0, 0.0, 5.0]).unwrap();
    let bent = Curve::polyline(
        vec![[0.0, 0.0, 0.0], [0.0, 0.0, 5.0], [3.0, 0.0, 5.0]],
        false,
    )
    .unwrap();
    for c in [vertical, bent] {
        match (
            c.mapped_affine_keeping_kind(flatten),
            c.mapped_affine(flatten),
        ) {
            (Ok(kept), Ok(today)) => assert_eq!(
                std::mem::discriminant(&kept),
                std::mem::discriminant(&today)
            ),
            (Err(_), Err(_)) => {}
            _ => panic!("the fallback fails differently from mapping"),
        }
    }
}

#[test]
fn a_similarity_is_judged_with_a_relative_tolerance() {
    let arc = quarter_arc();
    let nudged = |by: f64| {
        from_images(
            [
                [2.0, 0.0, 0.0],
                [0.0, 2.0 * (1.0 + by), 0.0],
                [0.0, 0.0, 2.0],
            ],
            ZERO,
        )
    };
    assert!(matches!(
        arc.mapped_affine_keeping_kind(nudged(1e-12)).unwrap(),
        Curve::Arc { .. }
    ));
    assert!(matches!(
        arc.mapped_affine_keeping_kind(nudged(1e-6)).unwrap(),
        Curve::Nurbs { .. }
    ));
}

#[test]
fn a_circle_and_an_arc_far_from_the_origin_turn_and_scale_as_circles_and_arcs() {
    let far = [1.0e6, -2.0e6, 5.0e3];
    let circle = Curve::circle_on(far, 3.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap();
    let arc = Curve::arc(
        far,
        [far[0] + 3.0, far[1], far[2]],
        [far[0], far[1] + 3.0, far[2]],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    )
    .unwrap();
    let m = turned([1.0, 2.0, 2.0], 0.7, 2.5, [1.0e4, -3.0e4, 2.0e3]);
    let Curve::Circle {
        centre,
        radius,
        x,
        y,
    } = circle.mapped_affine_keeping_kind(m).unwrap()
    else {
        panic!("a circle far from the origin became something else");
    };
    same(centre, apply(m, far));
    assert!((radius - 7.5).abs() <= 1e-9 * 7.5);
    let length = |v: Point| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    assert!((length(x) - 1.0).abs() <= 1e-9 && (length(y) - 1.0).abs() <= 1e-9);
    let [start, middle, end] = arc_points(&arc);
    let kept = arc.mapped_affine_keeping_kind(m).unwrap();
    let [k_start, k_middle, k_end] = arc_points(&kept);
    same(k_start, apply(m, start));
    same(k_middle, apply(m, middle));
    same(k_end, apply(m, end));
}
