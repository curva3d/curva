//! What the lock leaves alone: a user's command on a locked object, a door that follows its wall
//! only when the wall really changed, and the count of what was left, cleared when a command starts.

use crate::commands::run;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Curve;

/// A wall with a door in it, both on a layer that is then locked. Returns the document, the wall
/// and the door.
fn locked_wall_with_door() -> (Document, u64, u64) {
    let mut doc = Document::default();
    let locked = doc.add_layer("Locked".to_owned());
    doc.set_current_layer(locked);
    run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
    let wall = doc.state().objects.last().unwrap().id;
    run(&mut doc, &["door", "2500,0"]);
    let door = doc.state().objects.last().unwrap().id;
    let other = doc.add_layer("Other".to_owned());
    doc.set_current_layer(other);
    doc.set_layer_locked(locked, true);
    (doc, wall, door)
}

/// A locked wall does not move with its door, and the door stays where it was: the door follows
/// its wall only when the wall really changed.
#[test]
fn a_door_stays_when_its_locked_wall_is_moved() {
    let (mut doc, wall, door) = locked_wall_with_door();
    let path_before = doc.opo_object(wall).unwrap().inputs[PATH].clone();
    let distance_before = doc.opo_object(door).unwrap().host.unwrap().distance;
    doc.select(&[wall, door]);
    run(&mut doc, &["move", "0,0,0", "1000,0,0"]);
    assert_eq!(doc.opo_object(wall).unwrap().inputs[PATH], path_before);
    assert_eq!(
        doc.opo_object(door).unwrap().host.unwrap().distance,
        distance_before
    );
}

/// A user's rename of a locked object leaves its name, and the count says one object was left.
#[test]
fn a_user_rename_of_a_locked_object_is_left_out_and_counted() {
    let mut doc = Document::default();
    let locked = doc.add_layer("Locked".to_owned());
    doc.set_current_layer(locked);
    let id = doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
    let other = doc.add_layer("Other".to_owned());
    doc.set_current_layer(other);
    doc.set_layer_locked(locked, true);
    doc.set_object_name(id, "Renamed");
    assert_eq!(
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .name,
        ""
    );
    assert_eq!(doc.take_left_out(), 1);
}

/// The count is cleared when a command starts, so a change made between commands does not show
/// up in the next command's line.
#[test]
fn a_count_from_outside_a_command_is_cleared_when_one_starts() {
    let mut doc = Document::default();
    let locked = doc.add_layer("Locked".to_owned());
    doc.set_current_layer(locked);
    let id = doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
    let other = doc.add_layer("Other".to_owned());
    doc.set_current_layer(other);
    doc.set_layer_locked(locked, true);
    doc.set_object_name(id, "Renamed");
    run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
    assert_eq!(doc.take_left_out(), 0);
}
