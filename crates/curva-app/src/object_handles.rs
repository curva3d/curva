//! The handles of the one selected object that has a path or an outline and values to set.
//!
//! Each kind of object says which handles it has, in `KINDS`: its points (the path of a railing,
//! stair or curtain wall, or the outline of a roof), how a point moves, and its value handles.
//! A point handle sits on each point and is dragged in the plan, with the object snap and the grid
//! or ortho; Alt turns the snap off, and Escape cancels. The move is one undo step on release. A
//! value handle is a grip that is dragged, or typed over with digits while held, as a wall's height
//! is; the value is written as one undo step on release.
//!
//! A kind is added by its own lane: one `Kind` constant, listed in `KINDS`.

use crate::column_grips::{COLUMN_DEPTH, COLUMN_HEIGHT, COLUMN_ROLL, COLUMN_WIDTH};
use crate::grip_drag::{self, Drag, GripSpot};
use crate::slab_grips::SLAB_THICKNESS;
use crate::window_grips::{DOOR_HEIGHT, WINDOW_SILL, WINDOW_TOP};
use crate::*;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_commands::DisplayMode;
use curva_document::opo::{BOUNDARY, OpoObject, PATH};
use curva_kernel::Point;
use curva_viewport::{CPlane, SnapSet, constrained};
use serde_json::{Value, json};

/// Moves one point of an object's points to `to`, as one undo step. `key` is the input that holds
/// the points. An error gives the reason, in one line, and leaves the object as it was.
pub(crate) type Mover = fn(&mut Document, u64, &str, usize, Point) -> Result<(), String>;

/// Whether a point may move to `to`, before the drag shows it there. An error gives the reason.
pub(crate) type Allow = fn(&Document, u64, &str, usize, Point) -> Result<(), String>;

/// Where a value handle sits on its object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Anchor {
    /// The first point.
    First,
    /// The last point.
    Last,
    /// The middle of the points.
    Middle,
}

/// One value an object's handle sets.
pub(crate) struct ValueHandle {
    pub(crate) name: &'static str,
    /// The word that comes before the value in its label, such as "Height".
    pub(crate) label: &'static str,
    /// The unit that comes after the value in its label, such as " mm" or "°".
    pub(crate) unit: &'static str,
    /// The places after the decimal point in the label.
    pub(crate) decimals: usize,
    pub(crate) anchor: Anchor,
    /// True: the handle goes up from its anchor; false: it goes across the first segment, to the left.
    pub(crate) up: bool,
    /// True: the handle moves with the value, which is a length in millimetres from the anchor.
    pub(crate) tracks: bool,
    /// True for a centred object: the grip sits half the value from the anchor, and a drag moves the value
    /// twice as far as the grip, so the size grows to both sides from its centre.
    pub(crate) centred: bool,
    /// True: the handle is an angle, the value is the pointer's angle around the anchor, in degrees,
    /// from where the drag began, in 15 degree steps unless Alt is held.
    pub(crate) angle: bool,
    /// The plan angle, in degrees, the handle runs along, from the object; None runs it across the first
    /// segment (or up, when `up` is set).
    pub(crate) plan_angle: Option<fn(&OpoObject) -> f64>,
    /// Millimetres from the anchor, where the handle sits when it does not track the value.
    pub(crate) offset_mm: f64,
    /// Pixels a grip moves for 1000 of its value, when that is fixed; None measures the drawing.
    pub(crate) px_per_1000: Option<f32>,
    pub(crate) read: fn(&OpoObject) -> f64,
    pub(crate) write: fn(&mut OpoObject, f64),
    pub(crate) step: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) refuse: Option<fn(&OpoObject, f64) -> Option<&'static str>>,
}

/// A kind of object with handles.
pub(crate) struct Kind {
    pub(crate) matches: fn(&str) -> bool,
    /// The input that holds the points: `PATH` for a path, `BOUNDARY` for an outline.
    pub(crate) points: &'static str,
    /// Which points are drawn as handles to move: none for a wall, whose corners the wall code moves;
    /// only the base for a column, which moves whole; all for a beam.
    pub(crate) point_handles: PointHandles,
    /// Whether the points are stored in metres, as OPO takes them (a member); on screen they are in the
    /// model's unit, converted when they are read.
    pub(crate) stored_metres: bool,
    pub(crate) mover: Mover,
    pub(crate) allow: Allow,
    pub(crate) values: &'static [ValueHandle],
}

