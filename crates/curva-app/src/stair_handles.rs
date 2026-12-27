//! The handles of the one selected stair, in the view: a height grip above its last point and a
//! width grip beside its first. Each is dragged, or typed over with digits while held, as a wall's
//! height is: the value is written as one undo step on release, and Escape leaves the stair as it
//! was.
//!
//! A stair's path points are not drawn here: they are the picked points of the object, which the
//! points display (F10) shows and moves through the same grip code as every other path.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::stairs::is_stair;
use curva_document::opo::PATH;
use curva_kernel::Point;
use serde_json::{Value, json};

/// How far beside the first point, in millimetres, the width grip sits.
const WIDTH_OFFSET_MM: f64 = 300.0;
/// The height steps by this much, in millimetres, as the drag goes.
const HEIGHT_STEP: f64 = 10.0;
/// The width steps by this much, in millimetres, as the drag goes.
const WIDTH_STEP: f64 = 5.0;

/// Which value of the stair a grip sets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum StairGrip {
    Height,
    Width,
}

/// A stair grip being dragged.
pub(crate) type StairDrag = Drag<StairGrip>;

/// A stair's ends and stored values, as the handles read them.
struct StairSpot {
    /// The first point of the path, at the stair's base.
    first: Point,
    /// The last point of the path.
    last: Point,
    /// The unit normal of the first segment in plan, pointing to the stair's left.
    normal: [f64; 2],
    rise_mm: f64,
    width_mm: f64,
}

/// The ends and stored values of a stair with two path points, or None for anything else.
fn stair_spot(doc: &Document, stair: u64) -> Option<StairSpot> {
    let object = doc.opo_object(stair).filter(|o| is_stair(&o.opo_type))?;
    let path = object.inputs.get(PATH)?;
    let (first, second) = (*path.first()?, *path.get(1)?);
    let last = *path.last()?;
    let (dx, dy) = (second[0] - first[0], second[1] - first[1]);
    let len = dx.hypot(dy);
    if len <= f64::EPSILON {
        return None;
    }
    Some(StairSpot {
        first,
        last,
        normal: [-dy / len, dx / len],
        rise_mm: object
            .values
            .get("rise_value")
            .and_then(Value::as_f64)
            .map_or(3000.0, |m| m * 1000.0),
        width_mm: object
            .values
            .get("width")
            .and_then(Value::as_f64)
            .map_or(1000.0, |m| m * 1000.0),
    })
}

/// A point of the stair `along` millimetres from `base` across its width and `up` millimetres
/// above it, in model units.
fn offset(spot: &StairSpot, base: Point, unit_mm: f64, along: f64, up: f64) -> Point {
    let k = 1.0 / unit_mm;
    [
        base[0] + spot.normal[0] * along * k,
        base[1] + spot.normal[1] * along * k,
        base[2] + up * k,
    ]
}

/// One grip as it is drawn: where, how far a metre moves it on screen, and what it sets.
struct StairGripDraw {
    key: StairGrip,
    name: &'static str,
    centre: egui::Pos2,
    per_metre: egui::Vec2,
    colour: egui::Color32,
    stored_mm: f64,
    step: f64,
    label: String,
}

impl Curva {
    /// Draws the height and width grips of the one selected stair, and runs their drags. Nothing is
    /// drawn for no selection, several objects or an object that is not a stair.
    pub(crate) fn paint_stair_handles(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.stair_drag = None;
            return;
        };
        let stair = *only;
        let Some(spot) = stair_spot(&self.doc, stair) else {
            return;
        };
        // Escape ends a drag and leaves the stair as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.stair_drag = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self.frames.stair_drag.clone();
        let shown = |key: StairGrip, stored: f64| {
            drag.as_ref()
                .filter(|d| d.is(pane, stair, key))
                .map_or(stored, |d| d.now)
        };
        let rise = shown(StairGrip::Height, spot.rise_mm);
        let width = shown(StairGrip::Width, spot.width_mm);
        let drawn = {
            let camera = &self.panes[pane].camera;
            let screen = |p: Point| {
                camera
                    .project(p, size)
                    .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
            };
            stair_grips(ui, &spot, unit_mm, (rise, width), &screen)
        };
        let painter = grips::handle_painter(ui, rect);
        for grip in &drawn {
            stair_grip(
                ui,
                &painter,
                &mut self.frames.stair_drag,
                &mut self.doc,
                stair,
                pane,
                grip,
            );
        }
    }
}

