//! Sliding a selected door or window along its wall, by three grips on its base: left end, middle
//! and right end.
//!
//! A drag moves the opening along the wall: the grip follows the pointer's movement along the
//! wall, or snaps to a point on the wall's line when the snap is on. The opening stays between the
//! neighbouring openings and the wall's ends. Typing a number while the grip is held sets the
//! distance from the wall's first point to the opening's start, in millimetres; Backspace removes
//! a digit. Release commits the move as one undo step. Escape ends the drag and leaves the opening
//! where it was.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::doors::is_opening;
use curva_document::Document;
use curva_kernel::Point;

/// `mm` kept between `lo` and `hi`, where `hi` is never below `lo`.
fn keep(mm: f64, lo: f64, hi: f64) -> f64 {
    mm.max(lo).min(hi.max(lo))
}

/// Where the grip goes while the pointer moves by `offset` on screen: the start, moved by the
/// movement along the wall, which is `per_metre` on screen for each 1000 mm. None for a wall with
/// no length on screen.
#[cfg(test)]
pub(crate) fn dragged(
    start: f64,
    offset: egui::Vec2,
    per_metre: egui::Vec2,
    lo: f64,
    hi: f64,
) -> Option<f64> {
    let along = per_metre.length_sq();
    (along > f32::EPSILON).then(|| {
        keep(
            start + 1000.0 * f64::from(offset.dot(per_metre)) / f64::from(along),
            lo,
            hi,
        )
    })
}

/// Where the opening goes when its grip, `from_start` mm from the opening's left end, snaps to
/// `hit`: the grip takes the hit's place along the wall, measured from the wall's first point `a`
/// in the direction `u`.
pub(crate) fn snapped_distance(
    hit: Point,
    a: Point,
    u: [f64; 2],
    from_start: f64,
    lo: f64,
    hi: f64,
) -> f64 {
    let along = (hit[0] - a[0]) * u[0] + (hit[1] - a[1]) * u[1];
    keep(along - from_start, lo, hi)
}

/// The distance a typed number gives, kept on the wall; None when it is not a number.
#[cfg(test)]
pub(crate) fn typed(text: &str, lo: f64, hi: f64) -> Option<f64> {
    text.parse::<f64>()
        .ok()
        .filter(|mm| mm.is_finite())
        .map(|mm| keep(mm, lo, hi))
}

/// Puts an opening at `distance` along its wall, as one undo step. False when the object is not
/// an opening in a wall.
pub(crate) fn commit_slide(doc: &mut Document, id: u64, distance: f64) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| is_opening(&o.opo_type) && o.host.is_some())
    {
        return false;
    }
    doc.edit_opo(id, |o| {
        if let Some(host) = o.host.as_mut() {
            host.distance = distance;
        }
    });
    true
}

/// A slide being dragged: the opening's grip, where it began, where it is now and what is typed.
pub(crate) type SlideDrag = Drag<usize>;

/// The opening's wall and its room to slide: the wall's first point `a` and its end `b`, the unit
/// direction `u`, the opening's width and distance now, and its lowest and highest distance.
struct Frame {
    a: Point,
    b: Point,
    u: [f64; 2],
    width: f64,
    distance: f64,
    lo: f64,
    hi: f64,
}

/// The frame of an opening in a wall with a length; None for anything else.
fn slide_frame(doc: &Document, id: u64) -> Option<Frame> {
    let opening = doc.opo_object(id).filter(|o| is_opening(&o.opo_type))?;
    let host = opening.host?;
    let width = crate::opening_dimensions::width_mm(doc, opening)?;
    let ends = crate::wall_edit::corners(doc, host.wall);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let length = crate::wall_dimensions::plan_length(*a, *b);
    if length <= f64::EPSILON {
        return None;
    }
    let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let others = crate::opening_dimensions::others_in(doc, host.wall, id);
    let (left, right) = crate::opening_dimensions::bounds(host.distance, width, &others, length);
    Some(Frame {
        a: *a,
        b: *b,
        u,
        width,
        distance: host.distance,
        lo: left,
        hi: (right - width).max(left),
    })
}