/// The kinds with handles. Each lane adds its own kind here.
pub(crate) const KINDS: &[Kind] = &[
    Kind {
        matches: is_wall,
        points: PATH,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[WALL_HEIGHT],
    },
    Kind {
        matches: is_column,
        points: PATH,
        mover: member_mover,
        allow: allow_any,
        point_handles: PointHandles::Base,
        stored_metres: true,
        values: &[COLUMN_HEIGHT, COLUMN_WIDTH, COLUMN_DEPTH, COLUMN_ROLL],
    },
    Kind {
        matches: is_beam,
        points: PATH,
        mover: member_mover,
        allow: allow_any,
        point_handles: PointHandles::All,
        stored_metres: true,
        values: &[],
    },
    Kind {
        matches: is_window,
        points: HOST,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[WINDOW_SILL, WINDOW_TOP],
    },
    Kind {
        matches: is_door,
        points: HOST,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[DOOR_HEIGHT],
    },
    Kind {
        matches: is_slab,
        points: BOUNDARY,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[SLAB_THICKNESS],
    },
];

fn is_wall(kind: &str) -> bool {
    kind == WALL_TYPE
}

fn is_column(kind: &str) -> bool {
    kind == COLUMN_TYPE
}

fn is_beam(kind: &str) -> bool {
    kind == BEAM_TYPE
}

fn is_window(kind: &str) -> bool {
    kind == WINDOW_TYPE
}

fn is_door(kind: &str) -> bool {
    kind == DOOR_TYPE
}

fn is_slab(kind: &str) -> bool {
    kind == SLAB_TYPE
}

/// A wall's height, kept in metres and read and written in millimetres. Its corners are moved by
/// the wall code, so the wall has no point handles here.
const WALL_HEIGHT: ValueHandle = ValueHandle {
    name: "wall height grip",
    label: "Height",
    unit: " mm",
    decimals: 0,
    anchor: Anchor::First,
    up: true,
    tracks: true,
    centred: false,
    angle: false,
    plan_angle: None,
    offset_mm: 0.0,
    px_per_1000: None,
    read: wall_height_mm,
    write: set_wall_height_mm,
    step: 10.0,
    min: 10.0,
    max: 100_000.0,
    refuse: None,
};

fn wall_height_mm(o: &OpoObject) -> f64 {
    o.values
        .get("unconnected_height")
        .and_then(Value::as_f64)
        .map_or(3000.0, |m| m * 1000.0)
}

fn set_wall_height_mm(o: &mut OpoObject, mm: f64) {
    o.values
        .insert("unconnected_height".to_owned(), json!(mm / 1000.0));
}

/// A value being dragged: which value of which object, and its value now.
pub(crate) type ValueDrag = Drag<usize>;

/// Where a handle is drawn: the pane, its rectangle on the screen and the size of the view.
#[derive(Clone, Copy)]
pub(crate) struct Canvas {
    pub(crate) pane: usize,
    pub(crate) rect: egui::Rect,
    pub(crate) size: [f64; 2],
}

/// A point being dragged: which point, where it was and where it is now.
#[derive(Clone, Debug)]
pub(crate) struct PointDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) index: usize,
    pub(crate) from: Point,
    pub(crate) to: Point,
}

/// The points key of a kind whose anchor is its host point on the wall, not a path of its own.
const HOST: &str = "host";

/// The two points of a hosted object: its host point on its wall, twice over, so the anchor names it.
fn host_points(doc: &Document, object: &OpoObject) -> Option<Vec<Point>> {
    let host = object.host.as_ref()?;
    let path = doc.opo_object(host.wall)?.inputs.get(PATH)?;
    let point = point_at_distance(path, host.distance)?;
    Some(vec![point, point])
}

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

