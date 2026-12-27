//! Built walls with filled corners (#1228). Walls are 230 mm thick and 2700 mm high unless said.

use crate::builder::rebuild;
use crate::doors::DoorPlacement;
use crate::wall_types::wall_type_values;
use crate::walls::{Built, Detail, Run, WALL_TYPE, WallSettings, build_runs};
use curva_document::opo::{OpoObject, PATH};
use curva_document::{Document, Unit};
use curva_kernel::{Body, Combine, Point};
use serde_json::{Map, Value, json};

/// A wall from `a` to `b` (millimetres) with its base `lift` metres up.
fn wall(a: [f64; 2], b: [f64; 2], lift: f64) -> Run {
    let mut values = Map::new();
    if lift != 0.0 {
        values.insert("base_offset".into(), json!(lift));
    }
    let path = vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]];
    let settings = WallSettings {
        height: 2700.0,
        ..WallSettings::default()
    };
    (path, settings, values)
}

/// A 4000 by 3000 rectangle whose first side, along x, stands 500 mm up.
fn rectangle() -> Vec<Run> {
    vec![
        wall([0.0, 0.0], [4000.0, 0.0], 0.5),
        wall([4000.0, 0.0], [4000.0, 3000.0], 0.0),
        wall([4000.0, 3000.0], [0.0, 3000.0], 0.0),
        wall([0.0, 3000.0], [0.0, 0.0], 0.0),
    ]
}

fn built(runs: &[Run], doors: &[DoorPlacement]) -> Built {
    let built = build_runs(runs, doors, Detail::Medium).expect("builds");
    assert!(built.report.failed.is_empty(), "{:?}", built.report.failed);
    assert!(built.solids.iter().all(Body::is_solid));
    built
}

fn assert_volumes(built: &Built, expected: &[f64]) {
    let volumes: Vec<f64> = built
        .solids
        .iter()
        .map(|b| b.volume().expect("volume"))
        .collect();
    assert_eq!(volumes.len(), expected.len());
    for (i, (v, e)) in volumes.iter().zip(expected).enumerate() {
        assert!((v - e).abs() < 5e4, "wall {i}: {v} instead of {e}");
    }
}

/// A wall of length, thickness and height, as mitred on its centre line.
fn mitred(length: f64, thickness: f64, height: f64) -> f64 {
    length * thickness * height
}

#[test]
fn a_raised_side_of_a_rectangle_fills_all_its_corners() {
    let full = |length| mitred(length, 230.0, 2700.0);
    // The raised side stands alone for 500 mm on top, its neighbours for 500 mm underneath: each
    // gains half the 230 mm corner square over that height, at each shared corner.
    let gain = 230.0 * 230.0 / 2.0 * 500.0;
    assert_volumes(
        &built(&rectangle(), &[]),
        &[
            full(4000.0) + 2.0 * gain,
            full(3000.0) + gain,
            full(4000.0),
            full(3000.0) + gain,
        ],
    );
}

/// Whether the solid has material anywhere in the box.
fn material_in(solid: &Body, origin: Point, size: Point) -> bool {
    let probe = Body::cuboid(origin, size).expect("a probe");
    solid
        .combined(&probe, Combine::Intersection)
        .expect("intersection")
        .is_some()
}

/// The door's opening is where `at` says: empty just inside both jambs of its 900 mm, solid just
/// outside them. `probe` gives the box from a distance along the wall.
fn assert_door_at(solid: &Body, at: f64, probe: impl Fn(f64) -> (Point, Point)) {
    for (from, open) in [
        (-420.0, true),
        (400.0, true),
        (-560.0, false),
        (540.0, false),
    ] {
        let (origin, size) = probe(at + from);
        assert_eq!(material_in(solid, origin, size), !open, "at {}", at + from);
    }
}

#[test]
fn a_door_on_the_ground_leaves_no_sliver_at_the_foot_of_its_wall() {
    // The wall runs along x from the corner; its door reaches the floor at 2000 mm.
    let doors = [DoorPlacement {
        wall: 0,
        at: 2000.0,
        ..DoorPlacement::default()
    }];
    for flip in [false, true] {
        let mut runs = rectangle();
        // The wall with the door stands on the ground, not up on its raised base.
        runs[0].2.clear();
        for run in &mut runs {
            run.1.flip = flip;
        }
        let built = built(&runs, &doors);
        // Above the floor, across the door's opening, the wall is empty: no thin step is left.
        assert!(
            !material_in(
                &built.solids[0],
                [1600.0, -200.0, 0.5],
                [800.0, 400.0, 20.0]
            ),
            "a sliver under the door (flip {flip})"
        );
        // The wall beside the door is still there, from the floor up.
        assert!(material_in(
            &built.solids[0],
            [500.0, -50.0, 0.5],
            [200.0, 100.0, 20.0]
        ));
    }
}