/// The height and width grips of a stair at the values shown, as they sit on screen.
fn stair_grips(
    ui: &egui::Ui,
    spot: &StairSpot,
    unit_mm: f64,
    shown: (f64, f64),
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
) -> Vec<StairGripDraw> {
    let (rise, width) = shown;
    let colour = grips::dimension_colour(ui);
    let mut drawn = Vec::new();
    // The height grip: up from the last point, by the rise.
    let top = |up: f64| offset(spot, spot.last, unit_mm, 0.0, up);
    if let (Some(c), Some(u)) = (screen(top(rise)), screen(top(rise + 1000.0))) {
        drawn.push(StairGripDraw {
            key: StairGrip::Height,
            name: "stair height grip",
            centre: c,
            per_metre: u - c,
            colour,
            stored_mm: spot.rise_mm,
            step: HEIGHT_STEP,
            label: format!("Height {rise:.0} mm"),
        });
    }
    // The width grip: beside the first point, across the stair.
    let beside = |along: f64| offset(spot, spot.first, unit_mm, along, 0.0);
    if let (Some(c), Some(u)) = (
        screen(beside(WIDTH_OFFSET_MM)),
        screen(beside(WIDTH_OFFSET_MM + 1000.0)),
    ) {
        drawn.push(StairGripDraw {
            key: StairGrip::Width,
            name: "stair width grip",
            centre: c,
            per_metre: u - c,
            colour,
            stored_mm: spot.width_mm,
            step: WIDTH_STEP,
            label: format!("Width {width:.0} mm"),
        });
    }
    drawn
}

/// Draws one stair grip, runs its drag and writes the value it ends at, as one undo step.
fn stair_grip(
    ui: &egui::Ui,
    painter: &egui::Painter,
    slot: &mut Option<StairDrag>,
    doc: &mut Document,
    stair: u64,
    pane: usize,
    grip: &StairGripDraw,
) {
    let spot = GripSpot {
        name: grip.name,
        pane,
        object: stair,
        key: grip.key,
        drawn: grip.centre,
        per_metre: grip.per_metre,
        colour: grip.colour,
        signed: false,
        handle: true,
        label: false,
    };
    let dragging = slot.as_ref().is_some_and(|d| d.is(pane, stair, grip.key));
    let step = grip.step;
    let clamp = move |mm: f64| ((mm / step).round() * step).max(step);
    if let Some(now) = grip_drag::run_grip(ui, painter, slot, &spot, grip.stored_mm, &clamp, None) {
        let metres = now / 1000.0;
        doc.edit_opo(stair, |s| match grip.key {
            StairGrip::Height => {
                s.values.insert("rise_mode".to_owned(), json!("value"));
                s.values.insert("rise_value".to_owned(), json!(metres));
            }
            StairGrip::Width => {
                // A walkline stair takes its width as the two sides of its line, so both halves
                // follow the whole.
                s.values.insert("width".to_owned(), json!(metres));
                s.values
                    .insert("left_width".to_owned(), json!(metres / 2.0));
                s.values
                    .insert("right_width".to_owned(), json!(metres / 2.0));
            }
        });
    }
    if dragging {
        grips::dimension_text(
            painter,
            grip.centre + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            &grip.label,
            &grips::dimension_font(),
            grip.colour,
        );
    }
}