/// The kind of the object and its points, or None for an object with no handles.
fn kind_and_points(doc: &Document, object: u64) -> Option<(&'static Kind, Vec<Point>)> {
    let found = doc.opo_object(object)?;
    let kind = KINDS.iter().find(|k| (k.matches)(&found.opo_type))?;
    let mut points = if kind.points == HOST {
        host_points(doc, found)?
    } else {
        found.inputs.get(kind.points)?.clone()
    };
    if kind.stored_metres {
        let unit_mm = doc.state().unit.millimetres();
        points = points.into_iter().map(|p| to_model(p, unit_mm)).collect();
    }
    (points.len() >= 2).then_some((kind, points))
}

/// Which points of a kind show handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PointHandles {
    None,
    Base,
    All,
}

/// A member's point in the model's unit, from the metres OPO stores it in.
fn to_model(p: Point, unit_mm: f64) -> Point {
    let k = 1000.0 / unit_mm;
    [p[0] * k, p[1] * k, p[2] * k]
}

/// Moves a column or a beam point, with the path stored in metres. A column moves whole by its
/// base in plan, so it stays upright, and its top refuses a move of its own; a beam's point moves
/// alone. `to` is in the model's unit.
pub(crate) fn member_mover(
    doc: &mut Document,
    object: u64,
    key: &str,
    index: usize,
    to: Point,
) -> Result<(), String> {
    let unit_mm = doc.state().unit.millimetres();
    let column = doc
        .opo_object(object)
        .is_some_and(|o| o.opo_type == COLUMN_TYPE);
    if column && index != 0 {
        return Err("A column's top moves only by its height.".to_owned());
    }
    let from = doc
        .opo_object(object)
        .and_then(|o| o.inputs.get(key))
        .and_then(|points| points.get(index))
        .copied()
        .map(|p| to_model(p, unit_mm))
        .ok_or_else(|| "That point is not there any more.".to_owned())?;
    let k = unit_mm / 1000.0;
    let delta = [(to[0] - from[0]) * k, (to[1] - from[1]) * k, 0.0];
    let metres = [to[0] * k, to[1] * k, to[2] * k];
    doc.edit_opo(object, |o| {
        if let Some(points) = o.inputs.get_mut(key) {
            if column {
                for p in points.iter_mut() {
                    *p = [p[0] + delta[0], p[1] + delta[1], p[2]];
                }
            } else if let Some(p) = points.get_mut(index) {
                *p = metres;
            }
        }
    });
    Ok(())
}

/// The point an anchor names.
pub(crate) fn anchor_point(points: &[Point], anchor: Anchor) -> Point {
    match anchor {
        Anchor::First => points[0],
        Anchor::Last => points[points.len() - 1],
        Anchor::Middle => {
            let count = points.len() as f64;
            let sum = points.iter().fold([0.0; 3], |acc, p| {
                [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]]
            });
            [sum[0] / count, sum[1] / count, sum[2] / count]
        }
    }
}

/// The unit normal of the first segment in plan, to the left of the points.
fn left_normal(points: &[Point]) -> [f64; 2] {
    let (dx, dy) = (points[1][0] - points[0][0], points[1][1] - points[0][1]);
    let len = dx.hypot(dy).max(f64::EPSILON);
    [-dy / len, dx / len]
}

/// Moves the point `index` of the object's `key` input to `to`, as one undo step. For a path of a
/// railing or stair, the points mover (the F10 points) does it, so the object is made again from
/// its path.
pub(crate) fn grips_mover(
    doc: &mut Document,
    object: u64,
    key: &str,
    index: usize,
    to: Point,
) -> Result<(), String> {
    let from = doc
        .opo_object(object)
        .and_then(|o| o.inputs.get(key))
        .and_then(|points| points.get(index))
        .copied()
        .ok_or_else(|| "That point is not there any more.".to_owned())?;
    let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let before = doc.state().clone();
    let made = doc
        .grips_reshaped(&[(object, index)], |p| {
            [p[0] + delta[0], p[1] + delta[1], p[2] + delta[2]]
        })
        .map_err(|e| e.to_string())?;
    for (id, shape) in made {
        doc.replace_shape(id, shape);
    }
    doc.refresh_history();
    doc.record_change(before);
    Ok(())
}

/// Moves the point `index` of the object's `key` input to `to`, as one undo step. For a curtain
/// wall's path or a roof's outline, the object is made again from the points it now holds.
pub(crate) fn edit_mover(
    doc: &mut Document,
    object: u64,
    key: &str,
    index: usize,
    to: Point,
) -> Result<(), String> {
    doc.edit_opo(object, |o| {
        if let Some(points) = o.inputs.get_mut(key)
            && let Some(point) = points.get_mut(index)
        {
            *point = to;
        }
    });
    Ok(())
}

