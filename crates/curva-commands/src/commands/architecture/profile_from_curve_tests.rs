//! `ProfileFromCurve` run through the processor: the picks (a curve inside another makes a hole),
//! a refused pick asked again, a re-pick by typed name, the done line, and each run starting from
//! the next free name, "Profile", "Profile 2", ...
//!
//! Units: the profile is kept in millimetres whatever the model's unit, so each area is in mm².
//! The squares are drawn in millimetres in a millimetre model, and in metres in a metre model.

use crate::Processor;
use curva_document::{Document, Unit};
use curva_kernel::Curve;

/// A closed square of `side` with a corner at (`at`, `at`), as a polyline, in the model's unit.
fn square(at: f64, side: f64) -> Curve {
    Curve::polyline(
        vec![
            [at, at, 0.0],
            [at + side, at, 0.0],
            [at + side, at + side, 0.0],
            [at, at + side, 0.0],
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
    let first = doc.add(square(0.0, 300.0));
    let second = doc.add(square(0.0, 200.0));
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
fn a_curve_inside_another_makes_a_hole_in_millimetres_and_in_metres() {
    // Hand-worked: a 300 mm square with a 100 mm square inside it is 90 000 − 10 000 = 80 000 mm².
    // In a metre model the same squares are 0.3 m and 0.1 m, and the profile is still 80 000 mm².
    for unit in [Unit::Millimetres, Unit::Metres] {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let (side, inner) = match unit {
            Unit::Metres => (0.3, 0.1),
            _ => (300.0, 100.0),
        };
        let outer_id = doc.add(square(0.0, side));
        let inner_id = doc.add(square(side / 3.0, inner));
        let mut processor = Processor::default();
        processor.submit(&mut doc, "profilefromcurve");
        doc.select(&[outer_id, inner_id]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "");
        assert_eq!(names(&doc), vec!["Profile"]);
        let profile = &doc.own_profiles()[0];
        assert_eq!(profile.holes.len(), 1);
        assert!(
            (profile.area_mm2() - 80_000.0).abs() < 1.0,
            "{}",
            profile.area_mm2()
        );
        assert!(processor.log().last().unwrap().contains("Made the profile"));
    }
}

#[test]
fn an_open_curve_is_refused_and_asked_again() {
    // Hand-worked: an open polyline has no inside, so the pick is refused, the step is asked
    // again, and the closed square picked next makes "Profile".
    let mut doc = Document::default();
    let open = doc.add(
        Curve::polyline(
            vec![[0.0, 0.0, 0.0], [300.0, 0.0, 0.0], [300.0, 300.0, 0.0]],
            false,
        )
        .unwrap(),
    );
    let closed = doc.add(square(0.0, 300.0));
    let mut processor = Processor::default();
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[open]);
    processor.submit(&mut doc, "");
    assert!(processor.is_running(), "the refusal asks again");
    // It is the curves step asking again (an objects pick, not the base point), and the reason
    // the open curve was refused for is the prompt.
    let request = processor.current_request().expect("asked again");
    assert_eq!(request.kind, crate::Kind::Objects, "the same step");
    let question = processor.question().expect("a question");
    assert!(question.contains("The curve is open"), "{question}");
    assert!(doc.own_profiles().is_empty());
    doc.select(&[closed]);
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    assert!(!processor.is_running());
    assert_eq!(names(&doc), vec!["Profile"]);
}

#[test]
fn a_typed_name_of_a_profile_repicks_it_and_the_done_line_says_so() {
    // Hand-worked: run 1 makes "Column A" from a 300 mm square, 90 000 mm². Run 2 picks a 200 mm
    // square and types the same name, so the profile changes to 40 000 mm² and there is still one.
    let mut doc = Document::default();
    let big = doc.add(square(0.0, 300.0));
    let small = doc.add(square(0.0, 200.0));
    let mut processor = Processor::default();
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[big]);
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "Name=Column A");
    processor.submit(&mut doc, "");
    assert!((doc.own_profiles()[0].area_mm2() - 90_000.0).abs() < 1.0);
    processor.submit(&mut doc, "profilefromcurve");
    doc.select(&[small]);
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "");
    processor.submit(&mut doc, "Name=Column A");
    processor.submit(&mut doc, "");
    assert_eq!(names(&doc), vec!["Column A"]);
    assert!((doc.own_profiles()[0].area_mm2() - 40_000.0).abs() < 1.0);
    assert!(
        processor
            .log()
            .last()
            .unwrap()
            .contains("Changed the profile")
    );
}
