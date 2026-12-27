//! Setting a straight wall's length: its start stays and its end moves along the wall, and the walls
//! joined at that end follow, as they do when the end is dragged. Several walls can be set at once,
//! as one undo step. A wall that cannot change is left as it is and counted: a locked wall, or one
//! joined to a locked wall, a wall with a bend, or one that would be shorter than 100 mm.

use crate::wall_edit::{corners, move_corner_in_doc, walls};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The shortest a wall may be, in millimetres.
const MIN_MM: f64 = 100.0;

/// How many walls changed, and how many were left as they were.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LengthChange {
    pub(crate) changed: usize,
    pub(crate) refused: usize,
}

/// The end of a wall from `start` towards `end`, moved so the wall is `length` model units long. The
/// end keeps its height. None when the two ends are at one place, so there is no direction.
pub(crate) fn end_at(start: Point, end: Point, length: f64) -> Option<Point> {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let along = dx.hypot(dy);
    (along > f64::EPSILON).then(|| {
        [
            start[0] + dx / along * length,
            start[1] + dy / along * length,
            end[2],
        ]
    })
}

/// Sets the length of each wall in `ids`, in model units, as one undo step. Each wall is read as it
/// is when its turn comes, so a wall whose end a joined wall has just moved starts from there.
pub(crate) fn set_lengths(doc: &mut Document, ids: &[u64], length: f64) -> LengthChange {
    let unit_mm = doc.state().unit.millimetres();
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    let mut change = LengthChange::default();
    for &id in ids {
        if set_length(doc, id, length, unit_mm).is_some() {
            change.changed += 1;
        } else {
            change.refused += 1;
        }
    }
    doc.squash_undo(mark, before);
    change
}

/// Sets one wall's length. None, with nothing changed, when the wall cannot change.
fn set_length(doc: &mut Document, id: u64, length: f64, unit_mm: f64) -> Option<()> {
    let (start, end) = straight_ends(doc, id)?;
    if length * unit_mm + 1e-9 < MIN_MM || touches_locked(doc, id, start, end) {
        return None;
    }
    let to = end_at(start, end, length)?;
    move_corner_in_doc(doc, end, to);
    Some(())
}

/// The two ends of a wall that has exactly two points, and a length. None for anything else.
fn straight_ends(doc: &Document, id: u64) -> Option<(Point, Point)> {
    let object = doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE)?;
    let path = object.inputs.get(PATH)?;
    let [start, end] = path.as_slice() else {
        return None;
    };
    let (start, end) = (*start, *end);
    ((end[0] - start[0]).hypot(end[1] - start[1]) > f64::EPSILON).then_some((start, end))
}

/// Whether the wall, or a wall joined to it at either end, is locked.
fn touches_locked(doc: &Document, id: u64, start: Point, end: Point) -> bool {
    let locked = |wall: u64| doc.state().objects.iter().any(|o| o.id == wall && o.locked);
    locked(id)
        || [start, end].into_iter().any(|corner| {
            walls(doc)
                .into_iter()
                .any(|wall| locked(wall) && corners(doc, wall).contains(&corner))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Unit;
    use curva_document::opo::{OpoObject, PATH};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn wall(doc: &mut Document, start: Point, end: Point) -> u64 {
        doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, vec![start, end]))
    }

    fn path_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .cloned()
            .unwrap_or_default()
    }

    #[test]
    fn the_end_moves_along_the_wall_and_keeps_its_height() {
        let end = end_at([0.0, 0.0, 0.0], [4000.0, 0.0, 300.0], 6000.0).expect("a direction");
        assert!(
            close(end[0], 6000.0) && close(end[1], 0.0) && close(end[2], 300.0),
            "{end:?}"
        );
        let diagonal = end_at([0.0, 0.0, 0.0], [3.0, 4.0, 0.0], 10.0).expect("a direction");
        assert!(
            close(diagonal[0], 6.0) && close(diagonal[1], 8.0),
            "{diagonal:?}"
        );
        assert_eq!(end_at([1.0, 1.0, 0.0], [1.0, 1.0, 0.0], 5.0), None);
    }

    #[test]
    fn a_length_is_one_undo_step_and_the_start_stays() {
        let mut doc = Document::default();
        let id = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let change = set_lengths(&mut doc, &[id], 6000.0);
        assert_eq!(
            change,
            LengthChange {
                changed: 1,
                refused: 0
            }
        );
        let p = path_of(&doc, id);
        assert!(close(p[0][0], 0.0) && close(p[1][0], 6000.0), "{p:?}");
        assert!(doc.undo(), "one undo takes the length back");
        assert_eq!(path_of(&doc, id), vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_metre_model_takes_the_length_in_its_own_units() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = wall(&mut doc, [0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        assert_eq!(set_lengths(&mut doc, &[id], 6.0).changed, 1);
        assert!(close(path_of(&doc, id)[1][0], 6.0));
    }

    #[test]
    fn several_walls_are_set_and_the_refused_ones_counted() {
        let mut doc = Document::default();
        let a = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let b = wall(&mut doc, [0.0, 2000.0, 0.0], [3000.0, 2000.0, 0.0]);
        let locked = wall(&mut doc, [0.0, 4000.0, 0.0], [3000.0, 4000.0, 0.0]);
        doc.lock(&[locked]);
        let bent = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(
            PATH,
            vec![
                [0.0, 6000.0, 0.0],
                [2000.0, 6000.0, 0.0],
                [2000.0, 8000.0, 0.0],
            ],
        ));
        let change = set_lengths(&mut doc, &[a, b, locked, bent], 5000.0);
        assert_eq!(
            change,
            LengthChange {
                changed: 2,
                refused: 2
            }
        );
        assert!(close(path_of(&doc, a)[1][0], 5000.0));
        assert!(close(path_of(&doc, b)[1][0], 5000.0));
        assert_eq!(
            path_of(&doc, locked),
            vec![[0.0, 4000.0, 0.0], [3000.0, 4000.0, 0.0]]
        );
        assert!(doc.undo(), "all of them are one undo step");
        assert!(close(path_of(&doc, a)[1][0], 4000.0));
        assert!(close(path_of(&doc, b)[1][0], 3000.0));
    }

    #[test]
    fn a_wall_joined_to_a_locked_wall_is_refused() {
        let mut doc = Document::default();
        let a = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let b = wall(&mut doc, [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]);
        doc.lock(&[b]);
        assert_eq!(
            set_lengths(&mut doc, &[a], 6000.0),
            LengthChange {
                changed: 0,
                refused: 1
            }
        );
        assert!(close(path_of(&doc, a)[1][0], 4000.0));
    }

    #[test]
    fn a_wall_joined_at_its_end_follows_the_new_end() {
        let mut doc = Document::default();
        let a = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let b = wall(&mut doc, [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]);
        set_lengths(&mut doc, &[a], 6000.0);
        let p = path_of(&doc, b);
        assert!(close(p[0][0], 6000.0) && close(p[0][1], 0.0), "{p:?}");
        assert!(
            close(p[1][0], 4000.0) && close(p[1][1], 3000.0),
            "b's far end stays"
        );
    }

    #[test]
    fn a_length_under_100_mm_is_refused() {
        let mut doc = Document::default();
        let id = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        assert_eq!(
            set_lengths(&mut doc, &[id], 50.0),
            LengthChange {
                changed: 0,
                refused: 1
            }
        );
        assert!(close(path_of(&doc, id)[1][0], 4000.0));
    }
}