impl Curva {
    /// Draws the three base grips of the one selected opening, and slides it by their drags.
    pub(crate) fn paint_opening_slide(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            self.frames.slide_drag = None;
            return;
        };
        let id = *id;
        let Some(frame) = slide_frame(&self.doc, id) else {
            return;
        };
        let (a, b, u, width, lo, hi) = (frame.a, frame.b, frame.u, frame.width, frame.lo, frame.hi);
        // Escape ends a slide and leaves the opening where it was.
        cancel_on_escape(ui, &mut self.frames.slide_drag, pane, id);
        let shown = shown_distance(self.frames.slide_drag.as_ref(), pane, id, frame.distance);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        // The wall's own ends on screen: a wall too small shows no grips.
        if wall_too_small(&screen, a, b) {
            return;
        }
        let along_wall = |d: f64| -> Point { [a[0] + u[0] * d, a[1] + u[1] * d, a[2]] };
        let centre_mm = shown + width / 2.0;
        let (Some(centre), Some(one_metre)) = (
            screen(along_wall(centre_mm)),
            screen(along_wall(centre_mm + 1000.0)),
        ) else {
            return;
        };
        // Screen movement for 1000 mm along the wall, so the pointer's movement reads as distance.
        let per_metre = one_metre - centre;
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        // Three grips along the opening's base: its left end, its middle and its right end. Each
        // one slides the opening by the same drag, as VisualARQ's base points move it.
        for (index, from_start) in [0.0, width / 2.0, width].into_iter().enumerate() {
            let Some(at) = screen(along_wall(shown + from_start)) else {
                continue;
            };
            let spot = slide_spot(pane, id, index, at, per_metre, colour);
            let clamp = |mm: f64| keep(mm, lo, hi);
            // A pointer on a snap point takes that point's place along the wall, as the scene's own
            // snap does. Alt turns snapping off.
            let snap = |cursor: egui::Pos2| -> Option<f64> {
                if ui.input(|i| i.modifiers.alt) {
                    return None;
                }
                let local = [cursor.x - rect.min.x, cursor.y - rect.min.y].map(f64::from);
                self.outlines
                    .snap(camera, local, size, &self.snaps, None)
                    .map(|hit| snapped_distance(hit.point, a, u, from_start, lo, hi))
            };
            if let Some(now) = grip_drag::run_grip(
                ui,
                &painter,
                &mut self.frames.slide_drag,
                &spot,
                frame.distance,
                &clamp,
                Some(&snap),
            ) {
                commit_slide(&mut self.doc, id, now);
            }
        }
        let dragging = self
            .frames
            .slide_drag
            .as_ref()
            .filter(|d| d.pane == pane && d.object == id);
        paint_slide_label(&painter, centre, dragging, colour);
    }
}

/// The distance label, written beside the centre of the opening while its slide is dragged.
fn paint_slide_label(
    painter: &egui::Painter,
    centre: egui::Pos2,
    dragging: Option<&SlideDrag>,
    colour: egui::Color32,
) {
    if let Some(drag) = dragging {
        let label = format!("Distance {:.0} mm", drag.now);
        grips::dimension_text(
            painter,
            centre + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            &label,
            &grips::dimension_font(),
            colour,
        );
    }
}

/// The grip of one base point of an opening, as the slide draws it: a handle, with no label.
fn slide_spot(
    pane: usize,
    id: u64,
    index: usize,
    at: egui::Pos2,
    per_metre: egui::Vec2,
    colour: egui::Color32,
) -> GripSpot<usize> {
    GripSpot {
        name: "opening slide",
        pane,
        object: id,
        key: index,
        drawn: at,
        per_metre,
        colour,
        signed: false,
        handle: true,
        label: false,
    }
}

/// Ends a slide on Escape, which leaves the opening where it was.
fn cancel_on_escape(ui: &egui::Ui, slot: &mut Option<SlideDrag>, pane: usize, id: u64) {
    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        && slot
            .as_ref()
            .is_some_and(|d| d.pane == pane && d.object == id)
    {
        *slot = None;
    }
}

/// The distance the opening is shown at: where its slide has got to, or where it stands.
fn shown_distance(slot: Option<&SlideDrag>, pane: usize, id: u64, distance: f64) -> f64 {
    slot.filter(|d| d.pane == pane && d.object == id)
        .map_or(distance, |d| d.now)
}

