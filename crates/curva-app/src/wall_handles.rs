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
    (!on_own_end && above > HEIGHT_STEP / 2.0).then_some(above)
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
        let Some(spot) = wall_spot(&self.doc, wall_id) else {
            return;
        };
        // Escape ends a height drag and leaves the wall as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.height_drag = None;
        }
        let drag = self
            .frames
            .height_drag
            .as_ref()
            .filter(|d| d.is(pane, wall_id, ()))
            .cloned();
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
        let flip_at = flip_point(&spot).and_then(|at| screen(at));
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
                shown_mm,
                dragging: drag.is_some(),
            };
            self.paint_height_grip(ui, &painter, rect, size, &spot, &grip);
        }
        if let Some(at) = flip_at
            && flip_handle(ui, &painter, at, wall_id)
        {
            flip_wall(&mut self.doc, wall_id);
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

/// The flip arrow beside a wall: drawn at `at`, and true when it is clicked this frame.
fn flip_handle(ui: &egui::Ui, painter: &egui::Painter, at: egui::Pos2, wall_id: u64) -> bool {
    let id = ui.scope_id().with(("wall flip", wall_id));
    let area = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP * 1.8));
    let response = ui.interact(area, id, egui::Sense::click());
    grips::handle_ring(painter, at, GRIP * 0.8);
    response.clicked()
}

/// The height written beside the height grip while it is dragged.
fn height_label(painter: &egui::Painter, centre: egui::Pos2, shown_mm: f64, colour: egui::Color32) {
    let label = format!("Height {shown_mm:.0} mm");
    grips::dimension_text(
        painter,
        centre + egui::vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        &label,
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
    shown_mm: f64,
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
        height_label(painter, grip.centre, grip.shown_mm, grip.colour);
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

/// Where the flip arrow stands: beside the wall's middle, on the side its normal points to. None
/// for a wall with no length.
fn flip_point(spot: &WallSpot) -> Option<Point> {
    (spot.len > f64::EPSILON).then(|| {
        let normal = [-spot.dy / spot.len, spot.dx / spot.len];
        [
            spot.mid[0] + normal[0] * FLIP_OFFSET,
            spot.mid[1] + normal[1] * FLIP_OFFSET,
            spot.base_z,
        ]
    })
}
