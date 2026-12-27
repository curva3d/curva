//! The grips of the one selected door or window in its wall: a slide grip that moves it along the
//! wall, stopped by the wall's ends and by the openings beside it, and two flip arrows, one for the
//! hinge side and one for the swing side. A slide is one undo step, and so is each flip.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::opening_dimensions::{bounds, others_in, width_mm};
use crate::opening_slide::commit_slide;
use crate::*;
use curva_architecture::doors::is_opening;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The arrows' length on screen, in points.
const ARROW_PX: f32 = 18.0;

/// A door or window in its wall, as the grips read it. Distances and widths are in millimetres.
#[derive(Clone, Copy)]
pub(crate) struct Hosted {
    pub(crate) wall: u64,
    pub(crate) distance: f64,
    pub(crate) width: f64,
    pub(crate) hinge_flipped: bool,
    pub(crate) swing_flipped: bool,
}

/// A wall's straight run: its start, its unit direction in plan, and its length in millimetres.
struct Run {
    start: Point,
    unit: [f64; 2],
    length_mm: f64,
    unit_mm: f64,
}

/// The point `mm` along a run from its start, in model units.
fn point_on(run: &Run, mm: f64) -> Point {
    let k = mm / run.unit_mm;
    [
        run.start[0] + run.unit[0] * k,
        run.start[1] + run.unit[1] * k,
        run.start[2],
    ]
}

