//! Awkward input to the wall, rectangle and slab commands. Each one makes what it should, or
//! changes nothing and says why in one line; undo takes back exactly what was made.

use crate::commands::run;
use curva_document::{Document, Unit};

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
