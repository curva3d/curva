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

/// Whether two segments cross each other, not counting a shared end.
fn segments_cross(p: [(f64, f64); 2], q: [(f64, f64); 2]) -> bool {
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let d1 = cross(q[0], q[1], p[0]);
    let d2 = cross(q[0], q[1], p[1]);
    let d3 = cross(p[0], p[1], q[0]);
    let d4 = cross(p[0], p[1], q[1]);
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// Whether a ring crosses itself, between sides that are not neighbours.
fn crosses_itself(ring: &[Point]) -> bool {
    let n = ring.len();
    let xy = |p: Point| (p[0], p[1]);
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let p = [xy(ring[i]), xy(ring[(i + 1) % n])];
            let q = [xy(ring[j]), xy(ring[(j + 1) % n])];
            if segments_cross(p, q) {
                return true;
            }
        }
    }
    false
}

/// The new positions of the side's end corner B and the corner C after it, when side A to B is
/// made `mm` long. B slides along the line of A to B. C slides along the line of C to D, which
/// keeps B to C parallel to itself. None when B to C is parallel to C to D, or A to B is empty.
fn reshaped(ring: &[Point], side: usize, mm: f64) -> Option<(Point, Point)> {
    let n = ring.len();
    let (a, b, c, d) = (
        ring[side],
        ring[(side + 1) % n],
        ring[(side + 2) % n],
        ring[(side + 3) % n],
    );
    let len = crate::wall_dimensions::plan_length(a, b);
    if len <= f64::EPSILON {
        return None;
    }
    let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let b2 = [a[0] + dir[0] * mm, a[1] + dir[1] * mm, b[2]];
    // C + s·u = B2 + k·v, with v = C − B (kept) and u = D − C (the line C slides on).
    let v = [c[0] - b[0], c[1] - b[1]];
    let u = [d[0] - c[0], d[1] - c[1]];
    let r = [b2[0] - c[0], b2[1] - c[1]];
    let det = u[0] * v[1] - u[1] * v[0];
    if det.abs() <= 1e-9 * (u[0].hypot(u[1]) * v[0].hypot(v[1])).max(1.0) {
        return None;
    }
    let s = (r[0] * v[1] - r[1] * v[0]) / det;
    let c2 = [c[0] + s * u[0], c[1] + s * u[1], c[2]];
    Some((b2, c2))
}

/// Sets the length of a slab's side, in millimetres. The side's end corner moves along the side,
/// and the next side moves parallel to itself, so the other sides keep their directions. A
/// change that is parallel-degenerate or would cross the outline changes nothing and returns
/// false. One undo step.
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
    if n < 4 || side >= n {
        return false;
    }
    let Some((b2, c2)) = reshaped(&ring, side, mm) else {
        return false;
    };
    let (b, c) = (ring[(side + 1) % n], ring[(side + 2) % n]);
    let mut next = ring.clone();
    next[(side + 1) % n] = b2;
    next[(side + 2) % n] = c2;
    if crosses_itself(&next) {
        return false;
    }
    doc.edit_opo(id, |slab| {
        for p in slab.inputs.values_mut().flatten() {
            if *p == b {
                *p = b2;
            } else if *p == c {
                *p = c2;
            }
        }
    });
    true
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

    fn slab(doc: &mut Document, ring: Vec<Point>) -> u64 {
        doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, ring))
    }

    fn ring_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id).expect("a slab").inputs[BOUNDARY].clone()
    }

    fn near(a: Point, b: Point) -> bool {
        (0..2).all(|i| (a[i] - b[i]).abs() < 1e-6)
    }

    /// A 6 m by 4 m rectangle, its corners in order.
    fn rectangle() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ]
    }

    #[test]
    fn a_rectangle_side_typed_longer_stays_square() {
        let mut doc = Document::default();
        let id = slab(&mut doc, rectangle());
        assert!(set_side_length(&mut doc, id, 0, 8000.0));
        let ring = ring_of(&doc, id);
        assert!(near(ring[1], [8000.0, 0.0, 0.0]));
        assert!(
            near(ring[2], [8000.0, 4000.0, 0.0]),
            "the next corner moves with it"
        );
        assert!(near(ring[3], [0.0, 4000.0, 0.0]), "the far corner stays");
        doc.undo();
        assert!(
            near(ring_of(&doc, id)[1], [6000.0, 0.0, 0.0]),
            "undo is one step"
        );
    }

    #[test]
    fn an_l_shape_keeps_its_directions() {
        let mut doc = Document::default();
        let l = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 2000.0, 0.0],
            [3000.0, 2000.0, 0.0],
            [3000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        let id = slab(&mut doc, l);
        assert!(set_side_length(&mut doc, id, 0, 8000.0));
        let ring = ring_of(&doc, id);
        assert!(near(ring[1], [8000.0, 0.0, 0.0]));
        assert!(
            near(ring[2], [8000.0, 2000.0, 0.0]),
            "B to C stays vertical"
        );
        assert!(
            near(ring[3], [3000.0, 2000.0, 0.0]),
            "C to D stays horizontal"
        );
    }

    #[test]
    fn a_change_that_is_degenerate_or_crosses_changes_nothing() {
        let mut doc = Document::default();
        // B to C and C to D are collinear, so C cannot slide off their line.
        let id = slab(
            &mut doc,
            vec![
                [0.0, 0.0, 0.0],
                [4000.0, 0.0, 0.0],
                [4000.0, 3000.0, 0.0],
                [4000.0, 6000.0, 0.0],
                [0.0, 6000.0, 0.0],
            ],
        );
        let before = ring_of(&doc, id);
        assert!(!set_side_length(&mut doc, id, 0, 5000.0));
        assert_eq!(ring_of(&doc, id), before);
        assert!(!set_side_length(&mut doc, id, 0, 0.0));
        assert!(!set_side_length(&mut doc, id, 0, f64::NAN));
        assert!(!set_side_length(&mut doc, id, 9, 1000.0), "no such side");
    }

    #[test]
    fn a_side_length_is_read_from_its_corners() {
        let ring = rectangle();
        assert!((side_length_mm(&ring, 0) - 6000.0).abs() < 1e-6);
        assert!((side_length_mm(&ring, 1) - 4000.0).abs() < 1e-6);
    }
}
