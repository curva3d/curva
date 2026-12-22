//! The handles of the one selected wall, in the view.
//!
//! A height grip sits at the top of the wall. Dragging it shows the new top as an outline and
//! its height as a number, live; the solid wall is rebuilt on release, as one undo step. Escape
//! ends the drag and leaves the wall as it was. A wall whose top is tied to a level has no height
//! grip, because the level sets its height.
//!
//! A flip arrow sits beside the wall. A click reverses the wall's path, which lays the build-up
//! the other way across the drawn line, as one undo step.

use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::opo::PATH;
use curva_kernel::Point;
use serde_json::json;

/// The side of a grip, in pixels.
const GRIP: f32 = 9.0;
/// How far beside the wall the flip arrow sits, in the model's unit (millimetres).
const FLIP_OFFSET: f64 = 400.0;
/// The height is rounded to this step, in millimetres, as the drag goes.
const HEIGHT_STEP: f64 = 10.0;

/// A height grip being dragged: the wall, the height it began at and the height now.
#[derive(Clone, Copy)]
pub(crate) struct HeightDrag {
    pub(crate) pane: usize,
    pub(crate) wall: u64,
    pub(crate) start_mm: f64,
    pub(crate) now_mm: f64,
    /// The pointer's total movement on screen since the drag began.
    pub(crate) offset: egui::Vec2,
}

impl Curva {
    /// Draws the height grip and the flip arrow of the one selected wall, and runs their drags and
    /// clicks. Nothing is drawn for no selection, several objects or an object that is not a wall.
    pub(crate) fn paint_wall_handles(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.height_drag = None;
            return;
        };
        let wall_id = *only;
        let Some(wall) = self.doc.opo_object(wall_id) else {
            return;
        };
        if wall.opo_type != WALL_TYPE {
            return;
        }
        let tied_to_level = wall.level.is_some();
        let stored_mm = wall
            .values
            .get("unconnected_height")
            .and_then(serde_json::Value::as_f64)
            .map_or(3000.0, |metres| metres * 1000.0);
        let ends = crate::wall_edit::corners(&self.doc, wall_id);
        let [a, b] = ends.as_slice() else {
            return;
        };
        let geom = WallGeom::new(*a, *b);
        let view = WallView {
            pane,
            wall: wall_id,
            rect,
            size,
        };

