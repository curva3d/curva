//! `ProfileFromCurve` run through the processor. Each run starts from the next free name, "Profile",
//! "Profile 2", ..., so a name typed in one run is not the default of the next.
//!
//! Units: the squares are drawn in millimetres (the document's unit is millimetres here).

use crate::Processor;
use curva_document::Document;
use curva_kernel::Curve;

/// A closed square of `side` millimetres with a corner at the origin, as a polyline.
fn square(side: f64) -> Curve {
    Curve::polyline(
        vec![
            [0.0, 0.0, 0.0],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
        ],
        true,
    )
    .unwrap()
}

/// The names of the document's own profiles, in order.
fn names(doc: &Document) -> Vec<String> {
    doc.own_profiles().iter().map(|p| p.name.clone()).collect()
}

#[test]
fn each_run_starts_from_the_next_free_name() {
    // Hand-worked: run 1 types "Column A", so no profile is called "Profile" yet; run 2 takes
    // Enter, and "Profile" is free, so it is named "Profile" and not "Column A".
    let mut doc = Document::default();
    let first = doc.add(square(300.0));
    let second = doc.add(square(200.0));
    let mut processor = Processor::default();
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[first]);
    // Enter ends the picks, and Enter skips the optional base point.
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "Name=Column A");
    processor.submit(&mut doc, "");
    assert!(!processor.is_running());
    assert_eq!(names(&doc), vec!["Column A"]);
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[second]);
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    assert!(!processor.is_running());
    assert_eq!(names(&doc), vec!["Column A", "Profile"]);
}

#[test]
fn the_second_run_is_named_next_free_after_a_default_one() {
    // Hand-worked: run 1 takes Enter and is "Profile"; run 2 takes Enter and is "Profile 2".
    let mut doc = Document::default();
    let first = doc.add(square(300.0));
    let second = doc.add(square(200.0));
    let mut processor = Processor::default();
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[first]);
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    assert_eq!(names(&doc), vec!["Profile"]);
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[second]);
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    assert_eq!(names(&doc), vec!["Profile", "Profile 2"]);
}
