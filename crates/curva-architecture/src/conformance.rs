//! The door's default case checked against OPO's conformance suite. The suite file
//! (`tests/conformance/door-single-swing.json`) is OPO's `opo-spec/conformance/objects/
//! door-single-swing.json`, copied unchanged. Curva evaluates the same door object, converts each
//! part to its exact solid, and must reproduce the solid counts and volumes the suite expects at
//! `model.medium`.
//!
//! The suite names its items by what they are (`lining`, `casings`, `leaf`); Curva names its parts
//! as the door's parts are named (`Frame`, `Casing`, `Leaf`). The table below says which is which:
//! the suite's `front_casing` and `back_casing` are both Curva's `Casing`, and so on. An item with
//! no solids in the suite (`threshold_body`) must have no part at all in Curva.

use crate::convert::{self, Report};
use crate::doors;
use crate::walls;
use opo_model::Lod;
use serde_json::{Map, Value};

const SUITE: &str = include_str!("../tests/conformance/door-single-swing.json");

/// The suite's medium items and Curva's part names they make up.
const SAME_AS: &[(&[&str], &str)] = &[
    (&["lining"], "Frame"),
    (&["stop"], "Stop"),
    (&["front_casing", "back_casing"], "Casing"),
    (&["leaf"], "Leaf"),
    (&["handle_simple"], "Hardware"),
];