/// Lets any point move; the kinds that need a rule give their own.
pub(crate) fn allow_any(
    _doc: &Document,
    _object: u64,
    _key: &str,
    _index: usize,
    _to: Point,
) -> Result<(), String> {
    Ok(())
}

/// The scale of a value grip's position: half for a centred size, whose grip sits half the value out.
fn grip_scale(value: &ValueHandle, object: &OpoObject) -> f64 {
    if value.centred && is_centred_object(object) {
        0.5
    } else {
        1.0
    }
}

/// Where a value grip sits, in millimetres from its anchor, at the value shown.
fn value_pos_mm(value: &ValueHandle, shown: f64, scale: f64) -> f64 {
    scale
        * if value.tracks {
            shown + value.offset_mm
        } else {
            value.offset_mm
        }
}

/// Whether an object is centred on its line, as a member is unless it is justified to a face.
fn is_centred_object(o: &OpoObject) -> bool {
    o.values
        .get("justification_h")
        .and_then(Value::as_str)
        .is_none_or(|s| s == "centre")
}

/// The unit direction in plan a handle runs along, from its object, when the handle has one.
pub(crate) fn plan_dir(value: &ValueHandle, object: &OpoObject) -> Option<[f64; 2]> {
    value.plan_angle.map(|angle| {
        let radians = angle(object).to_radians();
        [radians.cos(), radians.sin()]
    })
}

/// The point `mm` from a value handle's anchor: up from it, or across the first segment, in model
/// units.
pub(crate) fn point_along(
    points: &[Point],
    value: &ValueHandle,
    unit_mm: f64,
    mm: f64,
    plan: Option<[f64; 2]>,
) -> Point {
    let base = anchor_point(points, value.anchor);
    let along = if value.up {
        [0.0, 0.0, 1.0]
    } else if let Some(d) = plan {
        [d[0], d[1], 0.0]
    } else {
        let n = left_normal(points);
        [n[0], n[1], 0.0]
    };
    let k = 1.0 / unit_mm;
    [
        base[0] + along[0] * mm * k,
        base[1] + along[1] * mm * k,
        base[2] + along[2] * mm * k,
    ]
}

