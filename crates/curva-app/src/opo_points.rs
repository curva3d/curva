//! Dragging the points of a selected OPO object that shows them (F10). Each point is one of the
//! object's inputs' points, in the order `points_of` lists them.
//!
//! A drag moves the point across the plan, by the pointer's movement, or to a snap point when the
//! snap is on; the point keeps its height. Release moves the input and rebuilds the object as one
//! undo step, and Escape leaves it where it was. A wall's path moves as the wall's corner does:
//! the walls joined at that corner move with it. A wall's points are left to its corner grips,
//! which are the same points, so a wall is not painted twice.

use crate::wall_edit::move_corner_in_doc;
use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The side of a point's square, in pixels.
const GRIP: f32 = 9.0;

/// A point being dragged: the object, the point's place in the object's grips, where it began and
/// where it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PointDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) grip: usize,
    pub(crate) start: Point,
    pub(crate) now: Point,
}

/// The input's key and the index in it of the `grip`th point of an object, in the order its
/// points are shown. None for a point the object does not have.
pub(crate) fn point_slot(doc: &Document, id: u64, grip: usize) -> Option<(String, usize)> {
    let object = doc.opo_object(id)?;
    let mut before = 0;
    for (key, points) in &object.inputs {
        if grip < before + points.len() {
            return Some((key.clone(), grip - before));
        }
        before += points.len();
    }
    None
}

/// Moves a point of an OPO object to `to`, as one undo step. A wall's path moves the corner and
/// the walls joined at it. False when the point is not there.
pub(crate) fn move_opo_point(doc: &mut Document, id: u64, grip: usize, to: Point) -> bool {
    let Some((key, index)) = point_slot(doc, id, grip) else {
        return false;
    };
    let Some(from) = doc
        .opo_object(id)
        .and_then(|o| o.inputs.get(&key))
        .and_then(|points| points.get(index))
        .copied()
    else {
        return false;
    };
    let is_wall = doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE);
    if is_wall && key == PATH {
        return move_corner_in_doc(doc, from, to) > 0;
    }
    doc.edit_opo(id, |o| {
        if let Some(points) = o.inputs.get_mut(&key) {
            points[index] = to;
        }
    });
    true
}

/// The plan movement, in millimetres, that moves a screen offset on a point at `at`, given the
/// screen vectors of 1000 mm along x and along y. None when the two directions are parallel on
/// screen (a view from the side).
pub(crate) fn plan_offset(
    offset: egui::Vec2,
    along_x: egui::Vec2,
    along_y: egui::Vec2,
) -> Option<[f64; 2]> {
    let det = f64::from(along_x.x * along_y.y - along_x.y * along_y.x);
    if det.abs() < 1e-9 {
        return None;
    }
    let (ox, oy) = (f64::from(offset.x), f64::from(offset.y));
    let a = (ox * f64::from(along_y.y) - oy * f64::from(along_y.x)) / det;
    let b = (f64::from(along_x.x) * oy - f64::from(along_x.y) * ox) / det;
    Some([1000.0 * a, 1000.0 * b])
}

