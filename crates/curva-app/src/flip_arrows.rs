//! The flip arrows of a hosted object (a door or a window): one arrow for the hinge side, at the
//! opening's left edge along the wall, and one for the swing side, across the wall at its middle.
//! Each arrow sits 24 px clear of the object, and a click flips that side as one undo step.

use crate::object_handles::Canvas;
use crate::*;
use curva_document::Document;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

/// The point a distance along a path, in its own units: the centre of an opening is its distance,
/// so this is where the opening sits. None past the path's end.
pub(crate) fn point_at_distance(path: &[Point], distance: f64) -> Option<Point> {
    let mut left = distance;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2]);
        if len > 0.0 && left <= len {
            let t = left / len;
            return Some([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
        left -= len;
    }
    None
}

/// The arrow's length on screen, in points.
const ARROW_PX: f32 = 18.0;
/// How far an arrow sits clear of its object, in points.
const CLEAR_PX: f32 = 24.0;

/// One flip: its name, where its arrow starts in plan with the direction it points, and the object
/// it becomes flipped.
#[derive(Clone, Copy)]
pub(crate) struct FlipArrow {
    pub(crate) name: &'static str,
    pub(crate) place: fn(&Document, &OpoObject) -> Option<(Point, [f64; 2])>,
    pub(crate) flip: fn(&OpoObject) -> OpoObject,
}

pub(crate) const HINGE_FLIP: FlipArrow = FlipArrow {
    name: "hinge flip",
    place: hinge_place,
    flip: flip_hinge,
};

pub(crate) const SWING_FLIP: FlipArrow = FlipArrow {
    name: "swing flip",
    place: swing_place,
    flip: flip_swing,
};

/// The flips a kind has: a hosted opening (a door or a window) has the hinge and the swing; any other
/// kind has none.
pub(crate) fn flips_of(hosted: bool) -> &'static [FlipArrow] {
    if hosted {
        &[HINGE_FLIP, SWING_FLIP]
    } else {
        &[]
    }
}

/// The wall's direction at a distance along its path, as a unit vector in plan.
fn along_wall(path: &[Point], distance: f64) -> Option<[f64; 2]> {
    let mut walked = 0.0;
    for pair in path.windows(2) {
        let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let len = dx.hypot(dy);
        if distance <= walked + len {
            let len = len.max(1e-12);
            return Some([dx / len, dy / len]);
        }
        walked += len;
    }
    None
}

/// The host wall's path and the opening's host record, if the object is hosted.
fn hosted_path<'a>(doc: &'a Document, o: &'a OpoObject) -> Option<(&'a [Point], &'a Host)> {
    let host = o.host.as_ref()?;
    let path = doc.opo_object(host.wall)?.inputs.get(PATH)?;
    Some((path.as_slice(), host))
}

/// The hinge arrow: at the opening's left edge, along the wall. The edge is the centre distance less
/// half the width, in model units.
fn hinge_place(doc: &Document, o: &OpoObject) -> Option<(Point, [f64; 2])> {
    let (path, host) = hosted_path(doc, o)?;
    let unit_mm = doc.state().unit.millimetres();
    let width = o.values.get("width")?.as_f64()? * 1000.0 / unit_mm;
    let edge = host.distance - width / 2.0;
    Some((point_at_distance(path, edge)?, along_wall(path, edge)?))
}

/// The swing arrow: at the opening's middle, across the wall (the wall's left normal).
fn swing_place(doc: &Document, o: &OpoObject) -> Option<(Point, [f64; 2])> {
    let (path, host) = hosted_path(doc, o)?;
    let dir = along_wall(path, host.distance)?;
    Some((point_at_distance(path, host.distance)?, [-dir[1], dir[0]]))
}

fn flip_hinge(o: &OpoObject) -> OpoObject {
    let mut turned = o.clone();
    if let Some(host) = turned.host.as_mut() {
        host.hinge_flipped = !host.hinge_flipped;
    }
    turned
}

