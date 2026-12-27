//! The lengths of a selected slab's sides, drawn as dimensions outside it, with the same drawing
//! as a wall's. A side under 80 px on screen shows no length. A click on a length takes a typed
//! value: the side's end corner moves along the side, as one undo step.

use crate::dimension_edit::typed_value;
use crate::dimension_layout;
use crate::size_dimensions::mm_of;
use crate::*;
use curva_architecture::settings;
use curva_architecture::slabs::{BOUNDARY, SLAB_TYPE};
use curva_document::opo::OpoObject;
use curva_document::{Document, Unit};
use curva_kernel::Point;

/// A typed length for one side of a slab, in the pane it was clicked in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SideEdit {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) side: usize,
    pub(crate) text: String,
}

/// The length of side `side` of a ring, from its corner to the next, in the model's unit.
pub(crate) fn side_length(ring: &[Point], side: usize) -> f64 {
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
/// made `length` long. B slides along the line of A to B. C slides along the line of C to D, which
/// keeps B to C parallel to itself. None when B to C is parallel to C to D, or A to B is empty.
fn reshaped(ring: &[Point], side: usize, length: f64) -> Option<(Point, Point)> {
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
    let b2 = [a[0] + dir[0] * length, a[1] + dir[1] * length, b[2]];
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

/// Sets the length of a slab's side, in the model's unit. The side's end corner moves along the side,
/// and the next side moves parallel to itself, so the other sides keep their directions. A
/// change that is parallel-degenerate or would cross the outline changes nothing and returns
/// false. One undo step.
pub(crate) fn set_side_length(doc: &mut Document, id: u64, side: usize, length: f64) -> bool {
    if !length.is_finite() || length <= 0.0 {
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
    let Some((b2, c2)) = reshaped(&ring, side, length) else {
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

/// A slab's thickness in the model's unit: the total of its layers, which OPO keeps in metres. A
/// slab with no layers of its own has the type's default layers. Zero when there are none.
pub(crate) fn thickness_of(slab: &OpoObject, unit: Unit) -> f64 {
    // An older slab stores its thickness and no layers: that is its thickness, in metres.
    if !slab.values.contains_key("layers")
        && let Some(metres) = slab
            .values
            .get("thickness")
            .and_then(serde_json::Value::as_f64)
        && metres > 0.0
    {
        return metres * 1000.0 / unit.millimetres();
    }
    let layers = slab.values.get("layers").cloned().or_else(|| {
        settings::parameters(SLAB_TYPE)
            .into_iter()
            .find(|p| p.name == "layers")
            .map(|p| p.default)
    });
    let metres: f64 = layers
        .as_ref()
        .and_then(serde_json::Value::as_array)
        .map_or(0.0, |layers| {
            layers
                .iter()
                .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
                .sum()
        });
    metres * 1000.0 / unit.millimetres()
}

/// One length of a slab's side, with the marks that carry it on screen. `normal` points from the
/// slab's middle to the side, as it appears on screen.
pub(crate) struct SideMark {
    pub(crate) side: usize,
    pub(crate) value: f64,
    pub(crate) marks: dimension_layout::Placement,
    pub(crate) normal: egui::Vec2,
}

/// The lengths of a slab's sides on screen, outside the drawn slab. Each side's line is parallel
/// to it, [`crate::ui_kit::DIMENSION_OFFSET`] pixels beyond the outermost point of the slab in the
/// side's outward direction (both faces counted, so the thickness is clear too). A side under 80
/// px shows nothing. Of two opposite sides of equal length only the one lower on screen shows its
/// number. Empty when a corner is not on screen.
pub(crate) fn side_marks(
    ring: &[Point],
    thickness: f64,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
) -> Vec<SideMark> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let top = ring.iter().map(|p| [p[0], p[1], p[2] + thickness]);
    let faces: Vec<egui::Pos2> = ring.iter().copied().chain(top).filter_map(screen).collect();
    let base: Vec<egui::Pos2> = ring.iter().copied().filter_map(screen).collect();
    if faces.len() != 2 * n || base.len() != n {
        return Vec::new();
    }
    // The outline's winding on screen: its outward side is the right of each side when the
    // outline runs one way, and the left when it runs the other.
    let area2: f32 = (0..n)
        .map(|i| {
            let (p, q) = (base[i], base[(i + 1) % n]);
            p.x * q.y - q.x * p.y
        })
        .sum();
    let top_face = &faces[n..];
    let candidates: Vec<SideMark> = (0..n)
        .filter_map(|side| side_mark(ring, side, thickness, screen, &base, top_face, area2 >= 0.0))
        .collect();
    keep_one_of_opposites(candidates, ring)
}

/// The mark of one side, or None when the side is under 80 px on screen, or when its line would
/// cross the slab from this view.
fn side_mark(
    ring: &[Point],
    side: usize,
    thickness: f64,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    base: &[egui::Pos2],
    top_face: &[egui::Pos2],
    clockwise: bool,
) -> Option<SideMark> {
    let n = ring.len();
    let (a, b) = (base[side], base[(side + 1) % n]);
    if !dimension_layout::shows_handles(a.distance(b)) {
        return None;
    }
    // The side's direction as it is drawn, at right angles to it, on the outward side of the
    // outline.
    let along = (b - a).normalized();
    let normal = if clockwise {
        egui::vec2(along.y, -along.x)
    } else {
        egui::vec2(-along.y, along.x)
    };
    // Only this side's own points count: its two corners, on the base and on the top face.
    let (top_a, top_b) = (
        screen([ring[side][0], ring[side][1], ring[side][2] + thickness]),
        screen([
            ring[(side + 1) % n][0],
            ring[(side + 1) % n][1],
            ring[(side + 1) % n][2] + thickness,
        ]),
    );
    let outer = [Some(a), Some(b), top_a, top_b]
        .into_iter()
        .flatten()
        .map(|q| q.to_vec2().dot(normal))
        .fold(f32::MIN, f32::max);
    let near = a.to_vec2().dot(normal).min(b.to_vec2().dot(normal));
    let offset = outer + crate::ui_kit::DIMENSION_OFFSET - near;
    let (pa, pb) = (a + normal * offset, b + normal * offset);
    // A side whose line would cross the slab on screen, from this view, is left out rather than
    // drawn across it.
    let crosses = (0..=10).any(|k| {
        let p = pa + (pb - pa) * (k as f32 / 10.0);
        inside_polygon(base, p) || inside_polygon(top_face, p)
    });
    if crosses {
        return None;
    }
    let reach = normal * (offset + 2.0);
    let tick = (along + normal).normalized() * crate::ui_kit::DIMENSION_TICK;
    Some(SideMark {
        side,
        value: side_length(ring, side),
        marks: dimension_layout::Placement {
            line: [pa, pb],
            extensions: [[a, a + reach], [b, b + reach]],
            ticks: [[pa - tick, pa + tick], [pb - tick, pb + tick]],
            label: pa + (pb - pa) * 0.5,
        },
        normal,
    })
}

/// Of two opposite sides of equal length, only the one lower on screen keeps its number.
fn keep_one_of_opposites(candidates: Vec<SideMark>, ring: &[Point]) -> Vec<SideMark> {
    let n = ring.len();
    let direction = |side: usize| {
        let (a, b) = (ring[side], ring[(side + 1) % n]);
        let len = crate::wall_dimensions::plan_length(a, b).max(f64::EPSILON);
        [(b[0] - a[0]) / len, (b[1] - a[1]) / len]
    };
    let mut drop = vec![false; candidates.len()];
    for i in 0..candidates.len() {
        for j in i + 1..candidates.len() {
            let (di, dj) = (direction(candidates[i].side), direction(candidates[j].side));
            let parallel = (di[0] * dj[1] - di[1] * dj[0]).abs() < 1e-9;
            let equal = (candidates[i].value - candidates[j].value).abs() < 1.0;
            let opposite = di[0] * dj[0] + di[1] * dj[1] < 0.0;
            if parallel && opposite && equal && !drop[i] && !drop[j] {
                if candidates[i].normal.y >= candidates[j].normal.y {
                    drop[j] = true;
                } else {
                    drop[i] = true;
                }
            }
        }
    }
    candidates
        .into_iter()
        .zip(drop)
        .filter_map(|(mark, dropped)| (!dropped).then_some(mark))
        .collect()
}

/// Whether a point lies inside a polygon on screen (the even-odd rule).
pub(crate) fn inside_polygon(poly: &[egui::Pos2], p: egui::Pos2) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

impl Curva {
    /// The selected slab's id, outline and thickness in the model's unit, when exactly one slab is
    /// selected. Otherwise the side edit is dropped and None comes back.
    fn selected_slab_outline(&mut self) -> Option<(u64, Vec<Point>, f64)> {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            self.frames.side_edit = None;
            return None;
        };
        let id = *id;
        let object = self
            .doc
            .opo_object(id)
            .filter(|o| o.opo_type == SLAB_TYPE)?;
        let ring = object.inputs.get(BOUNDARY).cloned()?;
        let thickness = thickness_of(object, self.doc.state().unit);
        Some((id, ring, thickness))
    }

    /// Paints the lengths of the sides of the selected slab's outline, and takes a click on one.
    pub(crate) fn paint_side_dimensions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let Some((id, ring, thickness)) = self.selected_slab_outline() else {
            return;
        };
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let shown = side_marks(&ring, thickness, &screen);
        if shown.is_empty() {
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        let panel = crate::ui_kit::colours::panel();
        for mark in &shown {
            grips::dimension_marks(&painter, &mark.marks, colour);
        }
        for mark in shown {
            let side = mark.side;
            // Lengths show in millimetres, as every dimension does, whatever the model's unit.
            let value = mm_of(&self.doc, mark.value);
            let editing = self
                .frames
                .side_edit
                .as_ref()
                .is_some_and(|e| e.pane == pane && e.object == id && e.side == side);
            if editing {
                self.side_field(ui, mark.marks.label);
                continue;
            }
            let label_rect = grips::number_label(
                &painter,
                mark.marks.label,
                egui::Align2::CENTER_CENTER,
                &format!("{value:.0}"),
                &font,
                colour,
                panel,
            );
            let response = ui.interact(
                label_rect,
                ui.scope_id().with(("slab side", id, side)),
                egui::Sense::click(),
            );
            let response = crate::ui_kit::whole_text(
                response,
                format!("Side {} length {value:.0} mm", side + 1),
            );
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
            && let Some(mm) = typed_value(&edit.text)
        {
            let length = mm / self.doc.state().unit.millimetres();
            set_side_length(&mut self.doc, edit.object, edit.side, length);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::opo::OpoObject;
    use serde_json::json;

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
        assert!((side_length(&ring, 0) - 6000.0).abs() < 1e-6);
        assert!((side_length(&ring, 1) - 4000.0).abs() < 1e-6);
    }

    /// A view from `yaw` and `pitch` degrees, at 0.1 px/mm: model x and y turn with the yaw, and
    /// z falls down the screen as the pitch tilts the view.
    fn view(yaw: f64, pitch: f64) -> impl Fn(Point) -> Option<egui::Pos2> {
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        move |p: Point| {
            let x = p[0] * cy - p[1] * sy;
            let depth = p[0] * sy + p[1] * cy;
            let y = -p[2] * cp + depth * sp;
            Some(egui::pos2((x * 0.1) as f32, (y * 0.1) as f32))
        }
    }

    /// No sampled point of a mark's line lies inside the slab's outline on screen, on its base or
    /// its top: the line never crosses the drawn slab. This is the outline, not every face's
    /// projection, so an inner side of a notch (whose line lies in the notch) is clear too.
    fn clears(
        ring: &[Point],
        thickness: f64,
        screen: &dyn Fn(Point) -> Option<egui::Pos2>,
        mark: &SideMark,
        label: &str,
    ) {
        let base: Vec<egui::Pos2> = ring.iter().copied().filter_map(screen).collect();
        let top: Vec<egui::Pos2> = ring
            .iter()
            .map(|p| [p[0], p[1], p[2] + thickness])
            .filter_map(screen)
            .collect();
        let (a, b) = (mark.marks.line[0], mark.marks.line[1]);
        for k in 0..=10 {
            let p = a + (b - a) * (k as f32 / 10.0);
            assert!(
                !inside_polygon(&base, p) && !inside_polygon(&top, p),
                "{label}: side {} line lies outside the slab",
                mark.side
            );
        }
    }

    #[test]
    fn a_rectangle_from_four_sides_and_above_shows_two_clear_lengths() {
        let ring = rectangle();
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            for pitch in [30.0, 90.0] {
                let screen = view(yaw, pitch);
                let marks = side_marks(&ring, 300.0, &screen);
                assert_eq!(
                    marks.len(),
                    2,
                    "yaw {yaw}, pitch {pitch}: opposite equal sides show once"
                );
                for mark in &marks {
                    clears(
                        &ring,
                        300.0,
                        &screen,
                        mark,
                        &format!("yaw {yaw}, pitch {pitch}"),
                    );
                }
            }
        }
    }

    #[test]
    fn an_l_shape_shows_every_side_clear() {
        let l = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 2000.0, 0.0],
            [3000.0, 2000.0, 0.0],
            [3000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            for pitch in [30.0, 90.0] {
                let screen = view(yaw, pitch);
                let marks = side_marks(&l, 300.0, &screen);
                assert!(
                    !marks.is_empty(),
                    "yaw {yaw}, pitch {pitch}: some side shows"
                );
                for mark in &marks {
                    clears(
                        &l,
                        300.0,
                        &screen,
                        mark,
                        &format!("yaw {yaw}, pitch {pitch}"),
                    );
                }
            }
        }
    }

    #[test]
    fn the_line_sits_24_to_60_px_from_its_side_for_a_200_mm_slab() {
        let ring = rectangle();
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            for pitch in [30.0, 90.0] {
                let screen = view(yaw, pitch);
                for mark in side_marks(&ring, 200.0, &screen) {
                    let a = screen(ring[mark.side]).expect("a corner");
                    let gap = (mark.marks.line[0] - a).dot(mark.normal);
                    assert!(
                        (24.0 - 0.01..=60.0).contains(&gap),
                        "yaw {yaw}, pitch {pitch}, side {}: {gap} px",
                        mark.side
                    );
                }
            }
        }
    }

    #[test]
    fn a_slab_thickness_is_the_total_of_its_layers_in_the_model_unit() {
        // A slab with no layers of its own has the type's default: 60, 30 and 200 mm, 290 in all.
        let default = OpoObject::new(SLAB_TYPE);
        assert!((thickness_of(&default, Unit::Millimetres) - 290.0).abs() < 1e-9);
        assert!((thickness_of(&default, Unit::Metres) - 0.29).abs() < 1e-9);
        // A slab with layers of its own: 100 mm and 250 mm, 350 in all.
        let layered = layered_slab(&[0.1, 0.25]);
        assert!((thickness_of(&layered, Unit::Millimetres) - 350.0).abs() < 1e-9);
        assert!((thickness_of(&layered, Unit::Metres) - 0.35).abs() < 1e-9);
    }

    /// A slab whose layers are one of each given thickness, in metres.
    fn layered_slab(thicknesses: &[f64]) -> OpoObject {
        let layers: Vec<_> = thicknesses
            .iter()
            .map(|t| json!({ "material": "test", "thickness": t, "function": "structure" }))
            .collect();
        OpoObject::new(SLAB_TYPE).with_value("layers", json!(layers))
    }

    #[test]
    fn a_side_in_a_metre_model_shows_and_takes_millimetres_like_every_dimension() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        // The outline's numbers are the model's: this 6 by 4 rectangle is 6 m by 4 m.
        let id = slab(
            &mut doc,
            vec![
                [0.0, 0.0, 0.0],
                [6.0, 0.0, 0.0],
                [6.0, 4.0, 0.0],
                [0.0, 4.0, 0.0],
            ],
        );
        let unit = doc.state().unit;
        // The label is in millimetres: 6 m is 6000 mm.
        let shown = mm_of(&doc, side_length(&ring_of(&doc, id), 0));
        assert!((shown - 6000.0).abs() < 1e-9, "6 m shows as {shown} mm");
        // A typed 4500 is millimetres: the side becomes 4.5 model metres.
        let length = 4500.0 / unit.millimetres();
        assert!(set_side_length(&mut doc, id, 0, length));
        assert!((side_length(&ring_of(&doc, id), 0) - 4.5).abs() < 1e-9);
        // A slab of one 200 mm layer, stored in metres, is 0.2 model metres here.
        let thick = layered_slab(&[0.2]);
        assert!((thickness_of(&thick, unit) - 0.2).abs() < 1e-9);
    }

    #[test]
    fn a_side_in_a_millimetre_model_shows_and_takes_millimetres() {
        let mut doc = Document::default();
        let id = slab(&mut doc, rectangle());
        let unit = doc.state().unit;
        assert_eq!(unit, Unit::Millimetres);
        assert!((mm_of(&doc, side_length(&ring_of(&doc, id), 0)) - 6000.0).abs() < 1e-9);
        assert!(set_side_length(&mut doc, id, 0, 4500.0));
        assert!((side_length(&ring_of(&doc, id), 0) - 4500.0).abs() < 1e-6);
        let thick = layered_slab(&[1.0]);
        assert!((thickness_of(&thick, unit) - 1000.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod old_thickness_tests {
    use super::*;

    #[test]
    fn an_old_slab_shows_its_stored_thickness() {
        let slab = OpoObject::new(SLAB_TYPE).with_value("thickness", serde_json::json!(0.2));
        assert!((thickness_of(&slab, Unit::Millimetres) - 200.0).abs() < 1e-9);
    }
}