#[test]
fn the_default_door_matches_the_conformance_volumes() {
    let suite: Value = serde_json::from_str(SUITE).expect("the suite is JSON");
    let case = suite["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["id"] == "default")
        .expect("a default case");
    let expected = case["expected"]["geometry"]["model.medium"]
        .as_array()
        .expect("medium items");
    let (library, object) = doors::door_type().expect("the door loads");
    let evaluated = object
        .evaluate(library, &Map::new(), &Map::new(), None)
        .expect("the door evaluates");
    let parts = evaluated.model(Lod::Medium).expect("the medium model");
    let mut report = Report::default();
    for (items, part_name) in SAME_AS {
        // The suite's expected count and volume for these items together.
        let (mut want_count, mut want_volume) = (0usize, 0.0);
        let mut tolerance = 0.0f64;
        for item in expected {
            let name = item["geometry"].as_str().expect("an item name");
            if items.contains(&name) {
                want_count +=
                    usize::try_from(item["solids"].as_u64().expect("solids")).expect("count");
                want_volume += item["volume"].as_f64().expect("volume");
                tolerance = tolerance.max(item["tolerance"].as_f64().expect("tolerance"));
            }
        }
        // Curva's count and volume for the part.
        let (mut count, mut volume) = (0usize, 0.0);
        for part in parts
            .iter()
            .filter(|p| p.part.as_deref() == Some(part_name))
        {
            if let Some(body) = convert::body(&part.body, &mut report).expect("it converts") {
                count += 1;
                // Curva's solids are in millimetres: cubic millimetres to cubic metres.
                volume += body.volume().expect("a volume") / 1e9;
            }
        }
        assert_eq!(count, want_count, "{part_name} against {items:?}: solids");
        assert!(
            (volume - want_volume).abs() <= tolerance * want_volume.max(1.0),
            "{part_name} against {items:?}: {volume} m3, the suite says {want_volume} m3"
        );
    }
    // Every suite item is in the table, so nothing in the suite goes unchecked.
    for item in expected {
        let name = item["geometry"].as_str().expect("an item name");
        assert!(
            SAME_AS.iter().any(|(items, _)| items.contains(&name))
                || item["solids"].as_u64() == Some(0),
            "{name} is not checked"
        );
    }
}

const WALL_SUITE: &str = include_str!("../tests/conformance/template-IfcWall.json");

#[test]
fn the_default_wall_matches_the_conformance_volume() {
    // The suite's default case: a 5 m path, 3 m high, at `model.medium`. DEPARTS FROM THE SUITE ON
    // PURPOSE on the layers: the template's default is one 200 mm core layer (library #239), so the
    // volume is 3.00 m3, not the suite's 3.45 m3 of three layers (230 mm).
    let suite: Value = serde_json::from_str(WALL_SUITE).expect("the suite is JSON");
    let case = suite["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["id"] == "default")
        .expect("a default case");
    let expected = case["expected"]["geometry"]["model.medium"]
        .as_array()
        .expect("medium items");
    let want_solids: usize = expected
        .iter()
        .map(|i| usize::try_from(i["solids"].as_u64().expect("solids")).expect("count"))
        .sum();
    // 5 m x 0.2 m x 3 m, the one 200 mm layer (see above); the suite's 3.45 m3 is for 230 mm.
    let want_volume: f64 = 3.0;
    let tolerance = expected
        .iter()
        .map(|i| i["tolerance"].as_f64().expect("tolerance"))
        .fold(0.0f64, f64::max);
    let (library, object) = walls::wall_type().expect("the wall type loads");
    let mut inputs = Map::new();
    inputs.insert("path".into(), serde_json::json!([[0.0, 0.0], [5.0, 0.0]]));
    let evaluated = object
        .evaluate(library, &Map::new(), &inputs, None)
        .expect("the wall evaluates");
    let parts = evaluated.model(Lod::Medium).expect("the medium model");
    let mut report = Report::default();
    let (mut count, mut volume) = (0usize, 0.0);
    for part in &parts {
        if let Some(body) = convert::body(&part.body, &mut report).expect("it converts") {
            count += 1;
            volume += body.volume().expect("a volume") / 1e9;
        }
    }
    // DEPARTS FROM THE SUITE ON PURPOSE. The suite lists three layer solids (`layer_solids`, "Layer"
    // parts). OPO decision 0028, "Decision" section (accepted 26 Nov 2026), says: "A wall is one
    // closed solid in 3D at every level of detail." (opo-rs at 8de6420,
    // opo-spec/decisions/0028-a-wall-is-one-solid-layers-are-drawn.md). The wall asset follows it.
    // So this test asserts one solid. Put the suite's count back when the suite is updated.
    assert_eq!(
        count, 1,
        "one solid, as decision 0028 says (the suite lists {want_solids})"
    );
    assert!(
        (volume - want_volume).abs() <= tolerance * want_volume.max(1.0),
        "{volume} m3, the suite says {want_volume} m3"
    );
    // The bounding box, which the suite's volume does not pin: 5 m long, 200 mm thick, 3 m high,
    // centred on the path (Curva's solid is in millimetres).
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for part in &parts {
        if let Some(body) = convert::body(&part.body, &mut report).expect("it converts") {
            let (a, b) = body.bounds().expect("bounds");
            for k in 0..3 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
        }
    }
    // Millimetres to metres: x along the path 0..5, y across -0.1..0.1, z up 0..3.
    let want_lo = [0.0, -0.1, 0.0];
    let want_hi = [5.0, 0.1, 3.0];
    for k in 0..3 {
        assert!(
            (lo[k] / 1000.0 - want_lo[k]).abs() < 1e-6
                && (hi[k] / 1000.0 - want_hi[k]).abs() < 1e-6,
            "axis {k}: {}..{} m, expected {}..{} m",
            lo[k] / 1000.0,
            hi[k] / 1000.0,
            want_lo[k],
            want_hi[k]
        );
    }
}

#[test]
fn the_default_wall_derived_values_match_the_suite() {
    // The suite's derived values (total thickness, faces, heights, path length, layer starts) are
    // the wall asset's own formulas; every one the suite gives must come out the same.
    let suite: Value = serde_json::from_str(WALL_SUITE).expect("the suite is JSON");
    // DEPARTS FROM THE SUITE ON PURPOSE on the layers: the template's default is one 200 mm core
    // layer (library #239), not the suite's three layers of 15, 200 and 15 mm. The values that
    // follow from it are these; the rest are the suite's.
    let mut derived = suite["cases"][0]["expected"]["derived"]
        .as_object()
        .expect("derived values")
        .clone();
    derived.insert("total_thickness".into(), serde_json::json!(0.2));
    derived.insert("layer_start".into(), serde_json::json!([0.0]));
    derived.insert("core_index".into(), serde_json::json!(1.0));
    derived.insert("core_start".into(), serde_json::json!(0.0));
    derived.insert("core_end".into(), serde_json::json!(0.2));
    derived.insert("left_face".into(), serde_json::json!(0.1));
    let (library, object) = walls::wall_type().expect("the wall type loads");
    let mut inputs = Map::new();
    inputs.insert("path".into(), serde_json::json!([[0.0, 0.0], [5.0, 0.0]]));
    let evaluated = object
        .evaluate(library, &Map::new(), &inputs, None)
        .expect("the wall evaluates");
    for (name, want) in &derived {
        let got = evaluated
            .value(name)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        match want {
            Value::Array(items) => {
                let got = got
                    .as_array()
                    .unwrap_or_else(|| panic!("{name} is not a list"));
                assert_eq!(got.len(), items.len(), "{name}: length");
                for (g, w) in got.iter().zip(items) {
                    assert_close(name, g, w);
                }
            }
            _ => assert_close(name, &got, want),
        }
    }
}

#[test]
fn the_default_wall_layers_are_the_suite_thicknesses_in_plan() {
    // The plan hatches, one per layer, from the drawn line: each layer's band spans its thickness
    // across the wall. The suite's layers are 15, 200 and 15 mm (plaster, block, plaster).
    let run = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
    let built = walls::build_walls(
        &[run],
        &walls::WallSettings::default(),
        walls::Detail::Medium,
    )
    .expect("the wall builds");
    let mut found = Vec::new();
    for hatch in &built.hatches {
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for curve in &hatch.loops {
            for p in curve.divided(64).expect("the outline divides") {
                lo = lo.min(p[1]);
                hi = hi.max(p[1]);
            }
        }
        found.push((hatch.layer, (hi - lo) / 1000.0));
    }
    found.sort_by_key(|(layer, _)| *layer);
    let want = [(0usize, 0.015), (1, 0.2), (2, 0.015)];
    assert_eq!(found.len(), want.len(), "layers in plan: {found:?}");
    for ((layer, got), (want_layer, want_t)) in found.iter().zip(want) {
        assert_eq!(*layer, want_layer);
        assert!(
            (got - want_t).abs() < 1e-6,
            "layer {layer}: {got} m, the suite says {want_t} m"
        );
    }
}

fn assert_close(name: &str, got: &Value, want: &Value) {
    let (g, w) = (
        got.as_f64().expect("a number"),
        want.as_f64().expect("a number"),
    );
    assert!(
        (g - w).abs() <= 1e-9 * w.abs().max(1.0),
        "{name}: {g}, the suite says {w}"
    );
}
