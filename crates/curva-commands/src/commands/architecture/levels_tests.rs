//! Walls on levels (spec `docs/specs/levels.md`), through the `Wall` command.

use crate::commands::run;
use curva_document::opo::PATH;
use curva_document::{Document, Unit};

/// The volume of each wall's built solid, in the model's unit cubed.
fn volumes(doc: &Document) -> Vec<f64> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| o.shape.as_instance())
        .flat_map(|i| doc.instance_shapes(&i))
        .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
        .collect()
}

/// The height of the first point of each wall's path.
fn heights(doc: &Document) -> Vec<f64> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .filter_map(|w| w.inputs.get(PATH))
        .map(|path| path[0][2])
        .collect()
}

/// Volume of a 5 m long, 230 mm thick wall of `height` millimetres.
fn wall_of(height: f64) -> f64 {
    5000.0 * 230.0 * height
}

fn assert_one_wall(doc: &Document, height: f64) {
    let v = volumes(doc);
    assert_eq!(v.len(), 1, "{v:?}");
    assert!((v[0] - wall_of(height)).abs() < 5e5, "{v:?} for {height}");
}

/// Applies what a level change did, as the command that made it will.
fn changed(doc: &mut Document, change: impl FnOnce(&mut Document)) {
    let before = doc.state().clone();
    change(doc);
    doc.refresh_history();
    doc.record_change(before);
}

#[test]
fn a_new_wall_stands_on_the_current_level_and_reaches_the_one_above() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 200.0).unwrap();
    doc.add_level("First floor", 3000.0).unwrap();
    run(&mut doc, &["wall", "0,0", "5000,0", ""]);
    assert_eq!(heights(&doc), [200.0]);
    assert_one_wall(&doc, 2800.0);
    assert_eq!(doc.walls_on_level(ground).len(), 1);
    assert!(!doc.remove_level(ground), "a level with walls stays");
}

#[test]
fn a_wall_on_the_top_level_keeps_its_own_height_until_a_level_is_added_above() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).unwrap();
    run(&mut doc, &["wall", "0,0", "5000,0", ""]);
    assert_one_wall(&doc, 3000.0);
    changed(&mut doc, |doc| {
        doc.add_level("First floor", 2600.0).unwrap();
    });
    assert_one_wall(&doc, 2600.0);
}

#[test]
fn moving_a_level_moves_its_walls_and_stretches_those_below() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).unwrap();
    let first = doc.add_level("First floor", 3000.0).unwrap();
    run(&mut doc, &["wall", "0,0", "5000,0", ""]);
    changed(&mut doc, |doc| {
        assert!(doc.set_level_elevation(first, 3500.0));
    });
    assert_one_wall(&doc, 3500.0);
    changed(&mut doc, |doc| {
        assert!(doc.set_level_elevation(ground, 500.0));
    });
    assert_eq!(heights(&doc), [500.0]);
    assert_one_wall(&doc, 3000.0);
    assert!(doc.undo());
    assert_eq!(heights(&doc), [0.0]);
    assert_one_wall(&doc, 3500.0);
}

#[test]
fn a_wall_can_keep_its_own_height_under_a_level() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 4000.0).unwrap();
    run(&mut doc, &["wall", "tolevelabove=no", "0,0", "5000,0", ""]);
    assert_one_wall(&doc, 3000.0);
}

#[test]
fn a_model_in_metres_reaches_the_level_above_too() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 2.5).unwrap();
    run(&mut doc, &["wall", "0,0", "5,0", ""]);
    let v = volumes(&doc);
    assert!((v[0] - 5.0 * 0.23 * 2.5).abs() < 1e-3, "{v:?}");
}

#[test]
fn walls_from_curves_reach_the_level_above_unless_told_not_to() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 2600.0).unwrap();
    run(&mut doc, &["line", "0,0", "5000,0"]);
    let line = doc.state().objects[0].id;
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "wallfromcurves");
    doc.select(&[line]);
    processor.submit(&mut doc, "");
    // The walls wait for the option and Enter.
    processor.submit(&mut doc, "tolevelabove=no");
    processor.submit(&mut doc, "");
    let v = volumes(&doc);
    assert!((v[0] - wall_of(3000.0)).abs() < 5e5, "{v:?}");
}

/// A wall on a locked layer goes up with its level: the lock keeps a user's edits off it, but a
/// level moving is the document's own change, so the wall rises by the same amount.
#[test]
fn a_level_moves_a_locked_wall_with_it() {
    let mut doc = Document::default();
    let _ground = doc.add_level("Ground floor", 0.0).expect("a level");
    let first = doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(first);
    let base = doc.current_layer();
    let walls = doc.add_layer("Walls".to_owned());
    doc.set_current_layer(walls);
    run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
    let wall = doc.state().objects.last().unwrap().id;
    doc.set_current_layer(base);
    doc.set_layer_locked(walls, true);
    let before = doc.opo_object(wall).unwrap().inputs[PATH][0][2];
    assert!(doc.set_level_elevation(first, 3500.0));
    let after = doc.opo_object(wall).unwrap().inputs[PATH][0][2];
    assert!((after - before - 500.0).abs() < 1e-6, "{before} {after}");
}

#[test]
fn a_typed_height_keeps_the_wall_from_following_the_level_above() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 4000.0).unwrap();
    run(&mut doc, &["wall", "height=2500", "0,0", "5000,0", ""]);
    assert_one_wall(&doc, 2500.0);
}