/// The run of a wall, from its first point to its last, or None for a wall with no length.
fn run_of(doc: &Document, wall: u64, unit_mm: f64) -> Option<Run> {
    let path = doc.opo_object(wall)?.inputs.get(PATH)?;
    let (a, b) = (*path.first()?, *path.last()?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    (len > f64::EPSILON).then(|| Run {
        start: a,
        unit: [dx / len, dy / len],
        length_mm: len * unit_mm,
        unit_mm,
    })
}

/// The door or window that is selected, as its host, or None for anything else.
fn hosted_of(doc: &Document, id: u64) -> Option<Hosted> {
    let object = doc.opo_object(id).filter(|o| is_opening(&o.opo_type))?;
    let host = object.host.as_ref()?;
    Some(Hosted {
        wall: host.wall,
        distance: host.distance,
        width: width_mm(object)?,
        hinge_flipped: host.hinge_flipped,
        swing_flipped: host.swing_flipped,
    })
}

/// The slide range of an opening: its distance from the wall's start, between the openings beside
/// it and the wall's ends. The lower bound is the left edge, and the upper one the right edge less
/// the width, so the grip's value is the opening's left edge in millimetres.
pub(crate) fn slide_range(doc: &Document, id: u64, hosted: &Hosted, length_mm: f64) -> (f64, f64) {
    let others = others_in(doc, hosted.wall, id);
    let (left, right) = bounds(hosted.distance, hosted.width, &others, length_mm);
    (left, (right - hosted.width).max(left))
}

impl Curva {
    /// Draws the slide grip and the flip arrows of the one selected door or window, and runs the
    /// slide. Nothing is drawn for no selection, several objects or anything else.
    pub(crate) fn paint_opening_grips(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.opening_slide_drag = None;
            return;
        };
        let id = *only;
        let Some(hosted) = hosted_of(&self.doc, id) else {
            return;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.opening_slide_drag = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let Some(run) = run_of(&self.doc, hosted.wall, unit_mm) else {
            return;
        };
        self.paint_slide_grip(ui, (pane, rect, size), id, &hosted, &run);
        self.paint_flip_arrows(ui, (pane, rect, size), id, &hosted, &run);
    }

    /// A screen point of a model point in a pane, or None when it is not in view.
    fn screen_of(&self, view: (usize, egui::Rect, [f64; 2]), p: Point) -> Option<egui::Pos2> {
        let (pane, rect, size) = view;
        self.panes[pane]
            .camera
            .project(p, size)
            .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
    }

    /// The slide grip at the opening's middle, dragged along the wall or typed, and kept between
    /// the openings beside it and the wall's ends.
    fn paint_slide_grip(
        &mut self,
        ui: &egui::Ui,
        view: (usize, egui::Rect, [f64; 2]),
        id: u64,
        hosted: &Hosted,
        run: &Run,
    ) {
        let pane = view.0;
        let drag = self.frames.opening_slide_drag.clone();
        let shown = drag
            .as_ref()
            .filter(|d| d.is(pane, id, ()))
            .map_or(hosted.distance, |d| d.now);
        let middle = |mm: f64| point_on(run, mm + hosted.width / 2.0);
        let (Some(centre), Some(far)) = (
            self.screen_of(view, middle(shown)),
            self.screen_of(view, middle(shown + 1000.0)),
        ) else {
            return;
        };
        let painter = grips::handle_painter(ui, view.1);
        let spot = GripSpot {
            name: "opening slide grip",
            pane,
            object: id,
            key: (),
            drawn: centre,
            per_metre: far - centre,
            colour: grips::dimension_colour(ui),
            signed: false,
            handle: true,
            label: false,
        };
        let (low, high) = slide_range(&self.doc, id, hosted, run.length_mm);
        let clamp = move |v: f64| v.clamp(low, high);
        let slot: &mut Option<Drag<()>> = &mut self.frames.opening_slide_drag;
        if let Some(now) =
            grip_drag::run_grip(ui, &painter, slot, &spot, hosted.distance, &clamp, None)
        {
            commit_slide(&mut self.doc, id, now);
        }
    }

    /// The two flip arrows: the hinge side at the opening's left edge, along the wall, and the swing
    /// side at its middle, across the wall. A click flips that side, as one undo step.
    fn paint_flip_arrows(
        &mut self,
        ui: &egui::Ui,
        view: (usize, egui::Rect, [f64; 2]),
        id: u64,
        hosted: &Hosted,
        run: &Run,
    ) {
        let painter = grips::handle_painter(ui, view.1);
        let colour = grips::dimension_colour(ui);
        let across = [-run.unit[1], run.unit[0], 0.0];
        let along = [run.unit[0], run.unit[1], 0.0];
        let arrows = [
            ("hinge flip", point_on(run, hosted.distance), along),
            (
                "swing flip",
                point_on(run, hosted.distance + hosted.width / 2.0),
                across,
            ),
        ];
        for (name, at, dir) in arrows {
            let Some(origin) = self.screen_of(view, at) else {
                continue;
            };
            let Some(far) = self.screen_of(
                view,
                [
                    at[0] + dir[0] * 1000.0 / run.unit_mm,
                    at[1] + dir[1] * 1000.0 / run.unit_mm,
                    at[2],
                ],
            ) else {
                continue;
            };
            let step = (far - origin).normalized() * ARROW_PX;
            painter.arrow(origin, step, egui::Stroke::new(1.5, colour));
            let reach =
                egui::Rect::from_center_size(origin, egui::Vec2::splat(crate::ui_kit::REACH_PX));
            let response = ui.interact(reach, ui.id().with((name, id)), egui::Sense::click());
            if response.clicked() {
                self.doc.edit_opo(id, |o| {
                    if let Some(host) = o.host.as_mut() {
                        if name == "hinge flip" {
                            host.hinge_flipped = !host.hinge_flipped;
                        } else {
                            host.swing_flipped = !host.swing_flipped;
                        }
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slide stops at the wall's ends and at the opening beside it: the left edge may go no lower
    /// than the wall's start, and the right edge no further than the next opening's start.
    #[test]
    fn a_slide_stops_at_the_wall_ends_and_the_opening_beside_it() {
        assert_eq!(
            bounds(1000.0, 900.0, &[(3000.0, 900.0)], 5000.0),
            (0.0, 3000.0)
        );
        assert_eq!(bounds(1000.0, 900.0, &[], 5000.0), (0.0, 5000.0));
    }
}
