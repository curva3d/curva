use crate::Document;
use crate::opo::{OpoObject, PATH};

/// A wall of the given type name on `level`, put there; its id.
fn wall_on(doc: &mut Document, level: u64) -> u64 {
    let wall = doc.add_opo(
        OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.put_on_level(wall, Some(level));
    wall
}

/// The height of a wall's path, in the model's unit.
fn height_of(doc: &Document, id: u64) -> f64 {
    doc.opo_object(id)
        .and_then(|o| o.inputs.get(PATH))
        .and_then(|p| p.first())
        .map_or(f64::NAN, |p| p[2])
}

#[test]
fn an_object_follows_its_level_only_while_both_switches_are_on() {
    let mut doc = Document::default();
    let level = doc.add_level("First", 3000.0).expect("level");
    let wall = wall_on(&mut doc, level);
    let fixed = wall_on(&mut doc, level);
    let before = doc.state().clone();
    assert_eq!(doc.set_moves_with_level(&[fixed], false), 1);
    doc.record_change(before);
    let start = height_of(&doc, wall);
    assert!(doc.set_level_elevation(level, 4000.0));
    assert!((height_of(&doc, wall) - (start + 1000.0)).abs() < 1e-6);
    assert!((height_of(&doc, fixed) - start).abs() < 1e-6);
    // The level's switch off: nothing moves when it changes.
    let before = doc.state().clone();
    assert!(doc.set_level_linked(level, false));
    doc.record_change(before);
    doc.refresh_history();
    let held = height_of(&doc, wall);
    assert!(doc.set_level_elevation(level, 5000.0));
    assert!((height_of(&doc, wall) - held).abs() < 1e-6);
    // On again: nothing jumps at once.
    let before = doc.state().clone();
    assert!(doc.set_level_linked(level, true));
    doc.record_change(before);
    assert!((height_of(&doc, wall) - held).abs() < 1e-6);
    // Undo takes the switch back.
    doc.refresh_history();
    assert!(doc.undo());
    assert!(!doc.state().levels.linked(level));
}

#[test]
fn switching_a_level_off_switches_its_sub_levels_and_their_sub_levels_too() {
    let mut doc = Document::default();
    let first = doc.add_level("First", 3000.0).expect("level");
    let mezzanine = doc
        .add_sub_level(first, "Mezzanine", 1500.0)
        .expect("sub-level");
    let loft = doc
        .add_sub_level(mezzanine, "Loft", 800.0)
        .expect("sub-level of a sub-level");
    assert!(doc.set_level_linked(first, false));
    let levels = &doc.state().levels;
    assert!(!levels.linked(mezzanine), "a sub-level follows its parent");
    assert!(
        !levels.linked(loft),
        "and so does a sub-level of a sub-level"
    );
    assert!(doc.set_level_linked(first, true));
    assert!(doc.state().levels.linked(loft));
}
