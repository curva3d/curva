//! Guides that move what is tied to them. A guide with Enabled on moves the corners of walls tied
//! to it, by the part of its move that is square to it: sliding a guide along itself moves nothing.
//! Only a whole move of a guide does this; dragging one of its ends only changes its line, so
//! nothing tied moves then. A wall's corner ties to one guide, and a corner moved by hand lets go.

use crate::opo::PATH;
use crate::tie::{Place, Tie};
use crate::{Document, Shape};
use curva_kernel::Point;

/// The user text key a guide keeps its Enabled setting under; present when it is on.
pub const ENABLED_KEY: &str = ".curva.va.guide.enabled";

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

    /// Ties the listed corners of a wall to a guide, replacing the wall's ties. The corners are
    /// numbered as the wall's path lists them. False when the wall has no path or the guide is no
    /// line.
    pub fn tie_wall_corners(&mut self, wall: u64, guide: u64, corners: &[usize]) -> bool {
        let Some(start) = self.guide_end(guide, Place::Start) else {
            return false;
        };
        let Some(count) = self
            .opo_object(wall)
            .and_then(|object| object.inputs.get(PATH))
            .map(Vec::len)
        else {
            return false;
        };
        let ties = (0..count)
            .map(|index| {
                corners.contains(&index).then_some(Tie {
                    object: guide,
                    part: None,
                    place: Place::Start,
                    at: start,
                })
            })
            .collect();
        self.set_ties(wall, ties);
        true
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
    /// corners tied to it, by the part of `by` square to it, and each such corner remembers where
    /// the guide's start now is. Called by `translate` once the moved objects are in place.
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
        for wall in followers {
            self.follow_wall(wall, &guides, by);
        }
        self.refresh_history();
    }

    /// Moves one wall's tied corners for the guides that moved, and writes its ties back.
    fn follow_wall(&mut self, wall: u64, guides: &[u64], by: Point) {
        let Some(mut object) = self.opo_object(wall).cloned() else {
            return;
        };
        let mut ties = self.ties_of(wall);
        let Some(path) = object.inputs.get_mut(PATH) else {
            return;
        };
        for (index, slot) in ties.iter_mut().enumerate() {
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
            let (Some(delta), Some(corner)) = (square_part(by, start, end), path.get_mut(index))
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
        self.replace_shape(wall, Shape::Opo(object));
        self.set_ties(wall, ties);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::OpoObject;

    /// A guide along x from the origin, and a wall with two corners on the x axis, both tied to it.
    fn setup() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let guide = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::line([0.0; 3], [10000.0, 0.0, 0.0]).expect("a line"),
        ));
        let wall = doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0; 3], [5000.0, 0.0, 0.0]]),
        );
        assert!(doc.tie_wall_corners(wall, guide, &[0]));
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
        assert_eq!(corner(&doc, wall, 1), [5000.0, 0.0, 0.0]);
    }

    #[test]
    fn sliding_a_guide_along_itself_moves_nothing() {
        let (mut doc, guide, wall) = setup();
        doc.set_guide_enabled(guide, true);
        doc.translate(&[guide], [3000.0, 0.0, 0.0]);
        assert_eq!(corner(&doc, wall, 0), [0.0; 3]);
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
}
