//! The lengths of a selected slab's sides, drawn as dimensions outside it, with the same drawing
//! as a wall's. A side under 80 px on screen shows no length. A click on a length takes a typed
//! value: the side's end corner moves along the side, as one undo step.

use crate::dimension_layout;
use crate::*;
use curva_architecture::slabs::BOUNDARY;
use curva_document::Document;
use curva_kernel::Point;

/// A typed length for one side of a slab, in the pane it was clicked in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SideEdit {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) side: usize,
    pub(crate) text: String,
}

/// The length of side `side` of a ring, from its corner to the next, in millimetres.
pub(crate) fn side_length_mm(ring: &[Point], side: usize) -> f64 {
    let n = ring.len();
    crate::wall_dimensions::plan_length(ring[side], ring[(side + 1) % n])
}

/// Sets the length of a slab's side, in millimetres, by moving the corner at its end along the
/// side, as one undo step. False when the side or the value is not usable.
pub(crate) fn set_side_length(doc: &mut Document, id: u64, side: usize, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let Some(ring) = doc
        .opo_object(id)
        .and_then(|o| o.inputs.get(BOUNDARY).cloned())
    else {
        return false;
    };
    let n = ring.len();
    if n < 3 || side >= n {
        return false;
    }
    let (a, b) = (ring[side], ring[(side + 1) % n]);
    let len = side_length_mm(&ring, side);
    if len <= f64::EPSILON {
        return false;
    }
    let to = [
        a[0] + (b[0] - a[0]) / len * mm,
        a[1] + (b[1] - a[1]) / len * mm,
        b[2],
    ];
    crate::slab_edit::move_corner(doc, id, b, to)
}

impl Curva {
    /// Paints the lengths of the sides of the selected slab's outline, and takes a click on one.
    pub(crate) fn paint_side_dimensions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        id: u64,
        ring: &[Point],
    ) {
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let n = ring.len();
        let mut shown = Vec::new();
        for side in 0..n {
            let (Some(a), Some(b)) = (screen(ring[side]), screen(ring[(side + 1) % n])) else {
                continue;
            };
            if !dimension_layout::shows_handles(a.distance(b)) {
                continue;
            }
            if let Some(marks) = dimension_layout::place_label(a, b) {
                shown.push((side, side_length_mm(ring, side), marks));
            }
        }
        if shown.is_empty() {
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        let panel = crate::ui_kit::colours::panel();
        for (_, _, marks) in &shown {
            grips::dimension_marks(&painter, marks, colour);
        }
        for (side, value, marks) in shown {
            let editing = self
                .frames
                .side_edit
                .as_ref()
                .is_some_and(|e| e.pane == pane && e.object == id && e.side == side);
            if editing {
                self.side_field(ui, marks.label);
                continue;
            }
            let label_rect = grips::number_label(
                &painter,
                marks.label,
                egui::Align2::CENTER_CENTER,
                &format!("{value:.0}"),
                &font,
                colour,
                panel,
            );
            let response = ui
                .interact(
                    label_rect,
                    ui.scope_id().with(("slab side", id, side)),
                    egui::Sense::click(),
                )
                .on_hover_text(format!("Side {} length {value:.0} mm", side + 1));
            if response.clicked() {
                self.frames.side_edit = Some(SideEdit {
                    pane,
                    object: id,
                    side,
                    text: format!("{value:.0}"),
                });
            }
        }
    }

    /// The field a typed side length is entered in. Enter applies it as one undo step; Escape
    /// leaves the slab as it was.
    fn side_field(&mut self, ui: &egui::Ui, at: egui::Pos2) {
        let field = egui::Rect::from_min_size(at - egui::vec2(50.0, 9.0), egui::vec2(100.0, 18.0));
        let Some(edit) = self.frames.side_edit.as_mut() else {
            return;
        };
        let response =
            egui::Area::new(ui.make_persistent_id(("side edit", edit.object, edit.side)))
                .order(egui::Order::Foreground)
                .fixed_pos(field.min)
                .show(ui.ctx(), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut edit.text).desired_width(field.width()))
                })
                .inner;
        response.request_focus();
        let (enter, escape) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if escape {
            self.frames.side_edit = None;
        } else if enter
            && let Some(edit) = self.frames.side_edit.take()
            && let Ok(value) = edit.text.trim().parse::<f64>()
        {
            set_side_length(&mut self.doc, edit.object, edit.side, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::opo::OpoObject;

    /// A 4 m by 3 m rectangle, its corners in order.
    fn rectangle() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ]
    }

    #[test]
    fn a_typed_side_moves_its_end_corner_and_undo_restores_it() {
        let mut doc = Document::default();
        let slab = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, rectangle()));
        let ring = doc.opo_object(slab).expect("a slab").inputs[BOUNDARY].clone();
        assert!((side_length_mm(&ring, 0) - 4000.0).abs() < 1e-6);
        assert!(set_side_length(&mut doc, slab, 0, 3000.0));
        let ring = doc.opo_object(slab).expect("a slab").inputs[BOUNDARY].clone();
        assert!(
            (side_length_mm(&ring, 0) - 3000.0).abs() < 1e-6,
            "the side is now 3 m"
        );
        assert!(
            (side_length_mm(&ring, 2) - 3000.0).abs() < 1e-6,
            "the opposite side stays 3 m"
        );
        doc.undo();
        let ring = doc.opo_object(slab).expect("a slab").inputs[BOUNDARY].clone();
        assert!((side_length_mm(&ring, 0) - 4000.0).abs() < 1e-6);
    }

    #[test]
    fn a_side_takes_no_value_that_is_not_a_length() {
        let mut doc = Document::default();
        let slab = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, rectangle()));
        assert!(!set_side_length(&mut doc, slab, 0, 0.0));
        assert!(!set_side_length(&mut doc, slab, 0, f64::NAN));
        assert!(!set_side_length(&mut doc, slab, 9, 1000.0), "no such side");
    }
}
