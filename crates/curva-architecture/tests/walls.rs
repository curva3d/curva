//! Walls as the Wall command builds them, checked from outside the crate: every level of detail,
//! the layer hatches, T junctions and the core alignments (spec `docs/specs/opo-walls-and-doors.md`
//! §3).

use curva_architecture::walls::{Alignment, Built, Detail, WallSettings, build_walls};
use curva_kernel::Point;

/// The library wall's build-up, in millimetres: plaster, block, plaster.
const LAYERS: [f64; 3] = [15.0, 200.0, 15.0];
const THICK: f64 = 230.0;

fn build(runs: &[Vec<Point>], settings: WallSettings, detail: Detail) -> Built {
    build_walls(runs, &settings, detail).expect("builds")
}

fn straight(length: f64) -> Vec<Vec<Point>> {
    vec![vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]]
}

fn volume(built: &Built) -> f64 {
    built
        .solids
        .iter()
        .map(|b| b.volume().expect("volume"))
        .sum()
}

/// The lowest and highest y of the walls' solids.
fn across(built: &Built) -> (f64, f64) {
    built
        .solids
        .iter()
        .map(|b| b.bounds().expect("bounds"))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| {
            (lo.min(a[1]), hi.max(b[1]))
        })
}

/// The area inside a closed loop in plan (shoelace).
fn area(points: &[Point]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

#[test]
fn every_level_of_detail_builds_the_same_wall() {
    let full = 5000.0 * THICK * 3000.0;
    for detail in [Detail::Low, Detail::Medium, Detail::High] {
        let built = build(&straight(5000.0), WallSettings::default(), detail);
        assert_eq!(built.solids.len(), 1, "{detail:?}");
        assert!(built.report.failed.is_empty(), "{detail:?}");
        let v = volume(&built);
        assert!((v - full).abs() < 1e-6 * full, "{detail:?}: {v}");
    }
}

#[test]
fn each_layer_is_hatched_with_its_own_band() {
    let built = build(&straight(5000.0), WallSettings::default(), Detail::Medium);
    assert_eq!(built.hatches.len(), 3);
    let mut layers: Vec<usize> = built.hatches.iter().map(|h| h.layer).collect();
    layers.sort_unstable();
    assert_eq!(layers, vec![0, 1, 2]);
    for hatch in &built.hatches {
        let band: f64 = hatch
            .loops
            .iter()
            .map(|c| area(&c.sample().expect("points")))
            .sum();
        let want = 5000.0 * LAYERS[hatch.layer];
        assert!(
            (band - want).abs() < 1e-6 * want,
            "layer {}: {band}",
            hatch.layer
        );
    }
}

#[test]
fn a_wall_meeting_another_in_its_middle_makes_a_t() {
    // Two runs: a long wall, and one running up from its middle.
    let runs = vec![
        vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]],
        vec![[3000.0, 0.0, 0.0], [3000.0, 4000.0, 0.0]],
    ];
    let built = build(&runs, WallSettings::default(), Detail::Medium);
    assert_eq!(built.solids.len(), 2);
    // The second wall stops at the first one's face, not its drawn line: together they fill
    // the long wall and the short one less the half thickness it would overlap.
    let want = (6000.0 + 4000.0 - THICK / 2.0) * THICK * 3000.0;
    let v = volume(&built);
    assert!((v - want).abs() < 1e-4 * want, "{v} vs {want}");
}

#[test]
fn core_alignments_put_the_core_on_the_drawn_line() {
    let at = |alignment: Alignment| {
        let settings = WallSettings {
            alignment,
            ..WallSettings::default()
        };
        across(&build(&straight(3000.0), settings, Detail::Low))
    };
    let close = |(lo, hi): (f64, f64), want: (f64, f64)| {
        assert!(
            (lo - want.0).abs() < 0.01 && (hi - want.1).abs() < 0.01,
            "{lo}, {hi} vs {want:?}"
        );
    };
    let half = THICK / 2.0;
    close(at(Alignment::Centre), (-half, half));
    // The build-up is even, so its core's middle is the wall's.
    close(at(Alignment::CoreCentre), (-half, half));
    // The core's left face on the line: the left plaster to its left, the rest to its right.
    close(at(Alignment::LeftCore), (-(THICK - LAYERS[0]), LAYERS[0]));
    close(at(Alignment::RightCore), (-LAYERS[2], THICK - LAYERS[2]));
}

