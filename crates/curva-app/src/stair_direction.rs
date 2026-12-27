//! A stair's walking direction (item five of `check/stair-edit`): swapping it reverses the stair's path, so it goes up the
//! other way, and an L's turn flips to keep its hand. A spiral keeps its direction, as its centre is its first point.

use crate::stair_edit::is_stair;
use curva_architecture::stairs::{self, PATH};
use curva_document::Document;

/// Swaps which way a stair goes up and down, as one undo step: its path is reversed, and an L's turn flips from left to
/// right or back. `false` when `id` is not a stair, or is a spiral.
pub(crate) fn swap_direction(doc: &mut Document, id: u64) -> bool {
    if !is_stair(doc, id) || doc.opo_object(id).is_some_and(|o| o.opo_type == stairs::SPIRAL) {
        return false;
    }
    doc.edit_opo(id, |stair| {
        if let Some(path) = stair.inputs.get_mut(PATH) {
            path.reverse();
        }
        let flipped = match stair.values.get("turn").and_then(|v| v.as_str()) {
            Some("left") => Some("right"),
            Some("right") => Some("left"),
            _ => None,
        };
        if let Some(turn) = flipped {
            stair.values.insert("turn".to_owned(), turn.into());
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;
    use curva_kernel::Point;

    fn stair(opo_type: &str, path: Vec<Point>, turn: Option<&str>) -> (Document, u64) {
        let mut doc = Document::default();
        let mut object = OpoObject::new(opo_type).with_input(PATH, path);
        if let Some(turn) = turn {
            object.values.insert("turn".to_owned(), turn.into());
        }
        let id = doc.add_opo(object);
        (doc, id)
    }

    fn path_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .cloned()
            .expect("a path")
    }

    #[test]
    fn a_straight_stair_goes_the_other_way_when_swapped_in_both_units() {
        for (path, unit) in [
            (vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 1.0),
            (vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]], 1000.0),
        ] {
            let (mut doc, id) = stair(stairs::STRAIGHT, path.clone(), None);
            assert!(swap_direction(&mut doc, id), "unit {unit}");
            assert_eq!(path_of(&doc, id), vec![path[1], path[0]], "unit {unit}");
        }
    }

    #[test]
    fn an_l_keeps_its_hand_when_swapped() {
        let path = vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]];
        let (mut doc, id) = stair(stairs::L_SHAPED, path.clone(), Some("left"));
        assert!(swap_direction(&mut doc, id));
        let swapped = doc.opo_object(id).expect("the stair");
        assert_eq!(swapped.values.get("turn").and_then(|v| v.as_str()), Some("right"));
        assert_eq!(path_of(&doc, id), vec![path[2], path[1], path[0]]);
    }

    #[test]
    fn a_spiral_is_not_swapped() {
        let path = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let (mut doc, id) = stair(stairs::SPIRAL, path.clone(), None);
        assert!(!swap_direction(&mut doc, id));
        assert_eq!(path_of(&doc, id), path);
    }
}