        // Escape ends a height drag and leaves the wall as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.height_drag = None;
        }
        let drag = self
            .frames
            .height_drag
            .filter(|d| d.pane == pane && d.wall == wall_id);
        let shown_mm = drag.map_or(stored_mm, |d| d.now_mm);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        // A wall too small on screen shows neither its dimensions nor its handles.
        if let (Some(p), Some(q)) = (screen(geom.a), screen(geom.b))
            && !crate::dimension_layout::shows_handles(p.distance(q))
        {
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        // The flip arrow sits beside the wall, on the side its normal points to.
        let flip_at = (geom.len > f64::EPSILON).then(|| {
            let normal = [-geom.dy / geom.len, geom.dx / geom.len];
            let beside = [
                geom.mid[0] + normal[0] * FLIP_OFFSET,
                geom.mid[1] + normal[1] * FLIP_OFFSET,
                geom.base_z,
            ];
            screen(beside)
        });
        // While the height is dragged: the new top, as an outline.
        if drag.is_some() {
            self.paint_height_outline(&painter, view, &geom, shown_mm);
        }
        if !tied_to_level && geom.len > f64::EPSILON {
            self.paint_height_grip(ui, &painter, view, &geom, stored_mm);
        }
        if let Some(Some(at)) = flip_at {
            self.paint_flip_arrow(ui, &painter, wall_id, at);
        }
    }

    /// The height grip at the top of the wall: a drag sets the height, a pointer on a snap point
    /// takes its height, and release commits the height as one undo step.
    fn paint_height_grip(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        view: WallView,
        geom: &WallGeom,
        stored_mm: f64,
    ) {
        let WallView {
            pane,
            wall: wall_id,
            rect,
            size,
        } = view;
        let drag = self
            .frames
            .height_drag
            .filter(|d| d.pane == pane && d.wall == wall_id);
        let shown_mm = drag.map_or(stored_mm, |d| d.now_mm);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let top = [geom.mid[0], geom.mid[1], geom.base_z + shown_mm];
        let above = [geom.mid[0], geom.mid[1], geom.base_z + shown_mm + 1000.0];
        let (Some(centre), Some(up)) = (screen(top), screen(above)) else {
            return;
        };
        // Screen movement for 1000 mm of height, so a pointer's movement can be read as height.
        let per_metre = up - centre;
        let square = egui::Rect::from_center_size(centre, egui::Vec2::splat(GRIP));
        grips::handle_square(painter, centre, GRIP);
        let id = ui.scope_id().with(("wall height grip", wall_id));
        let response = ui.interact(square, id, egui::Sense::drag());
        if response.drag_started() {
            self.frames.height_drag = Some(HeightDrag {
                pane,
                wall: wall_id,
                start_mm: stored_mm,
                now_mm: stored_mm,
                offset: egui::Vec2::ZERO,
            });
        }
        if response.dragged()
            && let Some(mut current) = self.frames.height_drag
            && current.pane == pane
            && current.wall == wall_id
        {
            current.offset += response.drag_delta();
            let along = per_metre.length_sq();
            if along > f32::EPSILON {
                let mm = current.start_mm
                    + 1000.0 * f64::from(current.offset.dot(per_metre)) / f64::from(along);
                current.now_mm = ((mm / HEIGHT_STEP).round() * HEIGHT_STEP).max(HEIGHT_STEP);
            }
            if let Some(above) = self.snapped_height(ui, view, geom) {
                current.now_mm = above;
            }
            self.frames.height_drag = Some(current);
        }
        if response.drag_stopped() {
            self.commit_height(pane, wall_id);
        }
        if drag.is_some() {
            let label = format!("Height {shown_mm:.0} mm");
            grips::dimension_text(
                painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &label,
                &grips::dimension_font(),
                grips::dimension_colour(ui),
            );
        }
    }

    /// The height a pointer on a snap point takes, as the scene's own snap does. Alt turns snapping
    /// off, and the wall's own ends are not snapped to, or its old top would hold it in place.
    fn snapped_height(&self, ui: &egui::Ui, view: WallView, geom: &WallGeom) -> Option<f64> {
        if ui.input(|i| i.modifiers.alt) {
            return None;
        }
        let cursor = ui.input(|i| i.pointer.interact_pos())?;
        let local = [
            f64::from(cursor.x - view.rect.min.x),
            f64::from(cursor.y - view.rect.min.y),
        ];
        let camera = &self.panes[view.pane].camera;
        let hit = self
            .outlines
            .snap(camera, local, view.size, &self.snaps, None)?;
        let on_own_end = [geom.a, geom.b]
            .iter()
            .any(|own| (hit.point[0] - own[0]).hypot(hit.point[1] - own[1]) < 1.0);
        let above = hit.point[2] - geom.base_z;
        (!on_own_end && above > HEIGHT_STEP / 2.0).then_some(above)
    }

    /// Commits a finished height drag of this wall, when the height changed.
    fn commit_height(&mut self, pane: usize, wall_id: u64) {
        let Some(done) = self.frames.height_drag.take() else {
            return;
        };
        if done.pane != pane
            || done.wall != wall_id
            || (done.now_mm - done.start_mm).abs() <= f64::EPSILON
        {
            return;
        }
        let metres = done.now_mm / 1000.0;
        self.doc.edit_opo(wall_id, |wall| {
            wall.values
                .insert("unconnected_height".to_owned(), json!(metres));
        });
    }

    /// The new top of a wall whose height is dragged, drawn as an outline.
    fn paint_height_outline(
        &self,
        painter: &egui::Painter,
        view: WallView,
        geom: &WallGeom,
        shown_mm: f64,
    ) {
        let camera = &self.panes[view.pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, view.size)
                .map(|p| view.rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let top_a = screen([geom.a[0], geom.a[1], geom.base_z + shown_mm]);
        let top_b = screen([geom.b[0], geom.b[1], geom.base_z + shown_mm]);
        if let (Some(p), Some(q)) = (top_a, top_b) {
            grips::handle_outline(painter, p, q);
        }
    }

    /// The flip arrow: a click flips the wall's layers.
    fn paint_flip_arrow(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        wall_id: u64,
        at: egui::Pos2,
    ) {
        let id = ui.scope_id().with(("wall flip", wall_id));
        let area = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP * 1.8));
        let response = ui.interact(area, id, egui::Sense::click());
        grips::handle_ring(painter, at, GRIP * 0.8);
        if response.clicked() {
            flip_wall(&mut self.doc, wall_id);
        }
    }
}