#[test]
fn every_wall_is_a_closed_solid() {
    let runs = vec![vec![
        [0.0, 0.0, 0.0],
        [4000.0, 0.0, 0.0],
        [4000.0, 3000.0, 0.0],
        [0.0, 3000.0, 0.0],
        [0.0, 0.0, 0.0],
    ]];
    let built = build(&runs, WallSettings::default(), Detail::High);
    assert_eq!(built.solids.len(), 4);
    assert!(built.solids.iter().all(curva_kernel::Body::is_solid));
}

#[test]
fn a_layer_thickness_from_the_object_changes_its_plan_band() {
    use curva_architecture::settings::parameters;
    use curva_architecture::walls::{Run, build_runs};
    let layers = parameters("IfcWall")
        .into_iter()
        .find(|p| p.name == "layers")
        .expect("the layers")
        .default;
    let mut layers = layers;
    let first = layers[0]["thickness"].as_f64().expect("a thickness");
    layers[0]["thickness"] = serde_json::json!(first * 2.0);
    let mut stored = serde_json::Map::new();
    stored.insert("layers".into(), layers);
    let runs: Vec<Run> = vec![(
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        WallSettings::default(),
        stored,
    )];
    let built = build_runs(&runs, &[], Detail::Medium).expect("builds");
    let band = |layer: usize| -> f64 {
        built
            .hatches
            .iter()
            .filter(|h| h.layer == layer)
            .flat_map(|h| h.loops.iter())
            .map(|c| area(&c.sample().expect("points")))
            .sum()
    };
    // The first layer is twice as thick in plan; the others are as they were.
    assert!(
        (band(0) - 5000.0 * LAYERS[0] * 2.0).abs() < 1e-4 * band(0),
        "{}",
        band(0)
    );
    assert!(
        (band(1) - 5000.0 * LAYERS[1]).abs() < 1e-4 * band(1),
        "{}",
        band(1)
    );
}

#[test]
fn a_moved_corner_moves_every_wall_that_meets_there() {
    // Two walls meet at (5000, 0); the corner is dragged to (5500, 0). Both walls' ends at that
    // point follow, and nothing else moves (spec `docs/specs/opo-walls-and-doors.md` §4).
    let mut runs = vec![
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
        vec![[0.0, 4000.0, 0.0], [0.0, 0.0, 0.0]],
    ];
    let moved =
        curva_architecture::walls::move_corner(&mut runs, [5000.0, 0.0, 0.0], [5500.0, 0.0, 0.0]);
    assert_eq!(moved, 2, "the two walls at the corner");
    assert_eq!(runs[0][1], [5500.0, 0.0, 0.0]);
    assert_eq!(runs[1][0], [5500.0, 0.0, 0.0]);
    assert_eq!(runs[1][1], [5000.0, 4000.0, 0.0], "the far end stays");
    assert_eq!(
        runs[2][1],
        [0.0, 0.0, 0.0],
        "the walls not at the corner stay"
    );
}

