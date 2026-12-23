use crate::Document;
use crate::opo::{OpoObject, PATH};

#[test]
fn a_copy_keeps_the_switch_a_deleted_object_leaves_none_and_undo_brings_it_back() {
    let mut doc = Document::default();
    let level = doc.add_level("First", 3000.0).expect("level");
    let wall = doc.add_opo(
        OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.put_on_level(wall, Some(level));
    doc.set_moves_with_level(&[wall], false);
    let copy = doc.copy(&[wall], [0.0, 1000.0, 0.0])[0];
    assert!(!doc.state().levels.moves_with_level(copy));
    doc.refresh_history();
    doc.remove(&[copy]);
    // Nothing is left behind for the deleted copy.
    assert!(doc.state().levels.moves_with_level(copy));
    doc.refresh_history();
    assert!(doc.undo());
    assert!(!doc.state().levels.moves_with_level(copy));
}

#[test]
fn a_duplicated_level_that_is_off_is_off_too() {
    let mut doc = Document::default();
    let level = doc.add_level("First", 3000.0).expect("level");
    assert!(doc.set_level_linked(level, false));
    let copy = doc.duplicate_level(level).expect("copy");
    assert!(!doc.state().levels.linked(copy));
}
