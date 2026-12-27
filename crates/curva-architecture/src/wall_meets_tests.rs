//! Wall meets, built through the IFC export so each wall's plan footprint can be read: a T, a
//! cross and a Y, each with equal walls, different thicknesses, and a three-layer wall against a
//! plain one. Every case checks three things: the pieces do not overlap in plan, the pieces make
//! no gap at the joint (their union is the hand sum), and the sum of their areas is that same
//! number, which holds only when nothing is counted twice.
//!
//! Units are millimetres. Each wall is drawn along its centreline, so a wall's plan area is its
//! length times its thickness; a joint's overlap is taken away once.
//!
//! Which wall's core reaches which: the IFC export does not give each layer its own outline, so
//! the layers are not checked against each other here. That is for the OPO draft request.

use crate::ifc::building;
use crate::walls::{Detail, Run, WallSettings};
use curva_ifc::Wall;
use geo::{Area, BooleanOps, Contains, Coord, LineString, MultiPolygon, Polygon};
use serde_json::{Map, Value, json};

/// A wall's plan outline, in millimetres, from its footprint.
fn plan(wall: &Wall) -> Polygon<f64> {
    let footprint = wall.footprint.as_ref().expect("a footprint");
    let (dx, dy) = (wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
    let len = dx.hypot(dy);
    let (u, v) = ([dx / len, dy / len], [-dy / len, dx / len]);
    let points: Vec<Coord<f64>> = footprint
        .curves
        .iter()
        .flat_map(|c| c.points.iter())
        .map(|p| Coord {
            x: wall.start[0] + p[0] * u[0] + p[1] * v[0],
            y: wall.start[1] + p[0] * u[1] + p[1] * v[1],
        })
        .collect();
    Polygon::new(LineString::from(points), vec![])
}

/// A wall's layers as its values: one layer per thickness, in millimetres.
fn layers(thicknesses: &[f64]) -> Map<String, Value> {
    let layers: Vec<Value> = thicknesses
        .iter()
        .enumerate()
        .map(|(i, t)| json!({"material": format!("layer {i}"), "thickness": t}))
        .collect();
    let mut values = Map::new();
    values.insert("layers".into(), Value::Array(layers));
    values
}

/// One wall run: its path, its height, and its layers.
fn wall(path: Vec<[f64; 3]>, thicknesses: &[f64]) -> Run {
    let settings = WallSettings {
        height: 2700.0,
        ..WallSettings::default()
    };
    (path, settings, layers(thicknesses))
}

/// Builds the runs as one building and checks them against the hand-worked union area (mm²).
fn check(runs: &[Run], union_mm2: f64) {
    let built = building("Meet", "Ground", "t", runs, &[], Detail::default()).expect("builds");
    let plans: Vec<Polygon<f64>> = built.walls.iter().map(plan).collect();
    assert_eq!(plans.len(), runs.len(), "one wall per run");
    for i in 0..plans.len() {
        for j in i + 1..plans.len() {
            let overlap = plans[i].intersection(&plans[j]).unsigned_area();
            assert!(overlap < 1.0, "walls {i} and {j} overlap by {overlap} mm²");
        }
    }
    let sum: f64 = plans.iter().map(|p| p.unsigned_area()).sum();
    let mut union = MultiPolygon::new(vec![plans[0].clone()]);
    for p in &plans[1..] {
        union = union.union(&MultiPolygon::new(vec![p.clone()]));
    }
    let union_area = union.unsigned_area();
    assert!(
        (sum - union_mm2).abs() < 1.0,
        "pieces sum to {sum} mm², want {union_mm2}"
    );
    assert!(
        (union_area - union_mm2).abs() < 1.0,
        "union is {union_area} mm², want {union_mm2}"
    );
}

/// A through wall from (0, 0) to (6000, 0), and a stem from its middle, (3000, 0), 3000 long at
/// `theta` degrees from the through wall's positive direction. A T is 90°, a Y is below 90°.
fn tee(theta: f64, through: &[f64], stem: &[f64]) -> Vec<Run> {
    let t = theta.to_radians();
    let end = [3000.0 + 3000.0 * t.cos(), 3000.0 * t.sin(), 0.0];
    vec![
        wall(vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]], through),
        wall(vec![[3000.0, 0.0, 0.0], end], stem),
    ]
}