/// A wall's plan: its ends, the base height, the middle of its base line, and its length.
#[derive(Clone, Copy)]
struct WallGeom {
    a: Point,
    b: Point,
    base_z: f64,
    mid: Point,
    len: f64,
    dx: f64,
    dy: f64,
}

impl WallGeom {
    fn new(a: Point, b: Point) -> Self {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        Self {
            a,
            b,
            base_z: a[2],
            mid: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]],
            len: dx.hypot(dy),
            dx,
            dy,
        }
    }
}

/// The view a wall's handles are drawn in: its pane, its rect and the pane's size.
#[derive(Clone, Copy)]
struct WallView {
    pane: usize,
    wall: u64,
    rect: egui::Rect,
    size: [f64; 2],
}

impl Curva {
    /// The style row of a selected wall in Properties: the document's wall styles, from the same
    /// records slabs use. Choosing one gives the wall that style's layers, as one undo step. Only
    /// this wall changes; the style itself is not edited.
    pub(crate) fn wall_style_row(&mut self, ui: &mut egui::Ui, wall: u64) {
        let styles: Vec<(String, Vec<curva_document::ObjectLayer>)> = self
            .doc
            .object_styles()
            .iter()
            .filter(|style| style.kind == "wall")
            .map(|style| (style.name.clone(), style.layers.clone()))
            .collect();
        if styles.is_empty() {
            return;
        }
        let current = self
            .doc
            .opo_object(wall)
            .and_then(|o| o.style.as_ref())
            .map(|style| style.name.as_str())
            .unwrap_or("Choose")
            .to_owned();
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.label("Style");
            crate::ui_kit::dropdown(ui, ("wall style row", wall), current.as_str(), |ui| {
                for (name, layers) in &styles {
                    if crate::ui_kit::choice(ui, *name == current, name.as_str()).clicked() {
                        picked = Some((name.clone(), layers.clone()));
                    }
                }
            });
        });
        if let Some((name, layers)) = picked {
            let layers: Vec<serde_json::Value> = layers
                .iter()
                .map(|layer| {
                    let mut map = serde_json::Map::new();
                    map.insert("thickness".to_owned(), json!(layer.thickness));
                    map.insert("function".to_owned(), json!(layer.function));
                    map.insert("core".to_owned(), json!(layer.core));
                    if let Some(material) = &layer.material {
                        map.insert("material".to_owned(), json!(material));
                    }
                    serde_json::Value::Object(map)
                })
                .collect();
            self.doc.edit_opo(wall, |w| {
                w.values
                    .insert("layers".to_owned(), serde_json::Value::Array(layers));
                w.style = Some(curva_document::opo::StyleRef { name, size: None });
            });
        }
    }
}

