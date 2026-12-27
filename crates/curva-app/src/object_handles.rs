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

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::roofs::{self, ROOF_TYPE};
use curva_architecture::slabs;
use curva_commands::DisplayMode;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::Point;
use curva_viewport::{CPlane, SnapSet, constrained};
use serde_json::Value;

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
    /// Millimetres from the anchor, where the handle sits when it does not track the value.
    pub(crate) offset_mm: f64,
    /// Pixels a grip moves for 1000 of its value, when that is fixed; None measures the drawing.
    pub(crate) px_per_1000: Option<f32>,
    pub(crate) read: fn(&OpoObject) -> f64,
    pub(crate) write: fn(&mut OpoObject, f64),
    pub(crate) step: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    /// Whether a typed zero means something here, such as no overhang; lengths refuse zero.
    pub(crate) zero_allowed: bool,
}

/// A kind of object with handles.
pub(crate) struct Kind {
    pub(crate) matches: fn(&str) -> bool,
    /// The input that holds the points: `PATH` for a path, `BOUNDARY` for an outline.
    pub(crate) points: &'static str,
    pub(crate) mover: Mover,
    pub(crate) allow: Allow,
    pub(crate) values: &'static [ValueHandle],
}

/// The kinds with handles. Each lane adds its own kind here.
pub(crate) const KINDS: &[Kind] = &[Kind {
    matches: is_roof,
    points: BOUNDARY,
    mover: roof_mover,
    allow: roof_allows,
    values: &[ROOF_SLOPE, ROOF_OVERHANG],
}];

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
    /// Why the point may not go where the pointer is, if it may not.
    pub(crate) refusal: Option<String>,
}

/// The kind of the object and its points, or None for an object with no handles.
fn kind_and_points(doc: &Document, object: u64) -> Option<(&'static Kind, Vec<Point>)> {
    let found = doc.opo_object(object)?;
    let kind = KINDS.iter().find(|k| (k.matches)(&found.opo_type))?;
    let points = found.inputs.get(kind.points)?.clone();
    (points.len() >= 2).then_some((kind, points))
}