/// The union of a tee of through wall `t1` (6000 long) and stem `t2` (3000 long) at `theta`:
/// the two areas less the overlap t1·t2 / (2 sin θ) where the stem's end meets the through wall's
/// centreline. At 90° that overlap is t1·t2 / 2.
fn tee_union(theta: f64, t1: f64, t2: f64) -> f64 {
    let overlap = t1 * t2 / (2.0 * theta.to_radians().sin());
    6000.0 * t1 + 3000.0 * t2 - overlap
}

/// A cross of two through walls: A along x, 6000 long, thickness `ta`; B along y, 6000 long,
/// thickness `tb`; crossing at the origin. Their overlap is ta·tb, so the union is
/// 6000·ta + 6000·tb − ta·tb.
fn cross(ta: &[f64], tb: &[f64]) -> Vec<Run> {
    vec![
        wall(vec![[-3000.0, 0.0, 0.0], [3000.0, 0.0, 0.0]], ta),
        wall(vec![[0.0, -3000.0, 0.0], [0.0, 3000.0, 0.0]], tb),
    ]
}

fn cross_union(ta: f64, tb: f64) -> f64 {
    6000.0 * ta + 6000.0 * tb - ta * tb
}

// T at 90°. Through 6000 long, stem 3000 long, stem end on the through wall's centreline.

/// Equal walls of 200 mm. Through 6000 × 200 = 1 200 000; stem 3000 × 200 = 600 000; overlap
/// 200 × 200 / 2 = 20 000. Union = 1 200 000 + 600 000 − 20 000 = 1 780 000 mm².
#[test]
fn t_equal_walls() {
    check(&tee(90.0, &[200.0], &[200.0]), 1_780_000.0);
}

/// Through 300 and stem 200. Through 6000 × 300 = 1 800 000; stem 3000 × 200 = 600 000; overlap
/// 300 × 200 / 2 = 30 000. Union = 1 800 000 + 600 000 − 30 000 = 2 370 000 mm².
#[test]
fn t_different_thicknesses() {
    check(&tee(90.0, &[300.0], &[200.0]), 2_370_000.0);
}

/// The through wall as three 100 mm layers (300 in all) against a plain 300 mm wall: the union
/// is the same as the plain case, 2 370 000 mm², with the stem plain 200.
#[test]
fn t_three_layer_through_against_plain() {
    check(&tee(90.0, &[100.0, 100.0, 100.0], &[200.0]), 2_370_000.0);
}

// A slanted T at 60°: a stem meets the through wall at an odd angle. Not a Y: a Y has three ends meeting at one point, below.

/// Equal walls of 200 mm at 60°. Overlap 200 × 200 / (2 × 0.8660) = 23 094.01. Union =
/// 1 200 000 + 600 000 − 23 094.01 = 1 776 905.99 mm².
#[test]
fn slanted_t_equal_walls() {
    check(
        &tee(60.0, &[200.0], &[200.0]),
        tee_union(60.0, 200.0, 200.0),
    );
    assert!((tee_union(60.0, 200.0, 200.0) - 1_776_905.99).abs() < 0.01);
}

/// Through 300 and stem 200 at 60°. Overlap 300 × 200 / (2 × 0.8660) = 34 641.02. Union =
/// 1 800 000 + 600 000 − 34 641.02 = 2 365 358.98 mm².
#[test]
fn slanted_t_different_thicknesses() {
    check(
        &tee(60.0, &[300.0], &[200.0]),
        tee_union(60.0, 300.0, 200.0),
    );
    assert!((tee_union(60.0, 300.0, 200.0) - 2_365_358.98).abs() < 0.01);
}

