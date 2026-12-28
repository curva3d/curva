//! The handles of the one selected wall, in the view.
//!
//! A height grip sits at the top of the wall. Dragging it shows the new top as an outline and
//! its height as a number, live; the solid wall is rebuilt on release, as one undo step. Escape
//! ends the drag and leaves the wall as it was. A wall whose top is tied to a level has no height
//! grip, because the level sets its height.
//!
//! A flip arrow sits beside the wall. A click reverses the wall's path, which lays the build-up
//! the other way across the drawn line, as one undo step.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_kernel::Point;
use serde_json::json;

/// The side of a grip, in pixels.
use crate::ui_kit::GRIP_SIDE as GRIP;
/// How far beside the wall the flip arrow sits, in millimetres.
const FLIP_OFFSET: f64 = 400.0;
/// The height is rounded to this step, in millimetres, as the drag goes.
const HEIGHT_STEP: f64 = 10.0;

/// The wall's height grip, dragged: a drag of the wall, as the shared grip keeps it.
pub(crate) type HeightDrag = crate::grip_drag::Drag<()>;

/// A height snapped from a point under the pointer: its height above the base, unless the point is
/// one of the wall's own ends, whose old top would otherwise hold the grip in place, or a point
/// lower than half a step.
fn snapped_height(point: Point, a: Point, b: Point, base_z: f64, unit_mm: f64) -> Option<f64> {
    let on_own_end = [a, b]
        .iter()
        .any(|own| (point[0] - own[0]).hypot(point[1] - own[1]) < 1.0);
    // The point's height is in model units; the grip works in millimetres.
    let above = (point[2] - base_z) * unit_mm;
    // A snap is kept exactly, but never under the grip's smallest height.
    (!on_own_end && above > HEIGHT_STEP / 2.0).then_some(above.max(HEIGHT_STEP))
}

