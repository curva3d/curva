//! Guides that move what is tied to them. A guide with Enabled on moves the corners of walls and
//! slabs tied to it, by the part of its move that is square to it: sliding a guide along itself
//! moves nothing. Only a whole move of a guide does this; dragging one of its ends only changes its
//! line, so nothing tied moves then. An object ties its corners to the guides they lie on when it
//! is made or copied, whether or not a guide is enabled; a corner at the crossing of two guides is
//! tied to both, and each guide moves it by its own square part. A corner moved by hand lets go of
//! its ties, and deleting a guide clears the ties to it.

use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::tie::{Place, Tie};
use crate::{Document, Shape};
use curva_kernel::Point;

/// The user text key a guide keeps its Enabled setting under; present when it is on.
pub const ENABLED_KEY: &str = ".curva.va.guide.enabled";

/// The user text key a guide keeps its label under (the guide command writes it); a straight line
/// with this key is a guide.
pub const GUIDE_LABEL_KEY: &str = ".curva.va.guide.label";

/// How many guides one corner can be tied to: the crossing of two.
const TIES_PER_CORNER: usize = 2;

/// The input that holds an object's corners: a wall's path or a slab's boundary.
fn corner_input(object: &OpoObject) -> Option<&'static str> {
    [PATH, BOUNDARY]
        .into_iter()
        .find(|key| object.inputs.contains_key(*key))
}

/// The part of the move `by` that is square to the line from `start` to `end`, or `None` for a
/// line with no length.
fn square_part(by: Point, start: Point, end: Point) -> Option<Point> {
    let along = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let length = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
    if length == 0.0 {
        return None;
    }
    let unit = [along[0] / length, along[1] / length, along[2] / length];
    let dot = by[0] * unit[0] + by[1] * unit[1] + by[2] * unit[2];
    Some([
        by[0] - dot * unit[0],
        by[1] - dot * unit[1],
        by[2] - dot * unit[2],
    ])
}

