//! The ramp's rise: `SetBy` chooses Slope (6 percent by default) or Rise, and only the chosen one
//! is used. A slope above 12 percent is refused, so no ramp is made.

use crate::commands::run;
use curva_architecture::ramp_object::{self, RAMP_TYPE};
use curva_document::opo::PATH;
use curva_document::{Document, Unit};

/// The rise, in millimetres, of the ramp in the document, if it has one.
fn rise_of(doc: &Document) -> Option<f64> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .find(|o| o.opo_type == RAMP_TYPE)
        .and_then(|o| ramp_object::number(&o.values, "rise"))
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
