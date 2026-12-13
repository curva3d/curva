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
    // The suite's default case: a 5 m path, 3 m high, 230 mm of layers, at `model.medium`.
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
    let want_volume: f64 = expected
        .iter()
        .map(|i| i["volume"].as_f64().expect("volume"))
        .sum();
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
    // The suite lists three layer solids, from its frozen prototype. OPO decision 0028 (accepted
    // 26 Nov 2026) makes a wall one closed solid at every 3D level, layers only drawn in cuts, and
    // the wall asset follows it. So the count is one; the volume is the suite's.
    assert_eq!(
        count, 1,
        "one solid, as decision 0028 says (the suite lists {want_solids})"
    );
    assert!(
        (volume - want_volume).abs() <= tolerance * want_volume.max(1.0),
        "{volume} m3, the suite says {want_volume} m3"
    );
}