impl Curva {
    /// Escape ends a height or thickness drag and leaves the wall as it was.
    fn end_drags_on_escape(&mut self, ui: &egui::Ui) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.height_drag = None;
            self.frames.thickness_drag = None;
        }
    }

    /// Draws the height grip and the flip arrow of the one selected wall, and runs their drags and
    /// clicks. Nothing is drawn for no selection, several objects or an object that is not a wall.
    /// The height drag running on this wall in this pane, if there is one.
    fn height_drag_on(&self, pane: usize, wall_id: u64) -> Option<HeightDrag> {
        self.frames
            .height_drag
            .as_ref()
            .filter(|d| d.is(pane, wall_id, ()))
            .cloned()
    }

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
            self.frames.thickness_drag = None;
            return;
        };
        let wall_id = *only;
        let Some(spot) = wall_spot(&self.doc, wall_id) else {
            return;
        };
        self.end_drags_on_escape(ui);
        let drag = self.height_drag_on(pane, wall_id);
        let shown_mm = drag.as_ref().map_or(spot.stored_mm, |d| d.now);
        // Millimetres in the model's own units: the wall's points are not in millimetres.
        let unit_mm = self.doc.state().unit.millimetres();

        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        // A wall too small on screen shows neither its dimensions nor its handles.
        if wall_too_small(&screen, spot.a, spot.b) {
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        // While the height is dragged: the new top, as an outline.
        if drag.is_some() {
            outline_top(
                &painter,
                &screen,
                spot.a,
                spot.b,
                spot.base_z + shown_mm / unit_mm,
            );
        }
        // The flip arrow is found now, while the screen mapping is still held.
        let flip_at = flip_point(&spot, unit_mm).and_then(screen);
        // The height grip, at the top of the wall. Not on a wall whose top a level sets.
        let top = [spot.mid[0], spot.mid[1], spot.base_z + shown_mm / unit_mm];
        let above = [top[0], top[1], top[2] + 1000.0 / unit_mm];
        let heights = (!spot.tied && spot.len > f64::EPSILON)
            .then(|| (screen(top), screen(above)))
            .and_then(|(centre, up)| Some((centre?, up?)));
        if let Some((centre, up)) = heights {
            let grip = HeightGrip {
                pane,
                wall: wall_id,
                centre,
                per_metre: up - centre,
                colour,
                stored_mm: spot.stored_mm,
                label: self.text.render(&curva_commands::Message::with(
                    "ui.wall.height",
                    vec![self.doc.length_text(shown_mm / unit_mm)],
                )),
                dragging: drag.is_some(),
            };
            self.paint_height_grip(ui, &painter, rect, size, &spot, &grip);
        }
        self.paint_thickness_grips(ui, rect, size, pane, wall_id, &spot);
        if let Some(at) = flip_at
            && flip_handle(ui, &painter, at, wall_id)
        {
            flip_wall(&mut self.doc, wall_id);
        }
    }

    /// The thickness grips: one on each face at mid-height. A drag moves that face and the other stays
    /// put, and the thickness it ends at is written as one undo step. Nothing for a wall with no core
    /// layer, since no one layer says what changes.
    fn paint_thickness_grips(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        size: [f64; 2],
        pane: usize,
        wall_id: u64,
        wall: &WallSpot,
    ) {
        let Some((left_mm, right_mm, thickness)) = self.thickness_of(wall_id) else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let unit_mm = self.doc.state().unit.millimetres();
        let faces = self.thickness_faces(pane, rect, size, wall, [left_mm, right_mm], unit_mm);
        let colour = grips::dimension_colour(ui);
        for (left, centre, per_metre) in faces {
            let grip = GripSpot {
                name: "wall thickness grip",
                pane,
                object: wall_id,
                key: left,
                drawn: centre,
                per_metre,
                colour,
                signed: false,
                handle: true,
                label: false,
                unit: self.doc.state().unit,
            };
            self.drag_thickness_face(ui, &painter, &grip, thickness);
        }
    }

    /// The thickness and the distance from the wall line to each face, in millimetres, for a wall
    /// with a core layer.
    fn thickness_of(&self, wall_id: u64) -> Option<(f64, f64, f64)> {
        let object = self.doc.opo_object(wall_id)?;
        let layers = object
            .values
            .get("layers")
            .and_then(serde_json::Value::as_array)
            .cloned()?;
        let alignment = object
            .values
            .get("location_line")
            .and_then(serde_json::Value::as_str)
            .and_then(curva_architecture::walls::Alignment::from_opo);
        let (left_mm, right_mm) =
            curva_architecture::wall_thickness::face_distances(alignment, &layers)?;
        Some((
            left_mm,
            right_mm,
            crate::wall_dimensions::thickness_mm(&layers),
        ))
    }

    /// Each face's grip: whether it is the left one, where it stands on screen, and the screen step
    /// that a thickness of 1000 mm more would take it.
    fn thickness_faces(
        &self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        wall: &WallSpot,
        dists: [f64; 2],
        unit_mm: f64,
    ) -> Vec<(bool, egui::Pos2, egui::Vec2)> {
        let len = wall.len;
        if len <= f64::EPSILON {
            return Vec::new();
        }
        let normal = [-wall.dy / len, wall.dx / len];
        let z = wall.base_z + wall.stored_mm / 2.0 / unit_mm;
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        [(true, dists[0]), (false, dists[1])]
            .into_iter()
            .filter_map(|(left, dist)| {
                let side = if left { 1.0 } else { -1.0 };
                let step = |mm: f64| -> Point {
                    [
                        wall.mid[0] + side * normal[0] * mm / unit_mm,
                        wall.mid[1] + side * normal[1] * mm / unit_mm,
                        z,
                    ]
                };
                let centre = screen(step(dist))?;
                let far = screen(step(dist + 1000.0))?;
                Some((left, centre, far - centre))
            })
            .collect()
    }

    /// Runs one face's drag, and writes the thickness it ends at, then shows the value while it moves.
    fn drag_thickness_face(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        grip: &GripSpot<bool>,
        thickness: f64,
    ) {
        let clamp = |mm: f64| mm.max(1.0);
        if let Some(now) = grip_drag::run_grip(
            ui,
            painter,
            &mut self.frames.thickness_drag,
            grip,
            thickness,
            &clamp,
            None,
        ) {
            curva_architecture::wall_thickness::set_thickness_from_face(
                &mut self.doc,
                grip.object,
                grip.key,
                now,
            );
        }
        let shown = self
            .frames
            .thickness_drag
            .as_ref()
            .filter(|d| d.is(grip.pane, grip.object, grip.key))
            .map(|d| d.now);
        if let Some(mm) = shown {
            thickness_label(painter, grip.drawn, mm, grip.colour);
        }
    }

    /// Runs the height grip's drag, with the snap to the wall's own heights.
    fn paint_height_grip(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        size: [f64; 2],
        wall: &WallSpot,
        grip: &HeightGrip,
    ) {
        let camera = &self.panes[grip.pane].camera;
        let unit_mm = self.doc.state().unit.millimetres();
        // A pointer on a snap point takes that point's height, as the scene's own snap does.
        // Alt turns snapping off.
        let snap = |cursor: egui::Pos2| -> Option<f64> {
            if ui.input(|i| i.modifiers.alt) {
                return None;
            }
            let local = [cursor.x - rect.min.x, cursor.y - rect.min.y].map(f64::from);
            let hit = self.outlines.snap(camera, local, size, &self.snaps, None)?;
            snapped_height(hit.point, wall.a, wall.b, wall.base_z, unit_mm)
        };
        height_grip(
            ui,
            painter,
            &mut self.frames.height_drag,
            &mut self.doc,
            grip,
            &snap,
        );
    }
}

