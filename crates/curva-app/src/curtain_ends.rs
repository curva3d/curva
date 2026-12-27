//! The end grips of a selected curtain wall: a square at each end of its path, dragged in plan to move
//! that end, and an arrow beyond each end, dragged along the wall to lengthen or shorten it. A wall
//! is never made shorter than 100 mm. Each drag is one undo step; Escape leaves the wall as it was.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::curtain_walls::CURTAIN_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The shortest a curtain wall may be, in millimetres.
const MIN_LENGTH_MM: f64 = 100.0;

/// How far an arrow stands beyond its end on screen, in pixels.
const ARROW_OUT: f32 = 36.0;

/// A plan view at one point: the screen vectors of one metre along each plan axis.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    ex: egui::Vec2,
    ey: egui::Vec2,
}

impl Plan {
    /// The plan view at `origin`, with `metre` model units in a metre. None when the view shows no
    /// plan (the axes lie on one line on screen) or the point is off screen.
    pub(crate) fn at(
        screen: &dyn Fn(Point) -> Option<egui::Pos2>,
        origin: Point,
        metre: f64,
    ) -> Option<Self> {
        let o = screen(origin)?;
        let ex = screen([origin[0] + metre, origin[1], origin[2]])? - o;
        let ey = screen([origin[0], origin[1] + metre, origin[2]])? - o;
        let plan = Self { ex, ey };
        (plan.det().abs() > 1e-6).then_some(plan)
    }

    fn det(&self) -> f64 {
        f64::from(self.ex.x * self.ey.y - self.ey.x * self.ex.y)
    }

    /// The plan move, in model units, that a screen movement `v` makes at this point.
    pub(crate) fn model_move(&self, v: egui::Vec2, metre: f64) -> [f64; 2] {
        let det = self.det();
        let (vx, vy) = (f64::from(v.x), f64::from(v.y));
        let a = (f64::from(self.ey.y) * vx - f64::from(self.ey.x) * vy) / det;
        let b = (-f64::from(self.ex.y) * vx + f64::from(self.ex.x) * vy) / det;
        [a * metre, b * metre]
    }
}

/// The two ends of a curtain wall's path, from its first point to its last, or None for anything
/// else or a wall with no length.
pub(crate) fn curtain_ends(doc: &Document, id: u64) -> Option<(Point, Point)> {
    let wall = doc.opo_object(id).filter(|o| o.opo_type == CURTAIN_TYPE)?;
    let path = wall.inputs.get(PATH)?;
    let (start, end) = (*path.first()?, *path.last()?);
    if (start[0] - end[0]).hypot(start[1] - end[1]) <= f64::EPSILON {
        return None;
    }
    Some((start, end))
}

/// The unit vector in plan that points from `other` out past `at`: the way an arrow at `at` points.
pub(crate) fn outward(at: Point, other: Point) -> Option<Point> {
    let (dx, dy) = (at[0] - other[0], at[1] - other[1]);
    let length = dx.hypot(dy);
    (length > 1e-12).then(|| [dx / length, dy / length, 0.0])
}

/// The plan length of a wall, in millimetres.
pub(crate) fn length_mm(start: Point, end: Point, unit_mm: f64) -> f64 {
    (end[0] - start[0]).hypot(end[1] - start[1]) * unit_mm
}

/// Whether a wall from `start` to `end` is long enough.
pub(crate) fn long_enough(start: Point, end: Point, unit_mm: f64) -> bool {
    length_mm(start, end, unit_mm) + 1e-9 >= MIN_LENGTH_MM
}

/// Moves the end of a curtain wall's path, index 0 for the first point and 1 for the last, as one
/// undo step. False when `id` is not a curtain wall or the new wall would be too short.
pub(crate) fn move_end(doc: &mut Document, id: u64, index: usize, to: Point) -> bool {
    let unit_mm = doc.state().unit.millimetres();
    let Some((start, end)) = curtain_ends(doc, id) else {
        return false;
    };
    let (start, end) = if index == 0 { (to, end) } else { (start, to) };
    if !long_enough(start, end, unit_mm) {
        return false;
    }
    doc.edit_opo(id, |wall| {
        if let Some(path) = wall.inputs.get_mut(PATH) {
            let last = path.len().saturating_sub(1);
            let at = if index == 0 { 0 } else { last };
            if let Some(point) = path.get_mut(at) {
                *point = to;
            }
        }
    });
    true
}

