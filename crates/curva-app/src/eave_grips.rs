//! The overhang's grips: one on the middle of each eave, dragged outward and square to its edge. One
//! overhang serves every eave, so each grip shows the same value. An edge with no slope (a gable end)
//! has no eave and no grip.

use crate::grip_drag::{self, GripSpot};
use crate::object_handles::{Canvas, ValueHandle};
use crate::*;
use curva_architecture::roof_overhang::edge_angles;
use curva_kernel::Point;
use serde_json::{Map, Value};

/// Twice the outline's signed plan area: positive when its corners run counter-clockwise.
fn turns_left(outline: &[Point]) -> bool {
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum::<f64>()
        > 0.0
}

/// The eaves: each sloped edge's index, its middle, and the normal pointing out of the roof.
fn eaves(values: &Map<String, Value>, outline: &[Point]) -> Vec<(usize, Point, [f64; 2])> {
    let Ok(angles) = edge_angles(values, outline) else {
        return Vec::new();
    };
    let n = outline.len();
    let counter = turns_left(outline);
    (0..n)
        .filter(|&i| angles[i] > 0.0 && angles[i] < 90.0 - 1e-9)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy).max(1e-12);
            let normal = if counter {
                [dy / len, -dx / len]
            } else {
                [-dy / len, dx / len]
            };
            (i, mid, normal)
        })
        .collect()
}

impl Curva {
    /// Draws the overhang's grip on each eave and runs each drag, which writes the value it ends at
    /// as one undo step.
    pub(crate) fn paint_eave_grips(
        &mut self,
        ui: &egui::Ui,
        view: Canvas,
        object: u64,
        index: usize,
        value: &ValueHandle,
        outline: &[Point],
    ) {
        let unit_mm = self.doc.state().unit.millimetres();
        let Some((stored, eaves)) = self
            .doc
            .opo_object(object)
            .map(|o| ((value.read)(o), eaves(&o.values, outline)))
        else {
            return;
        };
        let at = |mid: Point, normal: [f64; 2], mm: f64| -> Point {
            let d = mm / unit_mm;
            [mid[0] + normal[0] * d, mid[1] + normal[1] * d, mid[2]]
        };
        let painter = grips::handle_painter(ui, view.rect);
        let colour = grips::dimension_colour(ui);
        let (step, min, max) = (value.step, value.min, value.max);
        let clamp = move |v: f64| ((v / step).round() * step).clamp(min, max);
        for (edge, mid, normal) in eaves {
            let near = at(mid, normal, stored);
            let far = at(mid, normal, stored + 1000.0);
            let Some((centre, per_metre)) =
                self.value_grip_place(view, near, far, value.px_per_1000)
            else {
                continue;
            };
            let key = index * 1000 + edge;
            let spot = GripSpot {
                name: value.name,
                pane: view.pane,
                object,
                key,
                drawn: centre,
                per_metre,
                colour,
                signed: false,
                handle: true,
                label: false,
            };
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
            if let Some(d) = self
                .frames
                .object_value_drag
                .as_ref()
                .filter(|d| d.is(view.pane, object, key))
            {
                let text = format!("{} {:.*}{}", value.label, value.decimals, d.now, value.unit);
                grip_drag::draw_drag_label(ui, &painter, &text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ]
    }

    /// A hip roof on a square has four eaves, each with its middle and its outward normal: the
    /// bottom edge's normal points down (negative y) for a counter-clockwise square.
    #[test]
    fn a_hip_roof_has_an_eave_on_every_edge_with_its_outward_normal() {
        let mut values = Map::new();
        values.insert("form".to_owned(), Value::String("hip".to_owned()));
        let found = eaves(&values, &square());
        assert_eq!(found.len(), 4);
        let bottom = found.iter().find(|e| e.0 == 0).expect("bottom eave");
        assert_eq!(bottom.1, [2.0, 0.0, 0.0]);
        assert!(bottom.2[1] < 0.0);
    }

    /// A gable roof's two gable ends are at 90 degrees and have no eave: two eaves remain.
    #[test]
    fn a_gable_end_has_no_eave_grip() {
        let mut values = Map::new();
        values.insert("form".to_owned(), Value::String("gable".to_owned()));
        assert_eq!(eaves(&values, &square()).len(), 2);
    }
}
