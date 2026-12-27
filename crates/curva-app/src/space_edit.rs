//! A space's room point: the grip on a space's label that moves the space into another closed
//! room. Dragging it outside every closed room is refused, and the space stays where it was.

use curva_document::Document;
use curva_document::room_spaces::room_point_of;
use curva_kernel::Point;

/// The room points of the selected labels, each with its label's id.
pub(crate) fn selected_points(doc: &Document) -> Vec<(u64, Point)> {
    doc.selection()
        .into_iter()
        .filter_map(|id| {
            let object = doc.state().objects.iter().find(|o| o.id == id)?;
            room_point_of(object).map(|at| (id, at))
        })
        .collect()
}

/// Moves the room point of a label from `from` to `to`, as one undo step. False when the label has
/// no room point at `from`, or the point is outside every closed room on its level.
pub(crate) fn move_point(doc: &mut Document, id: u64, from: Point, to: Point) -> bool {
    let at_from = doc
        .state()
        .objects
        .iter()
        .any(|o| o.id == id && room_point_of(o) == Some(from));
    if !at_from || from == to {
        return false;
    }
    let before = doc.state().clone();
    if doc.move_room_points(&[(id, 1)], |_| to) != 1 {
        return false;
    }
    doc.refresh_history();
    doc.record_change(before);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::opo::OpoObject;
    use curva_document::room_spaces::{ROOM_KEY, point_text};

    /// A label holding a room point at `at`, as a space's label does.
    fn label_at(doc: &mut Document, at: Point) -> u64 {
        let id = doc.add_opo(OpoObject::new(WALL_TYPE));
        doc.add_user_text(id, &[(ROOM_KEY.to_owned(), point_text(at))]);
        id
    }

    #[test]
    fn a_selected_label_shows_its_room_point_and_others_show_none() {
        let mut doc = Document::default();
        let at = [1500.0, 2000.0, 0.0];
        let id = label_at(&mut doc, at);
        assert!(selected_points(&doc).is_empty());
        doc.select(&[id]);
        assert_eq!(selected_points(&doc), vec![(id, at)]);
    }

    #[test]
    fn a_room_point_outside_every_closed_room_does_not_move() {
        let mut doc = Document::default();
        let at = [1500.0, 2000.0, 0.0];
        let id = label_at(&mut doc, at);
        assert!(!move_point(&mut doc, id, at, [9000.0, 2000.0, 0.0]));
        assert_eq!(room_point_of(&doc.state().objects[0]), Some(at));
    }
}