/// The two ends of a curtain wall, with the scale of the screen: one metre of model at its ends.
#[derive(Clone, Copy, Debug)]
struct Ends {
    id: u64,
    points: [Point; 2],
    unit_mm: f64,
    metre: f64,
}

/// One end of a curtain wall as it stands on screen: which end, the way out past it, and where
/// the end and the point a metre out of it are.
#[derive(Clone, Copy, Debug)]
struct EndOnScreen {
    index: usize,
    at: Point,
    out: Point,
    here: egui::Pos2,
    out_screen: egui::Pos2,
    plan: Plan,
}

/// Where one end of a curtain wall is on screen, or None when it cannot be drawn there.
fn end_on_screen(
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    points: [Point; 2],
    index: usize,
    metre: f64,
) -> Option<EndOnScreen> {
    let at = points[index];
    let out = outward(at, points[1 - index])?;
    let here = screen(at)?;
    let plan = Plan::at(screen, at, metre)?;
    let probe = [at[0] + out[0] * metre, at[1] + out[1] * metre, at[2]];
    let out_screen = screen(probe)?;
    Some(EndOnScreen {
        index,
        at,
        out,
        here,
        out_screen,
        plan,
    })
}

impl Curva {
    /// Draws the end squares and the end arrows of the one selected curtain wall, and runs their drags.
    pub(crate) fn paint_curtain_ends(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let ends = match selected.as_slice() {
            [only] => curtain_ends(&self.doc, *only).map(|e| (*only, e)),
            _ => None,
        };
        let Some((id, (start, end))) = ends else {
            self.frames.curtain_end_drag = None;
            self.frames.curtain_arrow_drag = None;
            return;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.curtain_end_drag = None;
            self.frames.curtain_arrow_drag = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let ends = Ends {
            id,
            points: [start, end],
            unit_mm,
            metre: 1000.0 / unit_mm,
        };
        let spots: Vec<EndOnScreen> = {
            let camera = &self.panes[pane].camera;
            let screen = |at: Point| {
                camera
                    .project(at, size)
                    .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
            };
            (0..2)
                .filter_map(|index| end_on_screen(&screen, ends.points, index, ends.metre))
                .collect()
        };
        let painter = grips::handle_painter(ui, rect);
        for spot in spots {
            self.paint_curtain_end_square(ui, &painter, pane, &ends, &spot);
            self.paint_curtain_end_arrow(ui, &painter, pane, &ends, &spot);
        }
    }

    /// The end square of one end: dragged in plan, it moves that end by the pointer's movement.
    fn paint_curtain_end_square(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        pane: usize,
        ends: &Ends,
        spot: &EndOnScreen,
    ) {
        let (id, index) = (ends.id, spot.index);
        let offset = self
            .frames
            .curtain_end_drag
            .as_ref()
            .filter(|d| d.is(pane, id, index))
            .map_or(egui::Vec2::ZERO, |d| d.offset);
        let square_at = spot.here + offset;
        let key = ui.scope_id().with(("curtain end", id, index));
        let side = crate::ui_kit::GRIP_SIDE;
        let square = egui::Rect::from_center_size(square_at, egui::Vec2::splat(side));
        let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
        let lit = response.hovered() || response.dragged();
        let fill = if lit {
            crate::theme::HANDLE
        } else {
            crate::theme::GRIP_COLOUR
        };
        grips::handle_square_in(painter, square_at, side, fill);
        if response.drag_started() {
            self.frames.curtain_end_drag = Some(Drag::begin(pane, id, index, 0.0));
        }
        if response.dragged()
            && let Some(mut current) = self.frames.curtain_end_drag.clone()
            && current.is(pane, id, index)
        {
            current.offset += response.drag_delta();
            self.frames.curtain_end_drag = Some(current);
        }
        if response.drag_stopped()
            && self
                .frames
                .curtain_end_drag
                .as_ref()
                .is_some_and(|d| d.is(pane, id, index))
            && let Some(done) = self.frames.curtain_end_drag.take()
        {
            let [dx, dy] = spot.plan.model_move(done.offset, ends.metre);
            if dx.hypot(dy) > 1e-9 {
                let to = [spot.at[0] + dx, spot.at[1] + dy, spot.at[2]];
                move_end(&mut self.doc, id, index, to);
            }
        }
    }

    /// The end arrow of one end: dragged or typed, it lengthens or shortens the wall at that end.
    fn paint_curtain_end_arrow(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        pane: usize,
        ends: &Ends,
        spot: &EndOnScreen,
    ) {
        let dir = (spot.out_screen - spot.here).normalized();
        let arrow = GripSpot {
            name: "curtain end arrow",
            pane,
            object: ends.id,
            key: spot.index,
            drawn: spot.here + dir * ARROW_OUT,
            per_metre: spot.out_screen - spot.here,
            colour: grips::dimension_colour(ui),
            signed: true,
            handle: true,
            label: true,
        };
        let [start, end] = ends.points;
        let floor = MIN_LENGTH_MM - length_mm(start, end, ends.unit_mm);
        let clamp = |mm: f64| mm.max(floor);
        if let Some(now) = grip_drag::run_grip(
            ui,
            painter,
            &mut self.frames.curtain_arrow_drag,
            &arrow,
            0.0,
            &clamp,
            None,
        ) {
            let scale = ends.unit_mm;
            let to = [
                spot.at[0] + spot.out[0] * now / scale,
                spot.at[1] + spot.out[1] * now / scale,
                spot.at[2],
            ];
            move_end(&mut self.doc, ends.id, spot.index, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Unit;
    use curva_document::opo::OpoObject;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// A top view: 10 pixels to the metre, east to the right, north up.
    fn top_view() -> Plan {
        Plan {
            ex: egui::vec2(10.0, 0.0),
            ey: egui::vec2(0.0, -10.0),
        }
    }

    #[test]
    fn a_screen_move_is_a_plan_move_in_model_units() {
        let plan = top_view();
        // A millimetre model: 10 px is one metre, so 10 px east is 1000 units east.
        let [x, y] = plan.model_move(egui::vec2(10.0, 0.0), 1000.0);
        assert!(close(x, 1000.0) && close(y, 0.0), "{x} {y}");
        // Up the screen is north: 10 px up is 1000 units north.
        let [x, y] = plan.model_move(egui::vec2(0.0, -10.0), 1000.0);
        assert!(close(x, 0.0) && close(y, 1000.0), "{x} {y}");
        // A metre model: the same 10 px east is one unit east.
        let [x, _] = plan.model_move(egui::vec2(10.0, 0.0), 1.0);
        assert!(close(x, 1.0));
    }

    #[test]
    fn an_arrow_points_away_from_the_other_end() {
        let out = outward([4000.0, 0.0, 0.0], [0.0, 0.0, 0.0]).expect("a direction");
        assert!(close(out[0], 1.0) && close(out[1], 0.0));
        assert_eq!(outward([1.0, 1.0, 0.0], [1.0, 1.0, 0.0]), None);
    }

    #[test]
    fn a_wall_is_never_shorter_than_100_mm() {
        assert!(!long_enough([0.0, 0.0, 0.0], [50.0, 0.0, 0.0], 1.0));
        assert!(long_enough([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], 1.0));
        // A metre model: 0.05 m is 50 mm, too short; 0.1 m is 100 mm.
        assert!(!long_enough([0.0, 0.0, 0.0], [0.05, 0.0, 0.0], 1000.0));
        assert!(long_enough([0.0, 0.0, 0.0], [0.1, 0.0, 0.0], 1000.0));
    }

    fn curtain(doc: &mut Document, end: Point) -> u64 {
        doc.add_opo(OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], end]))
    }

    #[test]
    fn moving_the_end_lengthens_the_wall_in_a_millimetre_model() {
        let mut doc = Document::default();
        let wall = curtain(&mut doc, [4000.0, 0.0, 0.0]);
        assert!(move_end(&mut doc, wall, 1, [5000.0, 0.0, 0.0]));
        let (_, end) = curtain_ends(&doc, wall).expect("the ends");
        assert!(close(end[0], 5000.0));
        assert!(doc.undo(), "one undo takes the move back");
        let (_, end) = curtain_ends(&doc, wall).expect("the ends");
        assert!(close(end[0], 4000.0));
    }

    #[test]
    fn moving_the_end_lengthens_the_wall_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let wall = curtain(&mut doc, [4.0, 0.0, 0.0]);
        assert!(move_end(&mut doc, wall, 1, [5.0, 0.0, 0.0]));
        let (_, end) = curtain_ends(&doc, wall).expect("the ends");
        assert!(close(end[0], 5.0), "{end:?}");
    }

    #[test]
    fn a_move_that_makes_the_wall_too_short_does_nothing() {
        let mut doc = Document::default();
        let wall = curtain(&mut doc, [4000.0, 0.0, 0.0]);
        assert!(!move_end(&mut doc, wall, 1, [50.0, 0.0, 0.0]));
        let (_, end) = curtain_ends(&doc, wall).expect("the ends");
        assert!(close(end[0], 4000.0));
    }
}