/// Flips a wall as one undo step. Its path is reversed, so the build-up lies the other way across
/// the drawn line. Each door or window in it keeps its place in the building: its distance along
/// the wall becomes the wall's length less the old one, and its hinge and swing turn with the
/// path. A wall aligned to one face or core keeps its footprint, so its alignment mirrors too.
pub(crate) fn flip_wall(doc: &mut Document, wall: u64) {
    curva_architecture::wall_flip::flip_wall(doc, wall);
}

/// The flip arrow beside a wall: drawn at `at`, and true when it is clicked this frame.
fn flip_handle(ui: &egui::Ui, painter: &egui::Painter, at: egui::Pos2, wall_id: u64) -> bool {
    let id = ui.scope_id().with(("wall flip", wall_id));
    let area = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP * 1.8));
    let response = ui.interact(area, id, egui::Sense::click());
    grips::handle_ring(painter, at, GRIP * 0.8);
    response.clicked()
}

/// The height written beside the height grip while it is dragged.
fn height_label(painter: &egui::Painter, centre: egui::Pos2, label: &str, colour: egui::Color32) {
    grips::dimension_text(
        painter,
        centre + egui::vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        label,
        &grips::dimension_font(),
        colour,
    );
}

/// The thickness written beside a thickness grip while it is dragged.
fn thickness_label(painter: &egui::Painter, centre: egui::Pos2, mm: f64, colour: egui::Color32) {
    grips::dimension_text(
        painter,
        centre + egui::vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        &format!("Thickness {mm:.0} mm"),
        &grips::dimension_font(),
        colour,
    );
}

/// The height grip at the top of a wall, as the wall's drag reads it.
struct HeightGrip {
    pane: usize,
    wall: u64,
    centre: egui::Pos2,
    per_metre: egui::Vec2,
    colour: egui::Color32,
    stored_mm: f64,
    /// The height as written beside the grip while it is dragged, in the model's unit.
    label: String,
    dragging: bool,
}

/// Draws the height grip, runs its drag and writes the height it ends at, as one undo step.
/// `snap` gives the height under the pointer, when there is one to take.
fn height_grip(
    ui: &egui::Ui,
    painter: &egui::Painter,
    slot: &mut Option<HeightDrag>,
    doc: &mut Document,
    grip: &HeightGrip,
    snap: &dyn Fn(egui::Pos2) -> Option<f64>,
) {
    let spot = GripSpot {
        name: "wall height grip",
        pane: grip.pane,
        object: grip.wall,
        key: (),
        drawn: grip.centre,
        per_metre: grip.per_metre,
        colour: grip.colour,
        signed: false,
        handle: true,
        label: false,
        unit: curva_document::Unit::Millimetres,
    };
    let clamp = |mm: f64| ((mm / HEIGHT_STEP).round() * HEIGHT_STEP).max(HEIGHT_STEP);
    if let Some(now) =
        grip_drag::run_grip(ui, painter, slot, &spot, grip.stored_mm, &clamp, Some(snap))
    {
        let metres = now / 1000.0;
        doc.edit_opo(grip.wall, |wall| {
            wall.values
                .insert("unconnected_height".to_owned(), json!(metres));
        });
    }
    if grip.dragging {
        height_label(painter, grip.centre, &grip.label, grip.colour);
    }
}

/// A wall's plan and height, as the handles read them: its ends, the middle of its base, the
/// height it stores, and whether a level sets its top.
struct WallSpot {
    tied: bool,
    stored_mm: f64,
    a: Point,
    b: Point,
    base_z: f64,
    mid: Point,
    dx: f64,
    dy: f64,
    len: f64,
}