impl Curva {
    /// Draws the points of the selected OPO objects that show them, and runs the drag of one.
    /// A wall is left to its corner grips.
    pub(crate) fn paint_opo_points(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        // Escape ends a drag and leaves the point where it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.point_drag = None;
        }
        let shown: Vec<(usize, u64, Point)> = self
            .doc
            .shown_grips()
            .into_iter()
            .filter(|((id, _), _)| selected.contains(id))
            .filter(|((id, _), _)| {
                self.doc
                    .opo_object(*id)
                    .is_some_and(|o| o.opo_type != WALL_TYPE)
            })
            .map(|((id, grip), at)| (grip, id, at))
            .collect();
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let painter = ui.painter_at(rect);
        for (grip, id, at) in shown {
            let drag = self
                .frames
                .point_drag
                .filter(|d| d.pane == pane && d.object == id && d.grip == grip);
            let here = drag.map_or(at, |d| d.now);
            let (Some(p), Some(x), Some(y)) = (
                screen(here),
                screen([here[0] + 1000.0, here[1], here[2]]),
                screen([here[0], here[1] + 1000.0, here[2]]),
            ) else {
                continue;
            };
            let square = egui::Rect::from_center_size(p, egui::Vec2::splat(GRIP));
            painter.rect_filled(square, 0.0, theme::ACCENT);
            let key = ui.scope_id().with(("opo point", id, grip));
            let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
            if response.drag_started() {
                self.frames.point_drag = Some(PointDrag {
                    pane,
                    object: id,
                    grip,
                    start: at,
                    now: at,
                });
            }
            if response.dragged()
                && let Some(mut current) = self.frames.point_drag
                && current.pane == pane
                && current.object == id
                && current.grip == grip
            {
                let (ex, ey) = (x - p, y - p);
                if let Some(mm) = plan_offset(response.drag_delta(), ex, ey) {
                    current.now = [
                        current.now[0] + mm[0],
                        current.now[1] + mm[1],
                        current.now[2],
                    ];
                }
                // A pointer on a snap point takes its place, as the slide does.
                let snapping = !ui.input(|i| i.modifiers.alt);
                if let Some(cursor) = ui.input(|i| i.pointer.interact_pos()).filter(|_| snapping) {
                    let local = [
                        f64::from(cursor.x - rect.min.x),
                        f64::from(cursor.y - rect.min.y),
                    ];
                    if let Some(hit) = self.outlines.snap(camera, local, size, &self.snaps, None) {
                        current.now = [hit.point[0], hit.point[1], current.now[2]];
                    }
                }
                self.frames.point_drag = Some(current);
            }
            if response.drag_stopped()
                && let Some(done) = self.frames.point_drag.take()
                && done.pane == pane
                && done.object == id
                && done.grip == grip
                && (done.now[0] - done.start[0]).hypot(done.now[1] - done.start[1]) > 1e-9
            {
                move_opo_point(&mut self.doc, id, grip, done.now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    fn wall(doc: &mut Document, path: Vec<Point>) -> u64 {
        let mut wall = OpoObject::new(WALL_TYPE);
        wall.inputs.insert(PATH.to_owned(), path);
        doc.add_opo(wall)
    }

    #[test]
    fn the_points_of_several_inputs_are_numbered_in_order() {
        let mut doc = Document::default();
        let mut object = OpoObject::new("IfcSlab");
        object
            .inputs
            .insert("a".to_owned(), vec![[0.0; 3], [1.0, 0.0, 0.0]]);
        object.inputs.insert("b".to_owned(), vec![[2.0, 0.0, 0.0]]);
        let id = doc.add_opo(object);
        assert_eq!(point_slot(&doc, id, 0), Some(("a".to_owned(), 0)));
        assert_eq!(point_slot(&doc, id, 1), Some(("a".to_owned(), 1)));
        assert_eq!(point_slot(&doc, id, 2), Some(("b".to_owned(), 0)));
        assert_eq!(point_slot(&doc, id, 3), None);
    }

    #[test]
    fn a_point_moves_in_plan_by_the_pointers_movement() {
        // 100 px per metre along each axis: 50 px right and 25 px down is 500 mm and -250 mm.
        let moved = plan_offset(
            egui::vec2(50.0, -25.0),
            egui::vec2(100.0, 0.0),
            egui::vec2(0.0, 100.0),
        )
        .expect("two directions");
        assert!((moved[0] - 500.0).abs() < 1e-9);
        assert!((moved[1] + 250.0).abs() < 1e-9);
        assert_eq!(
            plan_offset(
                egui::vec2(1.0, 1.0),
                egui::vec2(1.0, 0.0),
                egui::vec2(2.0, 0.0)
            ),
            None,
            "a side view has no plan to move in"
        );
    }

    #[test]
    fn moving_a_point_of_an_object_is_one_undo_step() {
        let mut doc = Document::default();
        let mut object = OpoObject::new("IfcBeam");
        object
            .inputs
            .insert(PATH.to_owned(), vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        let id = doc.add_opo(object);
        assert!(move_opo_point(&mut doc, id, 1, [5000.0, 800.0, 0.0]));
        let path = |doc: &Document| doc.opo_object(id).and_then(|o| o.inputs.get(PATH)).cloned();
        assert_eq!(path(&doc).expect("a path")[1], [5000.0, 800.0, 0.0]);
        assert!(doc.undo());
        assert_eq!(path(&doc).expect("a path")[1], [5000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_wall_corner_moves_the_walls_joined_at_it() {
        let mut doc = Document::default();
        let first = wall(&mut doc, vec![[0.0; 3], [6000.0, 0.0, 0.0]]);
        let second = wall(&mut doc, vec![[6000.0, 0.0, 0.0], [6000.0, 4000.0, 0.0]]);
        assert!(move_opo_point(&mut doc, first, 1, [6000.0, 500.0, 0.0]));
        let start = |id: u64| {
            doc.opo_object(id)
                .and_then(|o| o.inputs.get(PATH))
                .and_then(|p| p.first())
                .copied()
        };
        assert_eq!(
            start(second),
            Some([6000.0, 500.0, 0.0]),
            "the joined wall follows"
        );
    }
}