/// Whether `point` lies on the segment from `start` to `end`, within `within` (model units).
fn on_segment(point: Point, start: Point, end: Point, within: f64) -> bool {
    let along = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let length2 = along[0] * along[0] + along[1] * along[1] + along[2] * along[2];
    if length2 == 0.0 {
        return false;
    }
    let from = [
        point[0] - start[0],
        point[1] - start[1],
        point[2] - start[2],
    ];
    let t = (from[0] * along[0] + from[1] * along[1] + from[2] * along[2]) / length2;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    let off = [
        from[0] - t * along[0],
        from[1] - t * along[1],
        from[2] - t * along[2],
    ];
    (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() < within
}

impl Document {
    /// Turns a guide's Enabled setting on or off. It is off by default.
    pub fn set_guide_enabled(&mut self, guide: u64, on: bool) {
        self.set_user_text(&[guide], ENABLED_KEY, if on { "1" } else { "" });
    }

    /// Whether a guide's Enabled setting is on.
    #[must_use]
    pub fn guide_enabled(&self, guide: u64) -> bool {
        self.state
            .object(guide)
            .is_some_and(|object| object.user_text.contains_key(ENABLED_KEY))
    }

    /// Ties each corner of the given walls and slabs to the guides it lies on, replacing their
    /// ties; an object with no corners, or no corner on a guide, ends with none. Returns how many
    /// ties were made.
    pub fn tie_to_guides(&mut self, ids: &[u64]) -> usize {
        let lines = self.guide_lines();
        let within = 1.0 / self.state().unit.millimetres();
        let mut made = 0;
        for &id in ids {
            let Some(corners) = self.opo_object(id).and_then(|object| {
                let key = corner_input(object)?;
                object.inputs.get(key).cloned()
            }) else {
                continue;
            };
            let mut ties = vec![None; corners.len() * TIES_PER_CORNER];
            for (index, &corner) in corners.iter().enumerate() {
                let on = lines
                    .iter()
                    .filter(|(_, start, end)| on_segment(corner, *start, *end, within))
                    .take(TIES_PER_CORNER);
                for (slot, &(guide, start, _)) in on.enumerate() {
                    ties[index * TIES_PER_CORNER + slot] = Some(Tie {
                        object: guide,
                        part: None,
                        place: Place::Start,
                        at: start,
                    });
                    made += 1;
                }
            }
            self.set_ties(id, ties);
        }
        made
    }

    /// Clears the ties to objects that are gone, so no object keeps a tie to nothing.
    pub(crate) fn clear_ties_to(&mut self, gone: &std::collections::BTreeSet<u64>) {
        for object in &mut self.state.objects {
            if object
                .ties
                .iter()
                .flatten()
                .any(|tie| gone.contains(&tie.object))
            {
                let object = std::sync::Arc::make_mut(object);
                for slot in &mut object.ties {
                    if matches!(slot, Some(tie) if gone.contains(&tie.object)) {
                        *slot = None;
                    }
                }
            }
        }
    }

    /// Every guide with its start and end as they are now.
    fn guide_lines(&self) -> Vec<(u64, Point, Point)> {
        self.state
            .objects
            .iter()
            .filter_map(|object| {
                let (start, end) = self.guide_line(object.id)?;
                Some((object.id, start, end))
            })
            .collect()
    }

    /// Where a guide's start and end are now, if the object is a guide.
    fn guide_line(&self, guide: u64) -> Option<(Point, Point)> {
        if !self
            .state
            .object(guide)?
            .user_text
            .contains_key(GUIDE_LABEL_KEY)
        {
            return None;
        }
        Some((
            self.guide_end(guide, Place::Start)?,
            self.guide_end(guide, Place::End)?,
        ))
    }

    /// Where a guide's start or end is now.
    fn guide_end(&self, guide: u64, place: Place) -> Option<Point> {
        self.tie_point(&Tie {
            object: guide,
            part: None,
            place,
            at: [0.0; 3],
        })
    }

    /// The follow for a whole move of `moved` by `by`: each enabled guide among them moves the
    /// corners tied to it, by the part of `by` square to it, and each such tie remembers where the
    /// guide's start now is. Called by `translate` once the moved objects are in place.
    pub(crate) fn follow_guides(&mut self, moved: &[u64], by: Point) {
        let guides: Vec<u64> = moved
            .iter()
            .copied()
            .filter(|&id| self.guide_enabled(id))
            .collect();
        if guides.is_empty() {
            return;
        }
        let followers: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| {
                !moved.contains(&object.id)
                    && object
                        .ties
                        .iter()
                        .flatten()
                        .any(|tie| guides.contains(&tie.object))
            })
            .map(|object| object.id)
            .collect();
        for id in followers {
            self.follow_object(id, &guides, by);
        }
        self.refresh_history();
    }

    /// Moves one object's tied corners for the guides that moved, and writes its ties back.
    fn follow_object(&mut self, id: u64, guides: &[u64], by: Point) {
        let Some(mut object) = self.opo_object(id).cloned() else {
            return;
        };
        let Some(key) = corner_input(&object) else {
            return;
        };
        let mut ties = self.ties_of(id);
        let Some(corners) = object.inputs.get_mut(key) else {
            return;
        };
        for (slot_index, slot) in ties.iter_mut().enumerate() {
            let Some(tie) = slot.as_mut() else {
                continue;
            };
            if !guides.contains(&tie.object) {
                continue;
            }
            let (Some(start), Some(end)) = (
                self.guide_end(tie.object, Place::Start),
                self.guide_end(tie.object, Place::End),
            ) else {
                continue;
            };
            let corner_index = slot_index / TIES_PER_CORNER;
            let (Some(delta), Some(corner)) =
                (square_part(by, start, end), corners.get_mut(corner_index))
            else {
                continue;
            };
            *corner = [
                corner[0] + delta[0],
                corner[1] + delta[1],
                corner[2] + delta[2],
            ];
            tie.at = start;
        }
        self.replace_shape(id, Shape::Opo(object));
        self.set_ties(id, ties);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A guide along x from the origin, labelled as the guide command labels one.
    fn guide_along_x(doc: &mut Document) -> u64 {
        let guide = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::line([0.0; 3], [10000.0, 0.0, 0.0]).expect("a line"),
        ));
        doc.set_user_text(&[guide], GUIDE_LABEL_KEY, "A");
        guide
    }

    /// A wall whose first corner is on the x axis and whose second is off it.
    fn wall_from_origin(doc: &mut Document) -> u64 {
        doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0; 3], [5000.0, 2000.0, 0.0]]),
        )
    }

    fn setup() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let guide = guide_along_x(&mut doc);
        let wall = wall_from_origin(&mut doc);
        assert_eq!(doc.tie_to_guides(&[wall]), 1);
        (doc, guide, wall)
    }

    fn corner(doc: &Document, wall: u64, index: usize) -> Point {
        doc.opo_object(wall).expect("the wall").inputs[PATH][index]
    }

    #[test]
    fn a_guide_off_by_default_moves_nothing_tied_to_it() {
        let (mut doc, guide, wall) = setup();
        assert!(!doc.guide_enabled(guide));
        doc.translate(&[guide], [0.0, 1000.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), [0.0; 3]);
    }

    #[test]
    fn a_whole_move_square_to_an_enabled_guide_moves_the_tied_corner_only() {
        let (mut doc, guide, wall) = setup();
        doc.set_guide_enabled(guide, true);
        doc.translate(&[guide], [0.0, 1000.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), [0.0, 1000.0, 0.0]);
        assert_eq!(corner(&doc, wall, 1), [5000.0, 2000.0, 0.0]);
    }

    #[test]
    fn sliding_a_guide_along_itself_moves_nothing() {
        let (mut doc, guide, wall) = setup();
        doc.set_guide_enabled(guide, true);
        doc.translate(&[guide], [3000.0, 0.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), [0.0; 3]);
    }

    #[test]
    fn a_corner_at_the_crossing_of_two_guides_follows_each_by_its_own_square_part() {
        let mut doc = Document::default();
        let a = guide_along_x(&mut doc);
        let b = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::line([0.0; 3], [0.0, 10000.0, 0.0]).expect("a line"),
        ));
        doc.set_user_text(&[b], GUIDE_LABEL_KEY, "B");
        let wall = wall_from_origin(&mut doc);
        assert_eq!(doc.tie_to_guides(&[wall]), 2);
        doc.set_guide_enabled(a, true);
        doc.set_guide_enabled(b, true);
        doc.translate(&[a], [0.0, 1000.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), [0.0, 1000.0, 0.0]);
        doc.translate(&[b], [1000.0, 0.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), [1000.0, 1000.0, 0.0]);
    }

    #[test]
    fn a_wall_moved_by_hand_lets_go_of_its_ties() {
        let (mut doc, guide, wall) = setup();
        doc.set_guide_enabled(guide, true);
        doc.translate(&[wall], [0.0, 500.0, 0.0]);
        assert!(doc.ties_of(wall).iter().all(Option::is_none));
        let hand = corner(&doc, wall, 0);
        doc.translate(&[guide], [0.0, 1000.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), hand);
    }

    #[test]
    fn a_slab_corner_on_a_guide_follows_it_too() {
        let mut doc = Document::default();
        let guide = guide_along_x(&mut doc);
        let slab = doc.add_opo(OpoObject::new("IfcSlab").with_input(
            BOUNDARY,
            vec![[0.0; 3], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
        ));
        assert_eq!(doc.tie_to_guides(&[slab]), 2);
        doc.set_guide_enabled(guide, true);
        doc.translate(&[guide], [0.0, 500.0, 0.0]);
        let outline = &doc.opo_object(slab).expect("the slab").inputs[BOUNDARY];
        assert_eq!(outline[0], [0.0, 500.0, 0.0]);
        assert_eq!(outline[1], [4000.0, 500.0, 0.0]);
        assert_eq!(outline[2], [4000.0, 3000.0, 0.0]);
    }

    #[test]
    fn deleting_a_guide_clears_the_ties_to_it() {
        let (mut doc, guide, wall) = setup();
        doc.remove(&[guide]);
        assert!(doc.ties_of(wall).iter().all(Option::is_none));
    }

    #[test]
    fn a_copy_holds_a_tie_only_where_its_corner_lies_on_a_guide() {
        let (mut doc, _guide, wall) = setup();
        let away = doc.copy(&[wall], [0.0, 5000.0, 0.0]);
        assert!(doc.ties_of(away[0]).iter().all(Option::is_none));
        let on = doc.copy(&[wall], [1000.0, 0.0, 0.0]);
        assert!(doc.ties_of(on[0])[0].is_some());
    }
}