#[test]
fn doors_stay_where_they_are_on_walls_that_run_on_at_their_start() {
    let doors = [
        DoorPlacement {
            wall: 0,
            at: 2000.0,
            ..DoorPlacement::default()
        },
        DoorPlacement {
            wall: 1,
            at: 1000.0,
            ..DoorPlacement::default()
        },
    ];
    for flip in [false, true] {
        let mut runs = rectangle();
        for run in &mut runs {
            run.1.flip = flip;
        }
        let built = built(&runs, &doors);
        assert_door_at(&built.solids[0], 2000.0, |x| {
            ([x, -200.0, 1000.0], [20.0, 400.0, 500.0])
        });
        assert_door_at(&built.solids[1], 1000.0, |y| {
            ([3800.0, y, 500.0], [400.0, 20.0, 500.0])
        });
        // The corner under the raised wall is still filled, out to its outer face.
        assert!(material_in(
            &built.solids[1],
            [4050.0, -110.0, 100.0],
            [50.0, 50.0, 100.0]
        ));
    }
}

#[test]
fn walls_of_different_thickness_fill_their_corner() {
    let mut thin = wall([4000.0, 0.0], [4000.0, 2000.0], 0.0);
    thin.2 = wall_type_values("Concrete 200").expect("a type");
    thin.2
        .insert("location_line".into(), Value::from("wall_centre"));
    let runs = [wall([0.0, 0.0], [4000.0, 0.0], 0.5), thin];
    let gain = 230.0 * 200.0 / 2.0 * 500.0;
    assert_volumes(
        &built(&runs, &[]),
        &[
            mitred(4000.0, 230.0, 2700.0) + gain,
            mitred(2000.0, 200.0, 2700.0) + gain,
        ],
    );
}

#[test]
fn sharp_and_blunt_corners_fill_too() {
    for degrees in [60.0_f64, 120.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let far = [4000.0 - 2000.0 * cos, 2000.0 * sin];
        let runs = [
            wall([0.0, 0.0], [4000.0, 0.0], 0.5),
            wall([4000.0, 0.0], far, 0.0),
        ];
        // Half the corner's parallelogram, whose area is thickness squared over the sine.
        let gain = 230.0 * 230.0 / (2.0 * sin) * 500.0;
        assert_volumes(
            &built(&runs, &[]),
            &[
                mitred(4000.0, 230.0, 2700.0) + gain,
                mitred(2000.0, 230.0, 2700.0) + gain,
            ],
        );
    }
}

#[test]
fn walls_stacked_at_a_corner_both_fill_it() {
    let runs = [
        wall([0.0, 0.0], [4000.0, 0.0], 0.0),
        wall([4000.0, 0.0], [4000.0, 2000.0], 2.7),
    ];
    let gain = 230.0 * 230.0 / 2.0 * 2700.0;
    assert_volumes(
        &built(&runs, &[]),
        &[
            mitred(4000.0, 230.0, 2700.0) + gain,
            mitred(2000.0, 230.0, 2700.0) + gain,
        ],
    );
}

#[test]
fn raising_a_joined_wall_fills_the_corner_and_one_undo_takes_it_back() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let add = |doc: &mut Document, path: Vec<Point>| {
        let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        object.values = WallSettings::default().values();
        doc.add_opo(object)
    };
    let first = add(&mut doc, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    let second = add(&mut doc, vec![[4000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]]);
    doc.refresh_history();
    let volumes = |doc: &Document| [volume_of(doc, first), volume_of(doc, second)];
    let level = volumes(&doc);
    doc.edit_opo(first, |o| {
        o.values.insert("base_offset".into(), json!(0.5));
    });
    let gain = 230.0 * 230.0 / 2.0 * 500.0;
    for (v, e) in volumes(&doc).iter().zip(level) {
        assert!((v - (e + gain)).abs() < 5e4, "{v} instead of {}", e + gain);
    }
    assert!(doc.undo(), "the edit is one undo step");
    for (v, e) in volumes(&doc).iter().zip(level) {
        assert!((v - e).abs() < 5e4, "{v} instead of {e}");
    }
}

/// The volume of a built wall object's solids.
fn volume_of(doc: &Document, id: u64) -> f64 {
    let instance = doc
        .opo_object(id)
        .expect("the wall")
        .instance()
        .expect("built");
    doc.instance_shapes(&instance)
        .iter()
        .filter_map(|(s, _)| s.body())
        .map(|b| b.volume().expect("volume"))
        .sum()
}

