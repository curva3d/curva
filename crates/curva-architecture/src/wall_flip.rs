//! Flipping a wall: its path runs the other way, its face and core alignment mirror, and the doors and
//! windows in it keep their places in the building. The Flip arrow on screen and the Flip command both
//! call `flip_wall`, as one undo step.

use crate::walls::Alignment;
use curva_document::Document;
use curva_document::Shape;
use curva_document::opo::PATH;
use serde_json::json;

/// Flips the wall `wall`: its path runs the other way and its doors and windows keep their places,
/// as one undo step. Does nothing for an object that is not a wall with a path.
pub fn flip_wall(doc: &mut Document, wall: u64) {
    let Some(path) = doc
        .opo_object(wall)
        .and_then(|o| o.inputs.get(PATH))
        .cloned()
    else {
        return;
    };
    let length: f64 = path
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum();
    let doors: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if opo.host.as_ref().is_some_and(|h| h.wall == wall) => Some(object.id),
            _ => None,
        })
        .collect();

    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.edit_opo(wall, |o| {
        if let Some(path) = o.inputs.get_mut(PATH) {
            path.reverse();
        }
        let mirrored = o
            .values
            .get("location_line")
            .and_then(serde_json::Value::as_str)
            .and_then(Alignment::from_opo)
            .map(mirror_alignment);
        if let Some(alignment) = mirrored {
            o.values
                .insert("location_line".to_owned(), json!(alignment.opo()));
        }
    });
    for door in doors {
        doc.edit_opo(door, |o| {
            if let Some(host) = o.host.as_mut() {
                host.distance = length - host.distance;
                host.hinge_flipped = !host.hinge_flipped;
                host.swing_flipped = !host.swing_flipped;
            }
        });
    }
    doc.squash_undo(mark, before);
}

/// The alignment as it reads from the other side of the path: a face or core on the left is one
/// on the right, and the centres stay.
pub fn mirror_alignment(alignment: Alignment) -> Alignment {
    use Alignment;
    match alignment {
        Alignment::LeftFace => Alignment::RightFace,
        Alignment::RightFace => Alignment::LeftFace,
        Alignment::LeftCore => Alignment::RightCore,
        Alignment::RightCore => Alignment::LeftCore,
        other => other,
    }
}
