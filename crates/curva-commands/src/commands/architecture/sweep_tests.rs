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

/// A wall started, one point clicked, then Escape, as the Escape key does it.
fn escape_halfway(doc: &mut Document) -> crate::Processor {
    let mut processor = crate::Processor::default();
    processor.submit(doc, "wall");
    processor.click(doc, [0.0, 0.0, 0.0]);
    processor.cancel(doc);
    processor
}

#[test]
fn escape_halfway_through_a_wall_makes_nothing_and_stops() {
    let mut doc = Document::default();
    let processor = escape_halfway(&mut doc);
    assert!(!processor.is_running(), "the command has stopped");
    assert_eq!(doc.state().objects.len(), 0, "no wall");
}

#[test]
fn a_locked_layer_refuses_a_command_and_says_so() {
    let mut doc = Document::default();
    let line = doc.add(Curve::line([0.0; 3], [3000.0, 0.0, 0.0]).unwrap());
    let layer = doc.add_layer("Locked".to_string());
    doc.move_to_layer(&[line], layer);
    doc.set_layer_locked(layer, true);
    doc.select(&[line]);
    let processor = run(&mut doc, &["wallfromcurves"]);
    assert_eq!(doc.state().objects.len(), 1, "no wall from a locked line");
    assert!(
        processor.log().iter().any(|l| l.contains("locked")),
        "{:?}",
        processor.log()
    );
}

#[test]
fn a_new_wall_crossing_a_wall_with_a_door_is_made_and_the_door_stays() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "4000,0", ""]);
    run(&mut doc, &["door", "2000,300"]);
    let door = doc.state().objects[1].id;
    let host_before = doc.opo_object(door).and_then(|d| d.host);
    run(&mut doc, &["wall", "2600,-1000", "2600,1000", ""]);
    assert_eq!(doc.state().objects.len(), 3, "wall, door, and the new wall");
    assert_eq!(
        doc.opo_object(door).and_then(|d| d.host),
        host_before,
        "the door keeps its wall"
    );
}

#[test]
fn a_new_wall_through_a_door_opening_says_so_in_one_line() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "4000,0", ""]);
    run(&mut doc, &["door", "2000,300"]);
    let processor = run(&mut doc, &["wall", "2000,-1000", "2000,1000", ""]);
    assert!(
        processor.log().iter().any(|l| l.contains("opening")),
        "{:?}",
        processor.log()
    );
}

#[test]
fn a_door_on_a_locked_wall_is_refused_and_says_so() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "4000,0", ""]);
    let wall = doc.state().objects[0].id;
    let layer = doc.add_layer("Locked".to_string());
    doc.move_to_layer(&[wall], layer);
    doc.set_layer_locked(layer, true);
    let processor = run(&mut doc, &["door", "2000,300"]);
    assert!(
        processor.log().iter().any(|l| l.contains("locked layer")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 1, "no door");
}

#[test]
fn a_wall_is_made_on_a_locked_current_layer_as_a_line_is() {
    let mut doc = Document::default();
    let layer = doc.add_layer("Locked".to_string());
    doc.set_layer_locked(layer, true);
    doc.set_current_layer(layer);
    run(&mut doc, &["wall", "0,0", "3000,0", ""]);
    assert_eq!(doc.state().objects.len(), 1, "the wall is made");
}

#[test]
fn a_wall_beside_a_door_but_not_through_its_span_is_not_reported() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "4000,0", ""]);
    run(&mut doc, &["door", "2000,300"]);
    let processor = run(&mut doc, &["wall", "2800,-1000", "2800,1000", ""]);
    assert!(
        !processor.log().iter().any(|l| l.contains("opening")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 3, "the new wall is made");
}

#[test]
fn a_door_with_no_wall_to_go_in_says_why_nothing_was_made() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["door", ""]);
    assert!(
        processor.log().iter().any(|l| l.contains("Pick a wall")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 0, "no door");
}

#[test]
fn a_window_with_no_wall_to_go_in_says_why_nothing_was_made() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["window", ""]);
    assert!(
        processor.log().iter().any(|l| l.contains("Pick a wall")),
        "{:?}",
        processor.log()
    );
    assert_eq!(doc.state().objects.len(), 0, "no window");
}