#[test]
fn raising_one_joined_wall_fills_its_corner_above_the_neighbour_and_keeps_the_neighbour() {
    // A 4000 mm wall and a 2000 mm wall meet at a corner, both 2700 high, 230 thick. Raising the
    // second to 3500 mm adds its 800 mm over its own length, plus the 230 by 115 mm piece of the
    // corner that the first wall does not reach (115 mm x 230 mm = 230²/2): 800 x (2000 x 230 + 230²/2).
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let add = |doc: &mut Document, path: Vec<Point>| {
        let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        object.values = WallSettings {
            height: 2700.0,
            ..WallSettings::default()
        }
        .values();
        doc.add_opo(object)
    };
    let first = add(&mut doc, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    let second = add(&mut doc, vec![[4000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]]);
    doc.refresh_history();
    let (first_before, second_before) = (volume_of(&doc, first), volume_of(&doc, second));
    doc.edit_opo(second, |o| {
        o.values.insert("unconnected_height".into(), json!(3.5));
    });
    let gain = (2000.0 * 230.0 + 230.0 * 230.0 / 2.0) * 800.0;
    let second_after = volume_of(&doc, second);
    assert!(
        (second_after - (second_before + gain)).abs() < 5e4,
        "{second_after} instead of {}",
        second_before + gain
    );
    assert!(
        (volume_of(&doc, first) - first_before).abs() < 5e4,
        "the first wall stays 2700 high"
    );
    assert!(doc.undo(), "the height change is one undo step");
    assert!((volume_of(&doc, second) - second_before).abs() < 5e4);
}

/// The area of the outline a built wall object makes in the plane at `z`.
fn outline_area_at(doc: &Document, id: u64, z: f64) -> f64 {
    let instance = doc
        .opo_object(id)
        .expect("the wall")
        .instance()
        .expect("built");
    doc.instance_shapes(&instance)
        .iter()
        .filter_map(|(s, _)| s.body())
        .map(|b| {
            b.section([0.0, 0.0, z], [0.0, 0.0, 1.0])
                .expect("a section")
                .iter()
                .map(|c| c.area().expect("an area"))
                .sum::<f64>()
        })
        .sum()
}

#[test]
fn the_mid_height_outline_of_the_joined_corner_does_not_change_when_one_wall_is_raised() {
    // Below the neighbour's top (2700), raising the second wall must leave its outline as it was.
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let add = |doc: &mut Document, path: Vec<Point>| {
        let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        object.values = WallSettings {
            height: 2700.0,
            ..WallSettings::default()
        }
        .values();
        doc.add_opo(object)
    };
    let first = add(&mut doc, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    let second = add(&mut doc, vec![[4000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]]);
    doc.refresh_history();
    let before = (
        outline_area_at(&doc, first, 1350.0),
        outline_area_at(&doc, second, 1350.0),
    );
    doc.edit_opo(second, |o| {
        o.values.insert("unconnected_height".into(), json!(3.5));
    });
    let after = (
        outline_area_at(&doc, first, 1350.0),
        outline_area_at(&doc, second, 1350.0),
    );
    assert!(
        (after.0 - before.0).abs() < 1.0 && (after.1 - before.1).abs() < 1.0,
        "at mid height, before {before:?} and after {after:?} (first wall, second wall), in mm²"
    );
}

#[test]
fn the_outline_above_the_neighbour_of_the_raised_joined_wall_is_its_length_times_thickness_plus_the_corner()
 {
    // At 3100 mm, above the neighbour's 2700 and below the raised 3500: the raised wall's outline is
    // 2000 x 230 plus the 230 x 115 corner piece that the first wall does not reach: 486 450 mm².
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let add = |doc: &mut Document, path: Vec<Point>| {
        let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        object.values = WallSettings {
            height: 2700.0,
            ..WallSettings::default()
        }
        .values();
        doc.add_opo(object)
    };
    let _first = add(&mut doc, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    let second = add(&mut doc, vec![[4000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]]);
    doc.refresh_history();
    doc.edit_opo(second, |o| {
        o.values.insert("unconnected_height".into(), json!(3.5));
    });
    let above = outline_area_at(&doc, second, 3100.0);
    assert!(
        (above - 486_450.0).abs() < 1.0,
        "the raised wall's outline at 3100 mm is {above} mm², expected 486450 mm²"
    );
}

#[test]
fn the_raised_wall_outline_across_the_band_above_the_neighbour() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let add = |doc: &mut Document, path: Vec<Point>| {
        let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        object.values = WallSettings {
            height: 2700.0,
            ..WallSettings::default()
        }
        .values();
        doc.add_opo(object)
    };
    let _first = add(&mut doc, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    let second = add(&mut doc, vec![[4000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]]);
    doc.refresh_history();
    doc.edit_opo(second, |o| {
        o.values.insert("unconnected_height".into(), json!(3.5));
    });
    // Below the neighbour's 2700 top the wall is its own 460 000 mm²; from there up the corner piece is in.
    let probes = [2650.0, 2800.0, 3100.0, 3450.0];
    let expected = [460_000.0, 486_450.0, 486_450.0, 486_450.0];
    let areas: Vec<f64> = probes
        .iter()
        .map(|z| outline_area_at(&doc, second, *z))
        .collect();
    assert!(
        areas.iter().zip(expected).all(|(a, e)| (a - e).abs() < 1.0),
        "outline areas at {probes:?} mm are {areas:?} mm², expected {expected:?}"
    );
}
