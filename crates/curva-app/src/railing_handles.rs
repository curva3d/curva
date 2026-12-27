//! The handles of the one selected railing, in the view: a height grip above its first post and a
//! post grip beside it. Each is dragged, or typed over with digits while held, as a wall's height
//! is: the value is written as one undo step on release, and Escape leaves the railing as it was.
//!
//! A railing's path points are not drawn here: they are the picked points of the object, which the
//! points display (F10) shows and moves through the same grip code as every other path.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::railings::{height_mm, post_size_mm};
use curva_document::opo::PATH;
use curva_kernel::Point;
use serde_json::json;

/// How far along the railing, in millimetres, the post grip sits from its first post.
const POST_OFFSET_MM: f64 = 300.0;
/// The height steps by this much, in millimetres, as the drag goes.
const HEIGHT_STEP: f64 = 10.0;
/// The post width steps by this much, in millimetres, as the drag goes.
const POST_STEP: f64 = 5.0;

/// Which value of the railing a grip sets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum RailingGrip {
    Height,
    Post,
}

/// A railing grip being dragged.
pub(crate) type RailingDrag = Drag<RailingGrip>;

/// A railing's first post and its stored values, as the handles read them.
struct RailingSpot {
    /// The first point of the path, at the railing's base.
    first: Point,
    /// The unit normal of the first segment in plan, pointing to the railing's left.
    normal: [f64; 2],
    height_mm: f64,
    post_mm: f64,
}

/// The first post and the stored values of a railing with two path points, or None for anything else.
fn railing_spot(doc: &Document, rail: u64) -> Option<RailingSpot> {
    let object = doc
        .opo_object(rail)
        .filter(|o| o.opo_type.starts_with("railing"))?;
    let path = object.inputs.get(PATH)?;
    let (first, second) = (*path.first()?, *path.get(1)?);
    let (dx, dy) = (second[0] - first[0], second[1] - first[1]);
    let len = dx.hypot(dy);
    if len <= f64::EPSILON {
        return None;
    }
    Some(RailingSpot {
        first,
        normal: [-dy / len, dx / len],
        height_mm: height_mm(&object.values),
        post_mm: post_size_mm(&object.values),
    })
}

/// One grip as it is drawn: where, how far a metre moves it on screen, and what it sets.
struct RailingGripDraw {
    key: RailingGrip,
    name: &'static str,
    centre: egui::Pos2,
    per_metre: egui::Vec2,
    colour: egui::Color32,
    stored_mm: f64,
    step: f64,
    label: String,
}

impl Curva {
    /// Draws the height and post grips of the one selected railing, and runs their drags. Nothing
    /// is drawn for no selection, several objects or an object that is not a railing.
    pub(crate) fn paint_railing_handles(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.railing_drag = None;
            return;
        };
        let rail = *only;
        let Some(spot) = railing_spot(&self.doc, rail) else {
            return;
        };
        // Escape ends a drag and leaves the railing as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.railing_drag = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self.frames.railing_drag.clone();
        let shown = |key: RailingGrip, stored: f64| {
            drag.as_ref()
                .filter(|d| d.is(pane, rail, key))
                .map_or(stored, |d| d.now)
        };
        let height = shown(RailingGrip::Height, spot.height_mm);
        let post = shown(RailingGrip::Post, spot.post_mm);
        let drawn = {
            let camera = &self.panes[pane].camera;
            let screen = |p: Point| {
                camera
                    .project(p, size)
                    .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
            };
            railing_grips(ui, &spot, unit_mm, (height, post), &screen)
        };
        let painter = grips::handle_painter(ui, rect);
        for grip in &drawn {
            railing_grip(
                ui,
                &painter,
                &mut self.frames.railing_drag,
                &mut self.doc,
                rail,
                pane,
                grip,
            );
        }
    }
}

/// A point `along` millimetres from the first post and `mm` above its base, in model units.
fn point_at(spot: &RailingSpot, unit_mm: f64, mm: f64, along: f64) -> Point {
    let k = 1.0 / unit_mm;
    [
        spot.first[0] + spot.normal[0] * along * k,
        spot.first[1] + spot.normal[1] * along * k,
        spot.first[2] + mm * k,
    ]
}

/// The height and post grips of a railing at the values shown, as they sit on screen.
fn railing_grips(
    ui: &egui::Ui,
    spot: &RailingSpot,
    unit_mm: f64,
    shown: (f64, f64),
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
) -> Vec<RailingGripDraw> {
    let (height, post) = shown;
    let colour = grips::dimension_colour(ui);
    let at = |mm: f64, along: f64| point_at(spot, unit_mm, mm, along);
    let mut drawn = Vec::new();
    // The height grip: up from the top of the first post.
    if let (Some(c), Some(u)) = (screen(at(height, 0.0)), screen(at(height + 1000.0, 0.0))) {
        drawn.push(RailingGripDraw {
            key: RailingGrip::Height,
            name: "railing height grip",
            centre: c,
            per_metre: u - c,
            colour,
            stored_mm: spot.height_mm,
            step: HEIGHT_STEP,
            label: format!("Height {height:.0} mm"),
        });
    }
    // The post grip: beside the top, across the railing.
    if let (Some(c), Some(u)) = (
        screen(at(height, POST_OFFSET_MM)),
        screen(at(height, POST_OFFSET_MM + 1000.0)),
    ) {
        drawn.push(RailingGripDraw {
            key: RailingGrip::Post,
            name: "railing post grip",
            centre: c,
            per_metre: u - c,
            colour,
            stored_mm: spot.post_mm,
            step: POST_STEP,
            label: format!("Post {post:.0} mm"),
        });
    }
    drawn
}

/// Draws one railing grip, runs its drag and writes the value it ends at, as one undo step.
fn railing_grip(
    ui: &egui::Ui,
    painter: &egui::Painter,
    slot: &mut Option<RailingDrag>,
    doc: &mut Document,
    rail: u64,
    pane: usize,
    grip: &RailingGripDraw,
) {
    let spot = GripSpot {
        name: grip.name,
        pane,
        object: rail,
        key: grip.key,
        drawn: grip.centre,
        per_metre: grip.per_metre,
        colour: grip.colour,
        signed: false,
        handle: true,
        label: false,
    };
    let dragging = slot.as_ref().is_some_and(|d| d.is(pane, rail, grip.key));
    let step = grip.step;
    let clamp = move |mm: f64| ((mm / step).round() * step).max(step);
    if let Some(now) = grip_drag::run_grip(ui, painter, slot, &spot, grip.stored_mm, &clamp, None) {
        let field = match grip.key {
            RailingGrip::Height => "height",
            RailingGrip::Post => "post_size",
        };
        let metres = now / 1000.0;
        doc.edit_opo(rail, |r| {
            r.values.insert(field.to_owned(), json!(metres));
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