impl Curva {
    /// Draws the handles of the one selected object with handles, and runs their drags. Nothing is
    /// drawn for no selection, several objects or an object with no handles.
    pub(crate) fn paint_object_handles(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.object_value_drag = None;
            self.frames.object_point_drag = None;
            return;
        };
        let object = *only;
        let Some((kind, points)) = kind_and_points(&self.doc, object) else {
            return;
        };
        // Escape ends a drag and leaves the object as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.object_value_drag = None;
            self.frames.object_point_drag = None;
        }
        if kind.point_handles != PointHandles::None {
            self.paint_path_points(ui, Canvas { pane, rect, size }, object, kind, &points);
        }
        for (index, value) in kind.values.iter().enumerate() {
            self.paint_value_handle(
                ui,
                Canvas { pane, rect, size },
                object,
                index,
                value,
                &points,
            );
        }
    }

    /// Draws each point as a handle and runs its drag, which moves that point and nothing else.
    fn paint_path_points(
        &mut self,
        ui: &egui::Ui,
        view: Canvas,
        object: u64,
        kind: &'static Kind,
        points: &[Point],
    ) {
        let Canvas { pane, rect, size } = view;
        let painter = grips::handle_painter(ui, rect);
        for (index, at) in points.iter().enumerate() {
            if kind.point_handles == PointHandles::Base && index != 0 {
                continue;
            }
            let project = |p: Point| {
                self.panes[pane]
                    .camera
                    .project(p, size)
                    .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
            };
            let Some(centre) = project(*at) else {
                continue;
            };
            let shown = match &self.frames.object_point_drag {
                Some(d) if d.pane == pane && d.object == object && d.index == index => d.to,
                _ => *at,
            };
            let shown_centre = project(shown).unwrap_or(centre);
            grips::handle_square(&painter, shown_centre, crate::ui_kit::GRIP_SIDE);
            let area =
                egui::Rect::from_center_size(centre, egui::Vec2::splat(crate::ui_kit::REACH_PX));
            let id = ui.id().with(("object point", object, index));
            let response = ui.interact(area, id, egui::Sense::drag());
            if response.drag_started() {
                self.frames.object_point_drag = Some(PointDrag {
                    pane,
                    object,
                    index,
                    from: *at,
                    to: *at,
                });
            }
            if response.dragged() {
                self.drag_point_to_pointer(ui, Canvas { pane, rect, size }, object, kind, index);
            }
            if response.drag_stopped()
                && let Some(drag) = self.frames.object_point_drag.take()
            {
                self.commit_point(kind, drag);
            }
        }
    }

    /// Moves the dragged point to the pointer, unless the kind says the point may not go there: then
    /// the handle stays where it was, and the reason is shown in one line.
    fn drag_point_to_pointer(
        &mut self,
        ui: &egui::Ui,
        view: Canvas,
        object: u64,
        kind: &'static Kind,
        index: usize,
    ) {
        let Canvas { pane, rect, size } = view;
        let Some(drag) = self
            .frames
            .object_point_drag
            .as_ref()
            .filter(|d| d.pane == pane && d.object == object && d.index == index)
            .cloned()
        else {
            return;
        };
        let Some(to) = self.point_under(ui, rect, pane, size, drag.from) else {
            return;
        };
        match (kind.allow)(&self.doc, object, kind.points, index, to) {
            Ok(()) => {
                if let Some(current) = self.frames.object_point_drag.as_mut() {
                    current.to = to;
                }
            }
            Err(reason) => self.processor.note(reason),
        }
    }

    /// The point under the pointer on the drag's level, snapped when there is a snap in reach.
    fn point_under(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        pane: usize,
        size: [f64; 2],
        from: Point,
    ) -> Option<Point> {
        let pos = ui.input(|i| i.pointer.interact_pos())?;
        let local = pos - rect.min;
        let cursor = [f64::from(local.x), f64::from(local.y)];
        let level = CPlane {
            origin: [0.0, 0.0, from[2]],
            ..CPlane::WORLD_XY
        };
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let hit = (!alt)
            .then(|| self.snap_for_point(pane, cursor, size, &level))
            .flatten();
        let plane = self.panes[pane]
            .camera
            .plane_point(cursor, size, &level)
            .map(|at| constrained(&level, at, Some(from), self.ortho != shift, self.grid_snap));
        hit.or(plane)
    }

    /// The object snap under the cursor in a pane, on the drag's level, as a wall corner takes it.
    fn snap_for_point(
        &self,
        pane: usize,
        cursor: [f64; 2],
        size: [f64; 2],
        level: &CPlane,
    ) -> Option<Point> {
        let view = &self.panes[pane];
        let set = SnapSet {
            visible_only: !matches!(view.display, DisplayMode::Wireframe | DisplayMode::Ghosted),
            ..self.snaps
        };
        let hit = self.outlines.snap(&view.camera, cursor, size, &set, None)?;
        Some(if set.project {
            crate::aiming::onto(level, hit.point)
        } else {
            hit.point
        })
    }

    /// Ends a point drag: the point moves to where it was dropped, through the kind's mover. Nothing
    /// changes when the point did not move.
    fn commit_point(&mut self, kind: &'static Kind, drag: PointDrag) {
        if drag.to == drag.from {
            return;
        }
        if let Err(reason) =
            (kind.mover)(&mut self.doc, drag.object, kind.points, drag.index, drag.to)
        {
            self.processor.note(reason);
        }
    }

    /// Where a value's grip sits on screen, and how far a metre of its value moves it. `near` is the
    /// grip's point at the value now, and `far` the point a metre, or 1000 units, further.
    fn value_grip_place(
        &self,
        view: Canvas,
        near: Point,
        far: Point,
        px: Option<f32>,
    ) -> Option<(egui::Pos2, egui::Vec2)> {
        let camera = &self.panes[view.pane].camera;
        let screen = |p: Point| {
            camera
                .project(p, view.size)
                .map(|s| view.rect.min + egui::vec2(s[0] as f32, s[1] as f32))
        };
        let centre = screen(near)?;
        let per_metre = match px {
            Some(px) => egui::vec2(0.0, -px),
            None => screen(far)? - centre,
        };
        Some((centre, per_metre))
    }

    /// Shows a value grip's value beside the pointer while the grip is dragged.
    fn draw_value_label(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        key: (usize, u64, usize),
        value: &ValueHandle,
        centre: egui::Pos2,
    ) {
        let (pane, object, index) = key;
        let live = self
            .frames
            .object_value_drag
            .as_ref()
            .filter(|d| d.is(pane, object, index))
            .map(|d| d.now);
        self.member_dimension_at(ui, key, value, centre);
        if let Some(now) = live {
            let text = format!("{} {:.*}{}", value.label, value.decimals, now, value.unit);
            let refused = value
                .refuse
                .and_then(|check| self.doc.opo_object(object).and_then(|o| check(o, now)));
            let line = refused.map_or(text, str::to_owned);
            grip_drag::draw_drag_label(ui, painter, &line);
            grips::dimension_text(
                painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &line,
                &grips::dimension_font(),
                grips::dimension_colour(ui),
            );
        }
    }

    /// Draws one value handle and runs its drag, which writes the value it ends at as one undo step.
    fn paint_value_handle(
        &mut self,
        ui: &egui::Ui,
        view: Canvas,
        object: u64,
        index: usize,
        value: &ValueHandle,
        points: &[Point],
    ) {
        if value.angle {
            self.paint_angle_grip(ui, view, object, index, value, points);
            return;
        }
        let Canvas { pane, rect, size } = view;
        let unit_mm = self.doc.state().unit.millimetres();
        let Some(stored) = self.doc.opo_object(object).map(|o| (value.read)(o)) else {
            return;
        };
        let drag = self.frames.object_value_drag.clone();
        let shown = drag
            .as_ref()
            .filter(|d| d.is(pane, object, index))
            .map_or(stored, |d| d.now);
        let plan = self.doc.opo_object(object).and_then(|o| plan_dir(value, o));
        let at = |mm: f64| point_along(points, value, unit_mm, mm, plan);
        // A centred size grows to both sides: its grip sits half the value out, and the drag reads
        // 1000 of value over half a metre of grip.
        let scale = self
            .doc
            .opo_object(object)
            .map_or(1.0, |o| grip_scale(value, o));
        let pos_mm = value_pos_mm(value, shown, scale);
        let placed = self.value_grip_place(
            view,
            at(pos_mm),
            at(pos_mm + 1000.0 * scale),
            value.px_per_1000,
        );
        let Some((centre, per_metre)) = placed else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let spot = GripSpot {
            name: value.name,
            pane,
            object,
            key: index,
            drawn: centre,
            per_metre,
            colour,
            signed: false,
            handle: true,
            label: false,
        };
        let (step, min, max) = (value.step, value.min, value.max);
        let clamp = move |v: f64| ((v / step).round() * step).clamp(min, max);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.object_value_drag,
            &spot,
            stored,
            &clamp,
            None,
        ) {
            self.doc.edit_opo(object, |o| (value.write)(o, now));
        }
        self.draw_value_label(ui, &painter, (pane, object, index), value, centre);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_anchor_names_its_first_last_or_middle_point() {
        let points: Vec<Point> = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]];
        assert_eq!(anchor_point(&points, Anchor::First), [0.0, 0.0, 0.0]);
        assert_eq!(anchor_point(&points, Anchor::Last), [4000.0, 2000.0, 0.0]);
        let middle = anchor_point(&points, Anchor::Middle);
        assert!((middle[0] - 8000.0 / 3.0).abs() < 1e-9);
        assert!((middle[1] - 2000.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_point_index_out_of_range_leaves_the_points_alone() {
        let mut doc = Document::default();
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let id = doc.add_opo(OpoObject::new("test-kind").with_input("path", path));
        edit_mover(&mut doc, id, "path", 1, [5000.0, 0.0, 0.0]).expect("moved");
        let moved = doc
            .opo_object(id)
            .and_then(|o| o.inputs.get("path"))
            .cloned();
        assert_eq!(
            moved.and_then(|p| p.get(1).copied()),
            Some([5000.0, 0.0, 0.0])
        );
        assert!(edit_mover(&mut doc, id, "path", 9, [1.0, 1.0, 1.0]).is_ok());
        let count = doc
            .opo_object(id)
            .and_then(|o| o.inputs.get("path"))
            .map(Vec::len);
        assert_eq!(count, Some(2));
    }

    /// A typed wall height is stored in metres, as the wall keeps it, and reads back in millimetres.
    #[test]
    fn a_typed_wall_height_is_stored_in_metres() {
        let mut doc = Document::default();
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        let id = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path));
        doc.edit_opo(id, |o| (WALL_HEIGHT.write)(o, 2700.0));
        let object = doc.opo_object(id).expect("the wall");
        assert_eq!(
            object
                .values
                .get("unconnected_height")
                .and_then(Value::as_f64),
            Some(2.7)
        );
        assert_eq!((WALL_HEIGHT.read)(object), 2700.0);
    }

    /// A column and a beam each show their two path points as handles, and a wall shows none: its
    /// corners are moved by the wall code.
    #[test]
    fn a_column_and_a_beam_have_path_handles_and_a_wall_does_not() {
        let kind_of = |name: &str| KINDS.iter().find(|k| (k.matches)(name));
        assert!(kind_of(COLUMN_TYPE).is_some_and(|k| k.point_handles == PointHandles::Base));
        assert!(kind_of(BEAM_TYPE).is_some_and(|k| k.point_handles == PointHandles::All));
        assert!(kind_of(WALL_TYPE).is_some_and(|k| k.point_handles == PointHandles::None));
    }

    /// A column stores its path in metres. Moving its base by 1000 mm in a millimetre model and by
    /// 1 m in a metre model stores the same path: base and top shift together, and the top stays
    /// 3 m above the base. The top refuses a move of its own.
    #[test]
    fn a_column_moves_whole_by_its_base_in_millimetres_and_metres() {
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]];
        let mut mm = Document::default();
        let id = mm.add_opo(OpoObject::new(COLUMN_TYPE).with_input(PATH, path.clone()));
        member_mover(&mut mm, id, PATH, 0, [1000.0, 500.0, 0.0]).expect("the base moves");
        let in_mm = mm
            .opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .cloned()
            .expect("path");
        let mut metres = Document::default();
        metres.set_unit(curva_document::Unit::Metres, false);
        let id = metres.add_opo(OpoObject::new(COLUMN_TYPE).with_input(PATH, path));
        member_mover(&mut metres, id, PATH, 0, [1.0, 0.5, 0.0]).expect("the base moves");
        let in_metres = metres
            .opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .cloned()
            .expect("path");
        assert_eq!(in_mm, vec![[1.0, 0.5, 0.0], [1.0, 0.5, 3.0]]);
        assert_eq!(in_metres, in_mm);
        assert!(member_mover(&mut metres, id, PATH, 1, [0.0, 0.0, 3.0]).is_err());
    }

    /// A column's turn is its `roll`, in degrees, read and written as the grip does it.
    #[test]
    fn a_column_turn_is_stored_in_degrees() {
        let mut doc = Document::default();
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]];
        let id = doc.add_opo(OpoObject::new(COLUMN_TYPE).with_input(PATH, path));
        doc.edit_opo(id, |o| (COLUMN_ROLL.write)(o, 45.0));
        let object = doc.opo_object(id).expect("the column");
        assert_eq!((COLUMN_ROLL.read)(object), 45.0);
    }

    /// A typed column height sets its top above the base in metres, and reads back in millimetres.
    #[test]
    fn a_typed_column_height_is_the_top_above_the_base_in_metres() {
        let mut doc = Document::default();
        let path: Vec<Point> = vec![[1.0, 2.0, 0.0], [1.0, 2.0, 3.0]];
        let id = doc.add_opo(OpoObject::new(COLUMN_TYPE).with_input(PATH, path));
        doc.edit_opo(id, |o| (COLUMN_HEIGHT.write)(o, 2700.0));
        let object = doc.opo_object(id).expect("the column");
        let top = object
            .inputs
            .get(PATH)
            .and_then(|p| p.get(1))
            .copied()
            .expect("top");
        assert!((top[2] - 2.7).abs() < 1e-9);
        assert!(((COLUMN_HEIGHT.read)(object) - 2700.0).abs() < 1e-6);
    }

    /// The bounds of a column's solid, from its stored path and sizes, as the members rebuild it.
    fn column_bounds(object: &OpoObject) -> ([f64; 3], [f64; 3]) {
        let path = object.inputs.get(PATH).expect("a path");
        let kind = curva_architecture::members::Kind::Column;
        let bodies =
            curva_architecture::members::solids(kind, [path[0], path[1]], &object.values, 1.0)
                .expect("the solids");
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        for body in &bodies {
            let (a, b) = body.bounds().expect("the bounds");
            for i in 0..3 {
                low[i] = low[i].min(a[i]);
                high[i] = high[i].max(b[i]);
            }
        }
        (low, high)
    }

    /// After a base move the column's solid is made again from its path: it shifts by the same plan
    /// amount as the base, and its top stays where it was. Run in a millimetre model, so the path's
    /// metres and the model's units agree.
    #[test]
    fn a_column_solid_moves_with_its_base_after_a_handle_move() {
        let mut doc = Document::default();
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]];
        let id = doc.add_opo(OpoObject::new(COLUMN_TYPE).with_input(PATH, path));
        doc.edit_opo(id, |o| {
            o.values.insert("width".to_owned(), json!(0.3));
            o.values.insert("depth".to_owned(), json!(0.3));
        });
        let before = column_bounds(doc.opo_object(id).expect("the column"));
        member_mover(&mut doc, id, PATH, 0, [1000.0, 500.0, 0.0]).expect("the base moves");
        let after = column_bounds(doc.opo_object(id).expect("the column"));
        for i in 0..2 {
            let shift = [1.0, 0.5][i];
            assert!((after.0[i] - before.0[i] - shift).abs() < 1e-6);
            assert!((after.1[i] - before.1[i] - shift).abs() < 1e-6);
        }
        assert!((after.0[2] - before.0[2]).abs() < 1e-6);
        assert!((after.1[2] - before.1[2]).abs() < 1e-6);
    }

    /// In a metre model the host point is the wall's point at the opening's centre distance, walked
    /// along the path, across a corner too. The distance is in the model's units.
    #[test]
    fn a_host_point_in_a_metre_model_is_the_centre_distance_along_the_wall() {
        let straight: Vec<Point> = vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
        assert_eq!(point_at_distance(&straight, 1.0), Some([1.0, 0.0, 0.0]));
        let corner: Vec<Point> = vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 3.0, 0.0]];
        assert_eq!(point_at_distance(&corner, 3.0), Some([2.0, 1.0, 0.0]));
        assert_eq!(point_at_distance(&corner, 9.0), None);
    }

    /// In a millimetre model the same walk gives the same point, in millimetres.
    #[test]
    fn a_host_point_in_a_millimetre_model_is_the_same_walk() {
        let straight: Vec<Point> = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(
            point_at_distance(&straight, 1000.0),
            Some([1000.0, 0.0, 0.0])
        );
    }

    /// A window's top is its sill plus its height: typed top keeps the sill and sets the height.
    #[test]
    fn a_window_top_sets_its_height_above_its_sill() {
        let mut window = OpoObject::new(WINDOW_TYPE);
        window.values.insert("sill_height".to_owned(), json!(0.9));
        window.values.insert("height".to_owned(), json!(1.2));
        assert!(((WINDOW_TOP.read)(&window) - 2100.0).abs() < 1e-6);
        (WINDOW_TOP.write)(&mut window, 2400.0);
        assert!(
            window
                .values
                .get("height")
                .and_then(Value::as_f64)
                .is_some_and(|h| (h - 1.5).abs() < 1e-9)
        );
    }

    /// A door's height is its own value, in metres, and its grip reads and writes it in millimetres.
    #[test]
    fn a_typed_door_height_is_stored_in_metres() {
        let mut door = OpoObject::new(DOOR_TYPE);
        (DOOR_HEIGHT.write)(&mut door, 2100.0);
        assert!(
            door.values
                .get("height")
                .and_then(Value::as_f64)
                .is_some_and(|h| (h - 2.1).abs() < 1e-9)
        );
        assert!(((DOOR_HEIGHT.read)(&door) - 2100.0).abs() < 1e-6);
    }
}