/// Flips a wall as one undo step. Its path is reversed, so the build-up lies the other way across
/// the drawn line. Each door or window in it keeps its place in the building: its distance along
/// the wall becomes the wall's length less the old one, and its hinge and swing turn with the
/// path. A wall aligned to one face or core keeps its footprint, so its alignment mirrors too.
pub(crate) fn flip_wall(doc: &mut Document, wall: u64) {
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
            .and_then(curva_architecture::walls::Alignment::from_opo)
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
fn mirror_alignment(
    alignment: curva_architecture::walls::Alignment,
) -> curva_architecture::walls::Alignment {
    use curva_architecture::walls::Alignment;
    match alignment {
        Alignment::LeftFace => Alignment::RightFace,
        Alignment::RightFace => Alignment::LeftFace,
        Alignment::LeftCore => Alignment::RightCore,
        Alignment::RightCore => Alignment::LeftCore,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::Alignment;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject};

    /// The point a distance along a path's polyline is at.
    fn along(path: &[Point], distance: f64) -> Point {
        let mut left = distance;
        for pair in path.windows(2) {
            let len = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
            if left <= len {
                let t = left / len;
                return [
                    pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                    pair[0][1] + (pair[1][1] - pair[0][1]) * t,
                    pair[0][2] + (pair[1][2] - pair[0][2]) * t,
                ];
            }
            left -= len;
        }
        *path.last().expect("a path")
    }

    /// A 5 m wall along +X with a door 1 m from its start and a window 3 m from its start, the
    /// wall's build-up on its left face.
    fn wall_with_door_and_window(doc: &mut Document) -> (u64, u64, u64) {
        let mut wall =
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        wall.values
            .insert("location_line".to_owned(), json!("finish_left"));
        let wall = doc.add_opo(wall);
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 3000.0)));
        (wall, door, window)
    }

    /// Whether two points are the same to within a micrometre.
    fn near(a: Point, b: Point) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3)
    }

    fn path_of(doc: &Document, wall: u64) -> Vec<Point> {
        doc.opo_object(wall).expect("a wall").inputs[PATH].clone()
    }

    fn distance_of(doc: &Document, id: u64) -> f64 {
        doc.opo_object(id)
            .expect("an opening")
            .host
            .as_ref()
            .expect("hosted")
            .distance
    }

    #[test]
    fn a_flip_keeps_doors_and_windows_where_they_are_and_the_footprint_too() {
        let mut doc = Document::default();
        let (wall, door, window) = wall_with_door_and_window(&mut doc);
        let path_before = path_of(&doc, wall);
        let door_at = along(&path_before, distance_of(&doc, door));
        let window_at = along(&path_before, distance_of(&doc, window));

        flip_wall(&mut doc, wall);

        let path_after = path_of(&doc, wall);
        assert_eq!(
            path_after.first(),
            path_before.last(),
            "the path is reversed"
        );
        assert!(
            near(along(&path_after, distance_of(&doc, door)), door_at),
            "the door stays"
        );
        assert!(
            near(along(&path_after, distance_of(&doc, window)), window_at),
            "the window stays"
        );
        // The build-up's left face is now on the right of the reversed path, so the footprint stays.
        let alignment = doc.opo_object(wall).expect("a wall").values["location_line"]
            .as_str()
            .and_then(Alignment::from_opo);
        assert_eq!(alignment, Some(Alignment::RightFace));
    }

    #[test]
    fn two_flips_give_back_the_original_values() {
        let mut doc = Document::default();
        let (wall, door, window) = wall_with_door_and_window(&mut doc);
        let path_original = path_of(&doc, wall);
        flip_wall(&mut doc, wall);
        flip_wall(&mut doc, wall);
        assert_eq!(path_of(&doc, wall), path_original);
        assert!((distance_of(&doc, door) - 1000.0).abs() < 1e-9);
        assert!((distance_of(&doc, window) - 3000.0).abs() < 1e-9);
        let hinge = doc
            .opo_object(door)
            .expect("a door")
            .host
            .as_ref()
            .expect("hosted");
        assert!(!hinge.hinge_flipped && !hinge.swing_flipped);
    }

    #[test]
    fn one_undo_restores_the_wall_and_its_openings() {
        let mut doc = Document::default();
        let (wall, door, _) = wall_with_door_and_window(&mut doc);
        let path_before = path_of(&doc, wall);
        flip_wall(&mut doc, wall);
        assert!(doc.undo());
        assert_eq!(path_of(&doc, wall), path_before);
        assert!((distance_of(&doc, door) - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn a_face_mirrors_and_the_centres_stay() {
        assert_eq!(mirror_alignment(Alignment::LeftFace), Alignment::RightFace);
        assert_eq!(mirror_alignment(Alignment::RightCore), Alignment::LeftCore);
        assert_eq!(mirror_alignment(Alignment::Centre), Alignment::Centre);
        assert_eq!(
            mirror_alignment(Alignment::CoreCentre),
            Alignment::CoreCentre
        );
    }
}
