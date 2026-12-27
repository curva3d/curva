//! The grips of the one selected door or window in its wall: a slide grip that moves it along the
//! wall, stopped by the wall's ends and by the openings beside it, and two flip arrows, one for the
//! hinge side and one for the swing side. A slide is one undo step, and so is each flip.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::opening_dimensions::{bounds, width_mm};
use crate::opening_slide::commit_slide;
use crate::*;
use curva_architecture::builder::wall_near;
use curva_architecture::doors::is_opening;
use curva_document::opo::PATH;
use curva_kernel::Point;
use curva_viewport::CPlane;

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

/// The slide limits of an opening, in millimetres, for its centre: between the openings beside it
/// and the wall's ends. The host distance is the centre, in model units, as the door command writes
/// it; the openings beside it are (model centre, width in millimetres). The opening's left edge must
/// stay between the wall's start and the next opening's start, so the centre stays half a width in.
pub(crate) fn slide_limits(
    distance: f64,
    width_mm: f64,
    others: &[(f64, f64)],
    length: f64,
    unit_mm: f64,
) -> (f64, f64) {
    let others_mm: Vec<(f64, f64)> = others
        .iter()
        .map(|&(d, w)| (d * unit_mm - w / 2.0, w))
        .collect();
    let edge = distance * unit_mm - width_mm / 2.0;
    let (low, high) = bounds(edge, width_mm, &others_mm, length * unit_mm);
    let high = (high - width_mm).max(low);
    (low + width_mm / 2.0, high + width_mm / 2.0)
}

/// The slide limits of a stored opening, in millimetres, from the openings beside it on its wall.
fn slide_range(doc: &Document, id: u64, hosted: &Hosted, run: &Run) -> (f64, f64) {
    let others: Vec<(f64, f64)> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if o.id != id && is_opening(&x.opo_type) => {
                let host = x.host.as_ref().filter(|h| h.wall == hosted.wall)?;
                Some((host.distance, width_mm(x)?))
            }
            _ => None,
        })
        .collect();
    let length = run.length_mm / run.unit_mm;
    slide_limits(hosted.distance, hosted.width, &others, length, run.unit_mm)
}

/// How near a wall must be to the pointer when a slide ends for the opening to move onto it, in
/// millimetres.
const ACROSS_MM: f64 = 300.0;

/// Joins a door or window to another wall at `distance` (model units) along it, leaving its old
/// host: the wall picks up the opening when it is made again, as a door placed there would. Its
/// distance keeps it whole in the wall, as the door command does, and its flips stay as they were.
/// One undo step. False when the wall has no length.
fn move_to_wall(doc: &mut Document, id: u64, wall: u64, distance: f64, width_mm: f64) -> bool {
    let unit_mm = doc.state().unit.millimetres();
    let Some(run) = run_of(doc, wall, unit_mm) else {
        return false;
    };
    let length = run.length_mm / unit_mm;
    let margin = ((width_mm / 2.0 + 50.0) / unit_mm).min(length / 2.0);
    let at = distance.clamp(margin, length - margin);
    doc.edit_opo(id, |o| {
        if let Some(host) = o.host.as_mut() {
            host.wall = wall;
            host.distance = at;
        }
    });
    true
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
            .map_or(hosted.distance * run.unit_mm, |d| d.now);
        let middle = |mm: f64| point_on(run, mm);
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
        let (low, high) = slide_range(&self.doc, id, hosted, run);
        let clamp = move |v: f64| v.clamp(low, high);
        let slot: &mut Option<Drag<()>> = &mut self.frames.opening_slide_drag;
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            slot,
            &spot,
            hosted.distance * run.unit_mm,
            &clamp,
            None,
        ) {
            self.release_slide(ui, view, id, hosted, run, now);
        }
    }

    /// Ends a slide: onto the other wall under the pointer when there is one within reach, as one
    /// undo step, or along its own wall otherwise.
    fn release_slide(
        &mut self,
        ui: &egui::Ui,
        view: (usize, egui::Rect, [f64; 2]),
        id: u64,
        hosted: &Hosted,
        run: &Run,
        now_mm: f64,
    ) {
        let (pane, rect, size) = view;
        let pointer = ui.input(|i| i.pointer.interact_pos()).and_then(|pos| {
            let local = pos - rect.min;
            let level = CPlane {
                origin: run.start,
                ..CPlane::WORLD_XY
            };
            self.panes[pane].camera.plane_point(
                [f64::from(local.x), f64::from(local.y)],
                size,
                &level,
            )
        });
        let across = pointer
            .and_then(|p| wall_near(&self.doc, p, ACROSS_MM / run.unit_mm))
            .filter(|pick| pick.wall != hosted.wall);
        match across {
            Some(pick) => {
                move_to_wall(&mut self.doc, id, pick.wall, pick.distance, hosted.width);
            }
            None => {
                commit_slide(&mut self.doc, id, now_mm / run.unit_mm);
            }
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
            (
                "hinge flip",
                point_on(run, hosted.distance * run.unit_mm - hosted.width / 2.0),
                along,
            ),
            (
                "swing flip",
                point_on(run, hosted.distance * run.unit_mm),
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

    /// In a metre model the slide stops at the wall's ends and at the opening beside it, in
    /// millimetres, for the centre: the left edge is at least 0 and the right edge at most the next
    /// opening's start. A 0.9 m opening at 1 m has its centre between 450 and 2100 mm when another
    /// 0.9 m opening sits at 3 m, and between 450 and 4550 mm when nothing is beside it.
    #[test]
    fn a_slide_in_a_metre_model_stops_at_the_ends_and_the_opening_beside_it() {
        assert_eq!(
            slide_limits(1.0, 900.0, &[(3.0, 900.0)], 5.0, 1000.0),
            (450.0, 2100.0)
        );
        assert_eq!(slide_limits(1.0, 900.0, &[], 5.0, 1000.0), (450.0, 4550.0));
    }

    /// In a millimetre model the same stop rule holds.
    #[test]
    fn a_slide_in_a_millimetre_model_stops_at_the_same_places() {
        assert_eq!(
            slide_limits(1000.0, 900.0, &[(3000.0, 900.0)], 5000.0, 1.0),
            (450.0, 2100.0)
        );
    }
    /// A door moved across to another wall leaves its old host and joins the new one at the
    /// distance given, kept whole in the wall: it is never nearer the wall's end than half its width
    /// and 50 mm.
    #[test]
    fn a_door_moved_across_joins_the_other_wall_and_stays_whole() {
        let mut doc = Document::default();
        let unit_mm = doc.state().unit.millimetres();
        let wall_a = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0 / unit_mm, 0.0, 0.0]]),
        );
        let wall_b = doc.add_opo(OpoObject::new("IfcWall").with_input(
            PATH,
            vec![
                [0.0, 3000.0 / unit_mm, 0.0],
                [5000.0 / unit_mm, 3000.0 / unit_mm, 0.0],
            ],
        ));
        let door =
            doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall_a, 1000.0 / unit_mm)));
        assert!(move_to_wall(&mut doc, door, wall_b, 0.0, 900.0));
        let host = doc
            .opo_object(door)
            .and_then(|o| o.host.clone())
            .expect("the door keeps a host");
        assert_eq!(host.wall, wall_b);
        assert!(
            (host.distance - 500.0 / unit_mm).abs() < 1e-9,
            "clamped to half width and 50 mm"
        );
    }
}
