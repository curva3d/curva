//! The ramp's rise: `SetBy` chooses Slope (6 percent by default) or Rise, and only the chosen one
//! is used. A slope above 12 percent is refused, so no ramp is made.

use crate::commands::run;
use curva_architecture::ramp_object::{RAMP_TYPE, Ramp};
use curva_document::opo::PATH;
use curva_document::{Document, Unit};

/// The rise, in millimetres, of the ramp in the document, if it has one.
fn rise_of(doc: &Document) -> Option<f64> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .find(|o| o.opo_type == RAMP_TYPE)
        .map(|o| Ramp::of(&o.values, 1.0).rise)
}

#[test]
fn by_default_the_rise_is_6_percent_over_the_drawn_path() {
    let mut doc = Document::default();
    run(&mut doc, &["ramp", "0,0", "50000,0", ""]);
    assert!((rise_of(&doc).unwrap() - 3000.0).abs() < 1e-6);
}

#[test]
fn a_typed_slope_with_set_by_slope_sets_the_rise_over_the_run() {
    let mut doc = Document::default();
    run(&mut doc, &["ramp", "Slope", "10", "0,0", "50000,0", ""]);
    assert!((rise_of(&doc).unwrap() - 5000.0).abs() < 1e-6);
}

#[test]
fn set_by_rise_uses_the_typed_rise_and_ignores_the_slope() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "ramp", "SetBy", "Rise", "Rise", "1500", "0,0", "50000,0", "",
        ],
    );
    assert!((rise_of(&doc).unwrap() - 1500.0).abs() < 1e-6);
}

#[test]
fn a_slope_above_12_percent_is_refused_and_no_ramp_is_made() {
    let mut doc = Document::default();
    run(&mut doc, &["ramp", "Slope", "13", "0,0", "50000,0", ""]);
    assert!(rise_of(&doc).is_none());
}

#[test]
fn one_undo_takes_the_ramp_away_and_redo_brings_it_back() {
    let mut doc = Document::default();
    run(&mut doc, &["ramp", "0,0", "50000,0", ""]);
    assert!((rise_of(&doc).unwrap() - 3000.0).abs() < 1e-6);
    assert!(doc.undo());
    assert!(rise_of(&doc).is_none());
    assert!(doc.redo());
    assert!((rise_of(&doc).unwrap() - 3000.0).abs() < 1e-6);
}

#[test]
fn in_a_metre_model_the_path_is_in_metres_and_the_rise_is_kept_in_millimetres() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    run(&mut doc, &["ramp", "0,0", "50,0", ""]);
    assert!((rise_of(&doc).unwrap() - 3000.0).abs() < 1e-6);
    let path = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .find(|o| o.opo_type == RAMP_TYPE)
        .and_then(|o| o.inputs.get(PATH).cloned())
        .expect("the ramp's path");
    assert!((path[1][0] - 50.0).abs() < 1e-9);
}

/// How many objects these answers make in a new file.
fn made(words: &[&str]) -> usize {
    let mut doc = Document::default();
    run(&mut doc, words);
    doc.state().objects.len()
}

/// With a typed rise the path goes on past the first corner, however short it is there, and Enter
/// is taken once it is long enough.
#[test]
fn with_a_typed_rise_the_path_goes_on_until_it_is_long_enough() {
    let mut doc = Document::default();
    let words = [
        "ramp",
        "SetBy",
        "Rise",
        "Rise",
        "1500",
        "0,0",
        "5000,0",
        "5000,9000",
        "",
    ];
    run(&mut doc, &words);
    assert!((rise_of(&doc).unwrap() - 1500.0).abs() < 1e-6);
    let short = ["ramp", "SetBy", "Rise", "Rise", "1500", "0,0", "5000,0", ""];
    assert_eq!(made(&short), 0);
}

/// A click that would turn the ramp back on itself is not taken, and the next one is.
#[test]
fn a_corner_with_no_room_is_not_taken() {
    let mut doc = Document::default();
    let words = ["ramp", "0,0", "20000,0", "500,0", "20000,20000", ""];
    run(&mut doc, &words);
    let ramp = doc.opo_object(doc.state().objects[0].id).expect("a ramp");
    let path = &ramp.inputs[PATH];
    assert_eq!(path.len(), 3);
    assert_eq!(path[2], [20000.0, 20000.0, 0.0]);
}

#[test]
fn rest_landings_come_from_their_options_and_take_no_rise() {
    let mut doc = Document::default();
    let words = [
        "ramp",
        "LandingEvery",
        "10000",
        "LandingLength",
        "1500",
        "0,0",
        "50000,0",
        "",
    ];
    run(&mut doc, &words);
    // 44 m of the 50 are sloped.
    assert!((rise_of(&doc).unwrap() - 2640.0).abs() < 1e-6);
}

/// Drawn on the current level, and it moves when the level does.
#[test]
fn a_ramp_is_drawn_on_the_current_level_and_moves_with_it() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).expect("a level");
    let first = doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(first);
    run(&mut doc, &["ramp", "0,0", "20000,0", ""]);
    let id = doc.state().objects[0].id;
    let height = |doc: &Document| doc.opo_object(id).expect("a ramp").inputs[PATH][0][2];
    assert!((height(&doc) - 3000.0).abs() < 1e-9);
    doc.set_level_elevation(first, 3500.0);
    assert!((height(&doc) - 3500.0).abs() < 1e-9);
}