/// Whether a wall is too small on screen to show its grips.
fn wall_too_small(screen: &dyn Fn(Point) -> Option<egui::Pos2>, a: Point, b: Point) -> bool {
    match (screen(a), screen(b)) {
        (Some(p), Some(q)) => !crate::dimension_layout::shows_handles(p.distance(q)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::opo::{Host, OpoObject};

    fn window_in_wall(doc: &mut Document, distance: f64) -> u64 {
        // A real wall stands for the host: a window whose wall has no path is let go by the document.
        let wall = doc.add_opo(curva_document::opo::OpoObject::new("wall").with_input(
            curva_document::opo::PATH,
            vec![[0.0; 3], [5000.0, 0.0, 0.0]],
        ));
        let mut window = OpoObject::new(WINDOW_TYPE);
        window.host = Some(Host {
            wall,
            distance,
            hinge_flipped: false,
            swing_flipped: false,
            at: None,
        });
        doc.add_opo(window)
    }

    #[test]
    fn a_drag_stops_at_a_neighbour_and_at_the_wall_end() {
        let right = dragged(
            2000.0,
            egui::vec2(10_000.0, 0.0),
            egui::vec2(100.0, 0.0),
            1000.0,
            3000.0,
        );
        assert_eq!(right, Some(3000.0), "stops at the neighbour's gap");
        let left = dragged(
            2000.0,
            egui::vec2(-10_000.0, 0.0),
            egui::vec2(100.0, 0.0),
            0.0,
            3000.0,
        );
        assert_eq!(left, Some(0.0), "stops at the wall's start");
    }

    #[test]
    fn a_drag_moves_by_the_pointer_along_the_wall_and_a_wall_with_no_length_does_not() {
        let moved = dragged(
            2000.0,
            egui::vec2(50.0, 0.0),
            egui::vec2(100.0, 0.0),
            0.0,
            9000.0,
        );
        assert_eq!(
            moved,
            Some(2500.0),
            "50 px of 100 px per metre is half a metre"
        );
        assert_eq!(
            dragged(2000.0, egui::vec2(50.0, 0.0), egui::Vec2::ZERO, 0.0, 9000.0),
            None
        );
    }

    #[test]
    fn a_snap_puts_the_grip_on_the_snap_point_whichever_grip_it_is() {
        let a = [0.0, 0.0, 0.0];
        let middle = snapped_distance([3500.0, 0.0, 0.0], a, [1.0, 0.0], 500.0, 0.0, 9000.0);
        assert!(
            (middle - 3000.0).abs() < 1e-9,
            "the middle grip: half a width back"
        );
        let left = snapped_distance([3500.0, 0.0, 0.0], a, [1.0, 0.0], 0.0, 0.0, 9000.0);
        assert!(
            (left - 3500.0).abs() < 1e-9,
            "the left grip is at the snap point"
        );
        let right = snapped_distance([3500.0, 0.0, 0.0], a, [1.0, 0.0], 1000.0, 0.0, 9000.0);
        assert!(
            (right - 2500.0).abs() < 1e-9,
            "the right grip: a width back"
        );
    }

    #[test]
    fn a_wall_drawn_the_other_way_is_read_from_its_own_first_point() {
        let a = [6000.0, 0.0, 0.0];
        let u = [-1.0, 0.0];
        let snapped = snapped_distance([2500.0, 0.0, 0.0], a, u, 500.0, 0.0, 9000.0);
        assert!(
            (snapped - 3000.0).abs() < 1e-9,
            "3500 from the first point, less half the width"
        );
    }

    #[test]
    fn a_typed_distance_is_a_number_kept_on_the_wall() {
        assert_eq!(typed("2400", 0.0, 9000.0), Some(2400.0));
        assert_eq!(typed("99999", 0.0, 9000.0), Some(9000.0));
        assert_eq!(typed("", 0.0, 9000.0), None);
        assert_eq!(typed("inf", 0.0, 9000.0), None);
    }

    #[test]
    fn a_committed_slide_is_one_undo_step_back_to_where_it_began() {
        let mut doc = Document::default();
        let id = window_in_wall(&mut doc, 2000.0);
        assert!(commit_slide(&mut doc, id, 3500.0));
        assert_eq!(
            doc.opo_object(id).and_then(|o| o.host).map(|h| h.distance),
            Some(3500.0)
        );
        assert!(doc.undo());
        assert_eq!(
            doc.opo_object(id).and_then(|o| o.host).map(|h| h.distance),
            Some(2000.0)
        );
    }

    #[test]
    fn only_an_opening_in_a_wall_is_slid() {
        let mut doc = Document::default();
        let plain = doc.add_opo(OpoObject::new(WINDOW_TYPE));
        assert!(!commit_slide(&mut doc, plain, 3000.0));
    }
}