/// The point an anchor names.
fn anchor_point(points: &[Point], anchor: Anchor) -> Point {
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

/// The point `mm` from a value handle's anchor: up from it, or across the first segment, in model
/// units.
fn point_along(points: &[Point], value: &ValueHandle, unit_mm: f64, mm: f64) -> Point {
    let base = anchor_point(points, value.anchor);
    let along = if value.up {
        [0.0, 0.0, 1.0]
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

fn is_roof(kind: &str) -> bool {
    kind == ROOF_TYPE
}

/// The point of the object's `key` input at `index`, or a reason when there is none.
fn outline_point(doc: &Document, object: u64, key: &str, index: usize) -> Result<Point, String> {
    doc.opo_object(object)
        .and_then(|o| o.inputs.get(key))
        .and_then(|points| points.get(index))
        .copied()
        .ok_or_else(|| "That corner is not there any more.".to_owned())
}

/// The outline with the corner at `from` moved to `to`, in plan, as a slab's corner moves.
fn moved_outline(points: &[Point], from: Point, to: Point) -> Vec<Point> {
    points
        .iter()
        .map(|&p| if p == from { to } else { p })
        .collect()
}

/// Moves a roof's outline corner as a slab's corner moves, as one undo step. The roof is built once
/// from the moved outline first: a move it cannot be built from is refused, with its reason, and the
/// corner stays where it was.
fn roof_mover(
    doc: &mut Document,
    object: u64,
    key: &str,
    index: usize,
    to: Point,
) -> Result<(), String> {
    let from = outline_point(doc, object, key, index)?;
    roof_builds(doc, object, key, from, to)?;
    let before = doc.state().clone();
    if !crate::slab_edit::move_corner(doc, object, from, to) {
        return Err("The corner did not move.".to_owned());
    }
    doc.refresh_history();
    doc.record_change(before);
    Ok(())
}

/// The roof built from its outline and holes with the corner moved, with the roof's own settings.
/// An error gives the reason in one line.
fn roof_builds(
    doc: &Document,
    object: u64,
    key: &str,
    from: Point,
    to: Point,
) -> Result<(), String> {
    let roof = doc
        .opo_object(object)
        .ok_or_else(|| "The roof is not there any more.".to_owned())?;
    let outline = moved_outline(
        roof.inputs.get(key).map_or(&[][..], Vec::as_slice),
        from,
        to,
    );
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| roof.inputs.get(&slabs::hole(n)))
        .map(|hole| moved_outline(hole, from, to))
        .collect();
    let unit = doc.state().unit.millimetres();
    roofs::solids(&outline, &holes, &roof.values, unit)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// While the corner is dragged, only the outline is checked, cheaply: no side of no length and no
/// two sides crossing in plan. The full build runs once, when the corner is let go.
fn roof_allows(
    doc: &Document,
    object: u64,
    key: &str,
    index: usize,
    to: Point,
) -> Result<(), String> {
    let from = outline_point(doc, object, key, index)?;
    let roof = doc
        .opo_object(object)
        .ok_or_else(|| "The roof is not there any more.".to_owned())?;
    let outline = moved_outline(
        roof.inputs.get(key).map_or(&[][..], Vec::as_slice),
        from,
        to,
    );
    outline_is_simple(&outline)
}

/// Whether an outline has no zero-length side and no two sides that cross in plan.
fn outline_is_simple(outline: &[Point]) -> Result<(), String> {
    let n = outline.len();
    if n < 3 {
        return Err("A roof needs at least three corners.".to_owned());
    }
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if a[0] == b[0] && a[1] == b[1] {
            return Err("A roof side has no length.".to_owned());
        }
    }
    for i in 0..n {
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let (c, d) = (outline[j], outline[(j + 1) % n]);
            if plan_cross(a, b, c, d) {
                return Err("A roof side crosses another.".to_owned());
            }
        }
    }
    Ok(())
}

/// Whether the plan segments ab and cd cross, strictly, with their ends on opposite sides.
fn plan_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// The roof's slope in degrees, as it is stored, or the default when it has none.
fn roof_slope(o: &OpoObject) -> f64 {
    o.values
        .get("slope")
        .and_then(Value::as_f64)
        .unwrap_or(roofs::DEFAULT_SLOPE)
}

fn set_roof_slope(o: &mut OpoObject, degrees: f64) {
    roofs::set_slope(&mut o.values, degrees);
}

/// A roof's slope: a grip above its outline, in degrees, typed or dragged, as an angle.
/// A roof's overhang: its eaves grip, in millimetres, stored in metres. Zero takes it away.
pub(crate) const ROOF_OVERHANG: ValueHandle = ValueHandle {
    name: "roof overhang grip",
    label: "Overhang",
    unit: " mm",
    decimals: 0,
    anchor: Anchor::First,
    up: false,
    along: 0.0,
    offset_mm: 0.0,
    px_per_1000: Some(1000.0),
    read: roof_overhang_mm,
    write: set_roof_overhang_mm,
    step: 10.0,
    min: 0.0,
    max: 2000.0,
    zero_allowed: true,
};

fn roof_overhang_mm(o: &OpoObject) -> f64 {
    o.values
        .get(curva_architecture::roof_overhang::OVERHANG_KEY)
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        * 1000.0
}

fn set_roof_overhang_mm(o: &mut OpoObject, mm: f64) {
    curva_architecture::roof_overhang::set_overhang(&mut o.values, mm / 1000.0);
}

const ROOF_SLOPE: ValueHandle = ValueHandle {
    name: "roof slope grip",
    label: "Slope",
    unit: "°",
    decimals: 1,
    anchor: Anchor::Middle,
    up: true,
    along: 0.0,
    offset_mm: 300.0,
    px_per_1000: Some(3000.0),
    read: roof_slope,
    write: set_roof_slope,
    step: 0.5,
    min: roofs::MIN_SLOPE,
    max: roofs::MAX_SLOPE,
    zero_allowed: false,
};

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
        self.paint_path_points(ui, Canvas { pane, rect, size }, object, kind, &points);
        self.paint_refusal(ui, rect);
        for (index, value) in kind.values.iter().enumerate() {
            if value.name == ROOF_OVERHANG.name {
                self.paint_eave_grips(ui, Canvas { pane, rect, size }, object, index, value, &points);
            } else {
                self.paint_value_handle(ui, Canvas { pane, rect, size }, object, index, value, &points);
            }
        }
    }

    /// Shows a refused point move's reason in one line, by the pointer.
    fn paint_refusal(&self, ui: &egui::Ui, rect: egui::Rect) {
        let Some(reason) = self
            .frames
            .object_point_drag
            .as_ref()
            .and_then(|d| d.refusal.as_ref())
        else {
            return;
        };
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        grips::dimension_text(
            &painter,
            pos + egui::vec2(12.0, -12.0),
            egui::Align2::LEFT_BOTTOM,
            reason,
            &grips::dimension_font(),
            grips::dimension_colour(ui),
        );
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
                    refusal: None,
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
                    current.refusal = None;
                }
            }
            Err(reason) => {
                if let Some(current) = self.frames.object_point_drag.as_mut() {
                    current.refusal = Some(reason);
                }
            }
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
    pub(crate) fn value_grip_place(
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
        let Canvas { pane, rect, size } = view;
        let unit_mm = self.doc.state().unit.millimetres();
        let Some(stored) = self.doc.opo_object(object).map(|o| (value.read)(o)) else {
            return;
        };
        let drag = self.frames.object_value_drag.clone();
        let dragging = drag.as_ref().is_some_and(|d| d.is(pane, object, index));
        let shown = drag
            .as_ref()
            .filter(|d| d.is(pane, object, index))
            .map_or(stored, |d| d.now);
        let at = |mm: f64| point_along(points, value, unit_mm, mm);
        let pos_mm = if value.tracks {
            shown + value.offset_mm
        } else {
            value.offset_mm
        };
        let placed =
            self.value_grip_place(view, at(pos_mm), at(pos_mm + 1000.0), value.px_per_1000);
        let Some((centre, per_metre)) = placed else {
            return;
        };
        if !dragging
            && self
                .doc
                .opo_object(object)
                .is_some_and(crate::member_dimensions::shows_dimensions)
        {
            self.paint_member_dimension(ui, pane, object, value, centre);
        }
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
        if dragging {
            grips::dimension_text(
                &painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &format!("{} {:.*}{}", value.label, value.decimals, shown, value.unit),
                &grips::dimension_font(),
                colour,
            );
        }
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

    /// A roof corner moved to a place the roof cannot be built from is refused, with a reason, and
    /// the outline keeps its corners: the handle stays where the last good shape was.
    #[test]
    fn a_roof_corner_that_breaks_the_outline_is_refused() {
        let mut doc = Document::default();
        let outline: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        let id = doc.add_opo(OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, outline.clone()));
        let refused = roof_mover(&mut doc, id, BOUNDARY, 2, [5000.0, 3500.0, 0.0]);
        assert!(
            refused.is_err(),
            "a skewed four-corner outline is no rectangle"
        );
        let kept = doc
            .opo_object(id)
            .and_then(|o| o.inputs.get(BOUNDARY))
            .cloned();
        assert_eq!(kept, Some(outline));
    }
}