fn flip_swing(o: &OpoObject) -> OpoObject {
    let mut turned = o.clone();
    if let Some(host) = turned.host.as_mut() {
        host.swing_flipped = !host.swing_flipped;
    }
    turned
}

impl Curva {
    /// Draws each flip arrow of the selected object, 24 px clear of it, and runs a click on one as its
    /// flip, one undo step.
    pub(crate) fn paint_flip_arrows(
        &mut self,
        ui: &egui::Ui,
        view: Canvas,
        object: u64,
        flips: &[FlipArrow],
    ) {
        let unit_mm = self.doc.state().unit.millimetres();
        let placed: Vec<(FlipArrow, Point, [f64; 2])> = match self.doc.opo_object(object) {
            Some(o) => flips
                .iter()
                .filter_map(|f| (f.place)(&self.doc, o).map(|(at, dir)| (*f, at, dir)))
                .collect(),
            None => return,
        };
        let painter = grips::handle_painter(ui, view.rect);
        let colour = grips::dimension_colour(ui);
        for (flip, at, dir) in placed {
            let far = [
                at[0] + dir[0] * 1000.0 / unit_mm,
                at[1] + dir[1] * 1000.0 / unit_mm,
                at[2],
            ];
            let Some((centre, per_metre)) = self.value_grip_place(view, at, far, None) else {
                continue;
            };
            let length = per_metre.length().max(1e-6);
            let along = per_metre / length;
            let outward = egui::vec2(-along.y, along.x) * CLEAR_PX;
            let origin = centre + outward;
            painter.arrow(origin, along * ARROW_PX, egui::Stroke::new(1.5, colour));
            let hit = egui::Rect::from_center_size(origin, egui::vec2(16.0, 16.0));
            let response = ui.interact(
                hit,
                egui::Id::new(("flip arrow", object, flip.name)),
                egui::Sense::click(),
            );
            if response.clicked() {
                self.doc.edit_opo(object, |o| *o = (flip.flip)(o));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hosted_door() -> OpoObject {
        let mut door = OpoObject::new("door-single-swing");
        door.values.insert("width".to_owned(), json!(0.9));
        door.host = Some(Host {
            wall: 1,
            distance: 1.0,
            hinge_flipped: false,
            swing_flipped: false,
            at: [0.0, 0.0, 0.0],
        });
        door
    }

    /// Flipping the hinge or the swing toggles only its own side, and flipping twice gives back the
    /// same door.
    #[test]
    fn a_hinge_or_swing_flip_toggles_its_side_and_twice_gives_back_the_door() {
        let door = hosted_door();
        let hinge = (HINGE_FLIP.flip)(&door);
        assert!(
            hinge
                .host
                .as_ref()
                .is_some_and(|h| h.hinge_flipped && !h.swing_flipped)
        );
        assert_eq!((HINGE_FLIP.flip)(&hinge).host, door.host);
        let swing = (SWING_FLIP.flip)(&door);
        assert!(
            swing
                .host
                .as_ref()
                .is_some_and(|h| h.swing_flipped && !h.hinge_flipped)
        );
        assert_eq!((SWING_FLIP.flip)(&swing).host, door.host);
    }

    /// The wall's direction is the same unit vector in a metre model and a millimetre model.
    #[test]
    fn the_wall_direction_is_a_unit_vector_in_either_unit() {
        let metres = [[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
        let mm = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(along_wall(&metres, 1.0), Some([1.0, 0.0]));
        assert_eq!(along_wall(&mm, 1000.0), Some([1.0, 0.0]));
        assert_eq!(along_wall(&metres, 9.0), None);
    }

    /// Only a hosted object has flips; any other kind has none.
    #[test]
    fn only_a_hosted_object_has_flips() {
        assert_eq!(flips_of(true).len(), 2);
        assert!(flips_of(false).is_empty());
    }
}
