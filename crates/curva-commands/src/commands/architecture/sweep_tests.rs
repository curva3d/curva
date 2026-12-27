//! Awkward input to the wall, rectangle and slab commands. Each one makes what it should, or
//! changes nothing and says why in one line; undo takes back exactly what was made.

use crate::commands::run;
use curva_document::{Curve, Document, Unit};

#[test]
fn a_wall_from_one_point_says_why_nothing_was_made() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["wall", "0,0", ""]);
    assert!(
        processor
            .log()
            .iter()
            .any(|l| l.contains("Pick two points")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 0, "no wall");
}

#[test]
fn a_wall_with_every_side_under_a_millimetre_changes_nothing_and_says_why() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["wall", "0,0", "0.5,0", ""]);
    assert!(
        processor
            .log()
            .iter()
            .any(|l| l.contains("shorter than 1 mm")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 0, "no wall");
}

#[test]
fn the_millimetre_limit_is_a_real_length_in_a_metre_model() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    run(&mut doc, &["wall", "0,0", "0.0005,0", ""]);
    assert_eq!(doc.state().objects.len(), 0, "half a millimetre is no wall");
    run(&mut doc, &["wall", "0,0", "0.002,0", ""]);
    assert_eq!(doc.state().objects.len(), 1, "two millimetres is a wall");
}

#[test]
fn a_rectangle_with_corners_on_one_line_changes_nothing_and_says_why() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["WallRectangle", "0,0", "3000,0"]);
    assert!(
        processor
            .log()
            .iter()
            .any(|l| l.contains("lie on one line")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 0, "no wall");
}

#[test]
fn a_slab_from_two_corners_changes_nothing_and_says_why() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["Slab", "0,0", "3000,0", ""]);
    assert!(
        processor
            .log()
            .iter()
            .any(|l| l.contains("Pick the closed curves")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 0, "no slab");
}

#[test]
fn undo_takes_back_a_wall_and_leaves_the_model_as_it_was() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "3000,0", ""]);
    assert_eq!(doc.state().objects.len(), 1);
    assert!(doc.undo());
    assert_eq!(doc.state().objects.len(), 0, "the wall is gone");
}

#[test]
fn a_closed_square_of_lines_makes_four_walls_and_keeps_the_square() {
    let mut doc = Document::default();
    let square = doc.add(
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [3000.0, 0.0, 0.0],
                [3000.0, 3000.0, 0.0],
                [0.0, 3000.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.select(&[square]);
    run(&mut doc, &["wallfromcurves"]);
    assert_eq!(doc.state().objects.len(), 5, "the square and four walls");
}

#[test]
fn a_doubled_point_in_a_closed_square_makes_four_walls() {
    let mut doc = Document::default();
    let square = doc.add(
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [3000.0, 0.0, 0.0],
                [3000.0, 3000.0, 0.0],
                [0.0, 3000.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.select(&[square]);
    run(&mut doc, &["wallfromcurves"]);
    assert_eq!(
        doc.state().objects.len(),
        5,
        "the zero-length side is no wall; the other four are"
    );
}

#[test]
fn an_arc_with_a_line_leaves_the_arc_out_and_says_so() {
    let mut doc = Document::default();
    let line = doc.add(Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
    let arc = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
    doc.select(&[line, arc]);
    let processor = run(&mut doc, &["wallfromcurves"]);
    assert_eq!(
        doc.state().objects.len(),
        3,
        "the line, the arc and one wall"
    );
    assert!(
        processor.log().iter().any(|l| l.contains("were left out")),
        "{:?}",
        processor.log()
    );
}

#[test]
fn a_wall_picked_for_wallfromcurves_is_refused_and_says_why() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "3000,0", ""]);
    let wall = doc.state().objects[0].id;
    doc.select(&[wall]);
    let processor = run(&mut doc, &["wallfromcurves"]);
    assert!(
        processor
            .log()
            .iter()
            .any(|l| l.contains("Only lines and polylines")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 1, "only the wall");
}
