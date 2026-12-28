//! The slide grip of the one selected door or window: a grip on its middle, at mid height, that is
//! dragged along its wall or typed over with a distance in millimetres. It ends on release as one
//! undo step, and Escape leaves the opening where it was. The middle keeps to the straight run of
//! wall the opening stands on (`fitted_distance`, as the placement does) and stops at the edge of
//! the openings beside it, on the same side as the drag began.

use crate::grip_drag::{self, GripSpot};
use crate::opening_dimensions::{height_mm, others_in, sill_mm, width_mm};
use crate::opening_slide::commit_slide;
use crate::*;
use curva_architecture::doors::is_opening;
use curva_document::blocks::Placement;
use curva_document::opo::{PATH, fitted_distance, host_frame};
use curva_kernel::Point;

/// The limits, in millimetres, of an opening's middle along its wall when the drag began at
/// `start_mm`: its own edges clear of the openings on the same side of it. `others` are the other
/// openings' middles and widths in millimetres. None when there is no room on the wall.
pub(crate) fn neighbour_limits(start_mm: f64, width_mm: f64, others: &[(f64, f64)]) -> (f64, f64) {
    let half = width_mm / 2.0;
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for &(middle, width) in others {
        if middle < start_mm {
            low = low.max(middle + width / 2.0 + half);
        } else {
            high = high.min(middle - width / 2.0 - half);
        }
    }
    (low, high)
}

/// Where the opening stands: its middle on the wall in millimetres, the wall's direction there
/// and the height of its middle above the floor, in model units.
struct Frame {
    origin: Point,
    along: [f64; 2],
    middle_z: f64,
}

fn frame_of(doc: &Document, id: u64, unit_mm: f64) -> Option<Frame> {
    let opening = doc.opo_object(id).filter(|o| is_opening(&o.opo_type))?;
    let host = opening.host?;
    let path = opening_path(doc, host.wall)?;
    let placement: Placement = host_frame(&path, &host)?;
    let along = [placement[0][0], placement[0][1]];
    let origin = [placement[3][0], placement[3][1], placement[3][2]];
    let middle = (sill_mm(opening)? + height_mm(opening)? / 2.0) / unit_mm;
    Some(Frame {
        origin,
        along,
        middle_z: middle,
    })
}

fn opening_path(doc: &Document, wall: u64) -> Option<Vec<Point>> {
    let path = doc.opo_object(wall)?.inputs.get(PATH)?.clone();
    (path.len() >= 2).then_some(path)
}

/// The middle a drag may take, in millimetres: the run's limit for the middle, then the openings
/// beside it, so the opening stays whole inside its run and clear of the others.
fn clamped_mm(doc: &Document, id: u64, start_mm: f64, wanted_mm: f64) -> f64 {
    let Some(opening) = doc.opo_object(id) else {
        return start_mm;
    };
    let Some(host) = opening.host else {
        return start_mm;
    };
    let unit_mm = doc.state().unit.millimetres();
    let Some(path) = opening_path(doc, host.wall) else {
        return start_mm;
    };
    let on_run = fitted_distance(&path, opening, unit_mm, wanted_mm / unit_mm) * unit_mm;
    let Some(width) = width_mm(opening) else {
        return start_mm;
    };
    // `others_in` gives each other opening's start edge and width in millimetres; the limits
    // work from each middle.
    let others: Vec<(f64, f64)> = others_in(doc, host.wall, id)
        .into_iter()
        .map(|(edge, w)| (edge + w / 2.0, w))
        .collect();
    let (low, high) = neighbour_limits(start_mm, width, &others);
    if low > high {
        return start_mm;
    }
    on_run.clamp(low, high)
}

impl Curva {
    /// Draws the slide grip of the one selected opening and runs its drag. Escape ends the drag
    /// and keeps the opening where it was.
    pub(crate) fn paint_opening_slide(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return;
        };
        let id = *id;
        let unit_mm = self.doc.state().unit.millimetres();
        let Some(frame) = frame_of(&self.doc, id, unit_mm) else {
            return;
        };
        let Some(opening) = self.doc.opo_object(id) else {
            return;
        };
        let Some(host) = opening.host else {
            return;
        };
        let value = host.distance * unit_mm;
        let shown = self
            .frames
            .slide_drag
            .as_ref()
            .filter(|d| d.is(pane, id, ()))
            .map_or(value, |d| d.now);
        let at = |mm: f64| -> Point {
            let along = (mm - value) / unit_mm;
            [
                frame.origin[0] + frame.along[0] * along,
                frame.origin[1] + frame.along[1] * along,
                frame.origin[2] + frame.middle_z,
            ]
        };
        let camera = &self.panes[pane].camera;
        let screen = |p: Point| {
            camera
                .project(p, size)
                .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
        };
        let (Some(drawn), Some(up)) = (screen(at(shown)), screen(at(shown + 1000.0))) else {
            return;
        };
        let spot = GripSpot {
            name: "opening slide",
            pane,
            object: id,
            key: (),
            drawn,
            per_metre: up - drawn,
            colour: theme::HANDLE,
            signed: false,
            handle: true,
            label: true,
            unit: self.doc.state().unit,
        };
        let clamp = |mm: f64| clamped_mm(&self.doc, id, value, mm);
        let painter = crate::ui_kit::clipped_painter(ui, rect);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.slide_drag,
            &spot,
            value,
            &clamp,
            None,
        ) {
            commit_slide(&mut self.doc, id, now / unit_mm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    #[test]
    fn an_opening_stops_at_the_opening_beside_it_on_its_side() {
        // A 900 mm opening at 2000 mm, another at 4000 mm: from 2000 the right limit is 3550 mm and
        // the left limit is the far end, as nothing lies before it.
        let others = [(4000.0, 900.0)];
        let (low, high) = neighbour_limits(2000.0, 900.0, &others);
        assert!(low.is_infinite() && low < 0.0);
        assert_eq!(high, 3100.0);
    }

    #[test]
    fn an_opening_before_the_start_bounds_it_from_below() {
        // The opening beside it at 1000 mm, 900 wide, ends at 1450 mm: this one's middle must be at
        // least 450 mm past that edge, so 1900 mm, and its own half width is already in that figure.
        let others = [(1000.0, 900.0)];
        let (low, high) = neighbour_limits(2500.0, 900.0, &others);
        assert_eq!(low, 1900.0);
        assert!(high.is_infinite() && high > 0.0);
    }

    #[test]
    fn a_slide_in_a_metre_model_stops_inside_the_wall_and_at_the_opening_beside_it() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        // A 5 m wall of one run, a 0.9 m opening at 1 m, and another at 3 m.
        let wall = doc.add_opo(
            OpoObject::new(curva_architecture::walls::WALL_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]),
        );
        let opening = |distance: f64| {
            let mut door = OpoObject::new(curva_architecture::doors::DOOR_TYPE)
                .hosted(curva_document::opo::Host::new(wall, distance));
            door.values
                .insert("nominal_width".to_owned(), serde_json::json!(0.9));
            door
        };
        let first = doc.add_opo(opening(1.0));
        let _second = doc.add_opo(opening(3.0));
        doc.refresh_history();
        // Asked to go past the second opening, it stops at its near edge less half a width.
        let stopped = clamped_mm(&doc, first, 1000.0, 4000.0);
        assert!((stopped - 2100.0).abs() < 1e-6, "{stopped}");
        // Asked to go before the wall's start, it stops at half a width from the start.
        let at_start = clamped_mm(&doc, first, 1000.0, -500.0);
        assert!((at_start - 450.0).abs() < 1e-6, "{at_start}");
    }
}
