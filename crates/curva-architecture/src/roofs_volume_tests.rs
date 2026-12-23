//! A gable roof given an edge slope (the 0.13.1 object, through its edge list) must match the plain
//! gable of the same slope made by 0.3.0: the same volume and the same ridge height, for a ridge
//! along x and one along y. Needs the built 0.13.1 object (`assets/roof-pitched-0.13.1`).

use super::{EDGE_VERSION, OBJECT_KEY, Values, edge_slope, set_edge_slope, solids, values};
use crate::roof_overhang;
use curva_kernel::{Body, Point};
use serde_json::json;

/// A 6 × 4 m outline in millimetres, counter-clockwise from the origin.
const OUTLINE: [Point; 4] = [
    [0.0, 0.0, 0.0],
    [6000.0, 0.0, 0.0],
    [6000.0, 4000.0, 0.0],
    [0.0, 4000.0, 0.0],
];

/// The total volume of a roof's solids and the height of its top, in millimetres.
fn volume_and_height(settings: &Values) -> (f64, f64) {
    let bodies: Vec<Body> = solids(&OUTLINE, &[], settings, 1.0).expect("the roof builds");
    let mut volume = 0.0;
    let mut top = f64::MIN;
    for body in &bodies {
        volume += body.volume().expect("a volume");
        let (_, hi) = body.bounds().expect("bounds");
        top = top.max(hi[2]);
    }
    (volume, top)
}

/// The plain gable of `slope` along `along`, and the same roof with edge `pick` given `slope`.
fn check(along: &str, pick: u64) {
    let slope = 30.0;
    let mut plain = values("gable", slope);
    plain.insert("ridge_along".to_owned(), json!(along));
    let (volume, height) = volume_and_height(&plain);
    let mut listed = plain.clone();
    edge_slope(&mut listed, &OUTLINE, pick, slope).expect("a gable on a rectangle");
    assert_eq!(
        listed.get(OBJECT_KEY).and_then(|v| v.as_str()),
        Some(EDGE_VERSION),
        "the roof moves to the edge version"
    );
    let (listed_volume, listed_height) = volume_and_height(&listed);
    assert!(
        (listed_volume - volume).abs() <= 1e-4 * volume,
        "ridge along {along}: volume {volume} mm³ plain, {listed_volume} mm³ with the edge list"
    );
    assert!(
        (listed_height - height).abs() <= 1e-4 * height.max(1.0),
        "ridge along {along}: height {height} mm plain, {listed_height} mm with the edge list"
    );
}

#[test]
#[ignore = "RoofEdge waits for the engine: the pinned opo-rs does not know roof_planes"]
fn an_edge_slope_on_a_gable_matches_the_plain_gable_with_the_ridge_along_x() {
    // Ridge along x: the long sides are edges 1 and 3, the gable ends edges 2 and 4.
    check("x", 1);
}

#[test]
#[ignore = "RoofEdge waits for the engine: the pinned opo-rs does not know roof_planes"]
fn an_edge_slope_on_a_gable_matches_the_plain_gable_with_the_ridge_along_y() {
    // Ridge along y: the long sides are edges 2 and 4, the gable ends edges 1 and 3.
    check("y", 2);
}

/// A plain hip and a plain gable, each on 0.3.0 and on 0.13.1 (marked with the version but not
/// given an edge slope): the same volume and ridge height. Decides whether new roofs may start on
/// 0.13.1.
#[test]
fn a_plain_hip_and_gable_are_the_same_on_both_versions() {
    for form in ["hip", "gable"] {
        let old = values(form, 30.0);
        let mut new = old.clone();
        new.insert(OBJECT_KEY.to_owned(), json!(EDGE_VERSION));
        let (old_volume, old_height) = volume_and_height(&old);
        let (new_volume, new_height) = volume_and_height(&new);
        assert!(
            (new_volume - old_volume).abs() <= 1e-4 * old_volume,
            "{form}: volume {old_volume} mm³ on 0.3.0, {new_volume} mm³ on 0.13.1"
        );
        assert!(
            (new_height - old_height).abs() <= 1e-4 * old_height.max(1.0),
            "{form}: height {old_height} mm on 0.3.0, {new_height} mm on 0.13.1"
        );
    }
}

/// An overhang keeps the ridge where it was: the eaves reach further, so the volume grows.
#[test]
fn an_overhang_keeps_the_ridge_and_lengthens_the_eaves() {
    let plain = values("hip", 30.0);
    let mut over = plain.clone();
    roof_overhang::set_overhang(&mut over, 0.5);
    let (volume, height) = volume_and_height(&plain);
    let (overhung_volume, overhung_height) = volume_and_height(&over);
    assert!(
        (overhung_height - height).abs() <= 1e-4 * height.max(1.0),
        "ridge height {height} mm plain, {overhung_height} mm with the overhang"
    );
    assert!(
        overhung_volume > volume,
        "volume {volume} mm³ plain, {overhung_volume} mm³ with the overhang"
    );
}

/// Sides at different slopes refuse an overhang, so the roof does not build.
#[test]
fn an_overhang_is_refused_when_two_sides_differ_in_slope() {
    let mut settings = values("hip", 30.0);
    set_edge_slope(&mut settings, 3, 40.0);
    roof_overhang::set_overhang(&mut settings, 0.5);
    assert!(solids(&OUTLINE, &[], &settings, 1.0).is_err());
}