/// The plan and height of a wall, or None for anything but a wall with two ends.
fn wall_spot(doc: &Document, wall_id: u64) -> Option<WallSpot> {
    let wall = doc
        .opo_object(wall_id)
        .filter(|w| w.opo_type == WALL_TYPE)?;
    let ends = crate::wall_edit::corners(doc, wall_id);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let (a, b) = (*a, *b);
    let base_z = a[2];
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    Some(WallSpot {
        tied: wall.level.is_some(),
        stored_mm: wall
            .values
            .get("unconnected_height")
            .and_then(serde_json::Value::as_f64)
            .map_or(3000.0, |metres| metres * 1000.0),
        a,
        b,
        base_z,
        mid: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, base_z],
        dx,
        dy,
        len: dx.hypot(dy),
    })
}

/// Whether a wall is too small on screen to show its dimensions or its handles.
fn wall_too_small(screen: &dyn Fn(Point) -> Option<egui::Pos2>, a: Point, b: Point) -> bool {
    match (screen(a), screen(b)) {
        (Some(p), Some(q)) => !crate::dimension_layout::shows_handles(p.distance(q)),
        _ => false,
    }
}

/// The new top of a wall while its height is dragged, as an outline.
fn outline_top(
    painter: &egui::Painter,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    a: Point,
    b: Point,
    top: f64,
) {
    if let (Some(p), Some(q)) = (screen([a[0], a[1], top]), screen([b[0], b[1], top])) {
        grips::handle_outline(painter, p, q);
    }
}

/// The screen points of a wall's own flip arrow and height grip, for other handles to keep clear of.
pub(crate) fn grip_screen_points(
    doc: &Document,
    wall_id: u64,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    unit_mm: f64,
) -> Vec<egui::Pos2> {
    let Some(spot) = wall_spot(doc, wall_id) else {
        return Vec::new();
    };
    let mut points: Vec<egui::Pos2> = flip_point(&spot, unit_mm)
        .and_then(screen)
        .into_iter()
        .collect();
    if !spot.tied && spot.len > f64::EPSILON {
        let top = [
            spot.mid[0],
            spot.mid[1],
            spot.base_z + spot.stored_mm / unit_mm,
        ];
        points.extend(screen(top));
    }
    points
}

/// Where the flip arrow stands: beside the wall's middle, on the side its normal points to. None
/// for a wall with no length.
fn flip_point(spot: &WallSpot, unit_mm: f64) -> Option<Point> {
    (spot.len > f64::EPSILON).then(|| {
        let normal = [-spot.dy / spot.len, spot.dx / spot.len];
        let offset = FLIP_OFFSET / unit_mm;
        [
            spot.mid[0] + normal[0] * offset,
            spot.mid[1] + normal[1] * offset,
            spot.base_z,
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::Alignment;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::Document;
    use curva_document::opo::PATH;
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
        assert_eq!(
            curva_architecture::wall_flip::mirror_alignment(Alignment::LeftFace),
            Alignment::RightFace
        );
        assert_eq!(
            curva_architecture::wall_flip::mirror_alignment(Alignment::RightCore),
            Alignment::LeftCore
        );
        assert_eq!(
            curva_architecture::wall_flip::mirror_alignment(Alignment::Centre),
            Alignment::Centre
        );
        assert_eq!(
            curva_architecture::wall_flip::mirror_alignment(Alignment::CoreCentre),
            Alignment::CoreCentre
        );
    }
}

#[cfg(test)]
mod flip_arrow_tests {
    use super::{WallSpot, flip_point};

    #[test]
    fn the_flip_arrow_stands_400_mm_beside_a_wall_in_any_model_unit() {
        let spot = WallSpot {
            tied: false,
            stored_mm: 0.0,
            a: [0.0, 0.0, 0.0],
            b: [4.0, 0.0, 0.0],
            base_z: 0.0,
            mid: [2.0, 0.0, 0.0],
            dx: 4.0,
            dy: 0.0,
            len: 4.0,
        };
        let metres = flip_point(&spot, 1000.0).expect("a wall with length has an arrow");
        assert!((metres[1] - 0.4).abs() < 1e-12, "{metres:?}");
        let millimetres = flip_point(&spot, 1.0).expect("an arrow");
        assert!((millimetres[1] - 400.0).abs() < 1e-9, "{millimetres:?}");
    }
}
