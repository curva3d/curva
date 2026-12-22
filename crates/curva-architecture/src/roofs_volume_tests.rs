//! A gable roof given an edge slope (the 0.13.1 object, through its edge list) must match the plain
//! gable of the same slope made by 0.3.0: the same volume and the same ridge height, for a ridge
//! along x and one along y. Needs the built 0.13.1 object (`assets/roof-pitched-0.13.1`).

use super::{EDGE_VERSION, OBJECT_KEY, Values, edge_slope, solids, values};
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
fn an_edge_slope_on_a_gable_matches_the_plain_gable_with_the_ridge_along_x() {
    // Ridge along x: the long sides are edges 1 and 3, the gable ends edges 2 and 4.
    check("x", 1);
}

#[test]
fn an_edge_slope_on_a_gable_matches_the_plain_gable_with_the_ridge_along_y() {
    // Ridge along y: the long sides are edges 2 and 4, the gable ends edges 1 and 3.
    check("y", 2);
}