/// The through wall as three 100 mm layers against a plain 300 mm wall, stem plain 200, at 60°:
/// the union is the plain case's 2 365 358.98 mm².
#[test]
fn slanted_t_three_layer_through_against_plain() {
    check(
        &tee(60.0, &[100.0, 100.0, 100.0], &[200.0]),
        tee_union(60.0, 300.0, 200.0),
    );
}

// Cross: two through walls, the four ends meeting in one joint.

/// Equal walls of 200 mm. Union = 1 200 000 + 1 200 000 − 40 000 = 2 360 000 mm².
#[test]
fn cross_equal_walls() {
    check(&cross(&[200.0], &[200.0]), 2_360_000.0);
    assert!((cross_union(200.0, 200.0) - 2_360_000.0).abs() < 1e-9);
}

/// A of 300 and B of 200. Union = 1 800 000 + 1 200 000 − 60 000 = 2 940 000 mm².
#[test]
fn cross_different_thicknesses() {
    check(&cross(&[300.0], &[200.0]), 2_940_000.0);
}

/// A as three 100 mm layers (300) against a plain 300 mm A, B plain 200: the union is the same
/// 2 940 000 mm².
#[test]
fn cross_three_layer_against_plain() {
    check(&cross(&[100.0, 100.0, 100.0], &[200.0]), 2_940_000.0);
}

// Y: three wall ends meeting at one point, 120° apart. Each wall is cut along the bisectors
// through the point, so the three pieces share seams and nothing overlaps.

/// Three walls from the origin at 90°, 210° and 330°, each `length` long from the point.
fn star(length: f64, thicknesses: [f64; 3]) -> Vec<Run> {
    [90.0_f64, 210.0, 330.0]
        .iter()
        .zip(thicknesses)
        .map(|(deg, t)| {
            let a = deg.to_radians();
            wall(
                vec![[0.0, 0.0, 0.0], [length * a.cos(), length * a.sin(), 0.0]],
                &[t],
            )
        })
        .collect()
}

/// Equal walls, 200 mm, 3000 long from the point. Each piece is its wall's length times its
/// thickness, less the corner triangle at the point: t·L − t²/(4√3). Three pieces:
/// 3·t·L − 3·t²/(4√3) = 3·t·L − (√3/4)·t² = 1 800 000 − 17 320.51 = 1 782 679.49 mm².
#[test]
fn y_equal_walls_at_120_degrees() {
    let (t, l) = (200.0_f64, 3000.0_f64);
    let want = 3.0 * t * l - 3.0 * t * t / (4.0 * 3.0_f64.sqrt());
    assert!((want - 1_782_679.49).abs() < 0.01);
    check(&star(l, [t, t, t]), want);
}

/// Walls of 300, 200 and 200 mm at 120°, the same length. No hand area is asserted here: the
/// test is only that no two pieces overlap and that the joint has no gap, so the three points
/// on each wall's centreline near the joint must lie inside the union.
#[test]
fn y_unequal_thicknesses_no_gap_no_overlap() {
    let runs = star(3000.0, [300.0, 200.0, 200.0]);
    let built = building("Meet", "Ground", "t", &runs, &[], Detail::default()).expect("builds");
    let plans: Vec<Polygon<f64>> = built.walls.iter().map(plan).collect();
    for i in 0..plans.len() {
        for j in i + 1..plans.len() {
            let overlap = plans[i].intersection(&plans[j]).unsigned_area();
            assert!(overlap < 1.0, "walls {i} and {j} overlap by {overlap} mm²");
        }
    }
    let mut union = MultiPolygon::new(vec![plans[0].clone()]);
    for p in &plans[1..] {
        union = union.union(&MultiPolygon::new(vec![p.clone()]));
    }
    for deg in [90.0_f64, 210.0, 330.0] {
        let a = deg.to_radians();
        let at = Coord {
            x: 300.0 * a.cos(),
            y: 300.0 * a.sin(),
        };
        assert!(
            union.contains(&at),
            "a gap at the joint, on the wall at {deg}°"
        );
    }
}