#[test]
fn walls_after_a_corner_move_build_as_if_drawn_there() {
    // The moved walls must join as walls drawn at the new corner do: the same solids, volumes
    // and extent.
    let before = vec![
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
    ];
    let mut moved = before.clone();
    curva_architecture::walls::move_corner(&mut moved, [5000.0, 0.0, 0.0], [5500.0, 0.0, 0.0]);
    let drawn = vec![
        vec![[0.0, 0.0, 0.0], [5500.0, 0.0, 0.0]],
        vec![[5500.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
    ];
    let settings = WallSettings::default();
    let a = build(&moved, settings, Detail::Medium);
    let b = build(&drawn, settings, Detail::Medium);
    assert_eq!(a.solids.len(), 2);
    assert!(
        (volume(&a) - volume(&b)).abs() < 1e-3 * volume(&b),
        "volumes {} and {}",
        volume(&a),
        volume(&b)
    );
    assert_eq!(across(&a), across(&b));
}

#[test]
fn a_point_no_wall_ends_at_moves_nothing() {
    let mut runs = straight(5000.0);
    let before = runs.clone();
    let moved =
        curva_architecture::walls::move_corner(&mut runs, [2500.0, 0.0, 0.0], [2600.0, 0.0, 0.0]);
    assert_eq!(moved, 0);
    assert_eq!(runs, before);
}

/// The plan area of every hatch loop, in square millimetres: all layers together, so the wall's
/// footprint as the plan draws it.
fn plan_area(built: &Built) -> f64 {
    built
        .hatches
        .iter()
        .flat_map(|h| h.loops.iter())
        .map(|c| area(&c.sample().expect("points")))
        .sum()
}

/// The plus shape of two walls of 6000 mm crossing at the middle: their union in plan.
const PLUS_AREA: f64 = 6000.0 * THICK * 2.0 - THICK * THICK;

#[test]
fn an_l_joint_is_the_same_in_3d_and_in_plan() {
    let runs = vec![
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
    ];
    let built = build(&runs, WallSettings::default(), Detail::Medium);
    let want = 9000.0 * THICK;
    let plan = plan_area(&built);
    assert!((plan - want).abs() < 1e-4 * want, "plan {plan} vs {want}");
    let v = volume(&built);
    assert!(
        (v - plan * 3000.0).abs() < 1e-4 * v,
        "3D {v} vs plan {plan} x 3000"
    );
}

#[test]
fn a_t_joint_is_the_same_in_3d_and_in_plan() {
    let runs = vec![
        vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]],
        vec![[3000.0, 0.0, 0.0], [3000.0, 4000.0, 0.0]],
    ];
    let built = build(&runs, WallSettings::default(), Detail::Medium);
    let want = (6000.0 + 4000.0 - THICK / 2.0) * THICK;
    let plan = plan_area(&built);
    assert!((plan - want).abs() < 1e-4 * want, "plan {plan} vs {want}");
    let v = volume(&built);
    assert!(
        (v - plan * 3000.0).abs() < 1e-4 * v,
        "3D {v} vs plan {plan} x 3000"
    );
}

#[test]
fn four_walls_ending_at_one_point_make_an_x_and_fill_it_once() {
    // Four walls, each 3000 mm long from the centre, ending there: the plus shape.
    let runs = vec![
        vec![[-3000.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
        vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]],
        vec![[0.0, -3000.0, 0.0], [0.0, 0.0, 0.0]],
        vec![[0.0, 0.0, 0.0], [0.0, 3000.0, 0.0]],
    ];
    let built = build(&runs, WallSettings::default(), Detail::Medium);
    let plan = plan_area(&built);
    assert!(
        (plan - PLUS_AREA).abs() < 1e-4 * PLUS_AREA,
        "plan {plan} vs {PLUS_AREA}"
    );
    let v = volume(&built);
    assert!(
        (v - PLUS_AREA * 3000.0).abs() < 1e-4 * v,
        "3D {v} vs {}",
        PLUS_AREA * 3000.0
    );
}

#[test]
fn two_walls_crossing_mid_span_fill_the_plus_once_in_3d_and_in_plan() {
    // A wall passing straight through another: nothing ends on it, so neither is joined, but
    // the plus is still the footprint and must not be filled twice.
    let runs = vec![
        vec![[-3000.0, 0.0, 0.0], [3000.0, 0.0, 0.0]],
        vec![[0.0, -3000.0, 0.0], [0.0, 3000.0, 0.0]],
    ];
    let built = build(&runs, WallSettings::default(), Detail::Medium);
    let plan = plan_area(&built);
    assert!(
        (plan - PLUS_AREA).abs() < 1e-4 * PLUS_AREA,
        "plan {plan} vs {PLUS_AREA}"
    );
    let v = volume(&built);
    assert!(
        (v - PLUS_AREA * 3000.0).abs() < 1e-4 * v,
        "3D {v} vs {}",
        PLUS_AREA * 3000.0
    );
}
