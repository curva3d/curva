//! Leaning a selected curtain wall's top, by a grip over the top of its middle.
//!
//! Dragging the grip across the wall leans the top: the glazing's `lean` value, in degrees, takes
//! the angle the top's offset makes over the wall's height. The lean is towards the front, which is
//! the right of the path (the outside) as one walks along it. A drag moves the grip by the
//! pointer's movement across the wall; a typed number sets the lean in degrees while the grip is
//! held; Backspace removes a character. Release commits the lean as one undo step, and Escape ends
//! the drag and leaves the lean where it was.

use crate::*;
use curva_architecture::curtain_walls::{CURTAIN_TYPE, HEIGHT};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;
use serde_json::{Value, json};

/// The side of the lean grip, in pixels.
const GRIP: f32 = 9.0;

/// The most a top may lean, in degrees: beyond it the wall would lie down.
pub(crate) const MAX_LEAN: f64 = 80.0;

/// A lean being dragged: the wall, the lean it began at and the lean now, the pointer's movement
/// so far and what is typed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LeanDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) start: f64,
    pub(crate) now: f64,
    pub(crate) offset: egui::Vec2,
    pub(crate) typed: String,
}

/// A curtain wall's base line and its lean, read from the document.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LeanFrame {
    /// The middle of the base line.
    mid: Point,
    /// The front, in plan: the right of the path, which is the outside, as a unit vector.
    normal: [f64; 2],
    height: f64,
    lean: f64,
}

/// The lean, in degrees, of a top `offset` mm out from the base line over a `height` mm wall.
/// None for a wall with no height.
pub(crate) fn lean_degrees(offset: f64, height: f64) -> Option<f64> {
    (height > f64::EPSILON).then(|| {
        (offset / height)
            .atan()
            .to_degrees()
            .clamp(-MAX_LEAN, MAX_LEAN)
    })
}

/// The offset in mm of a top leaning by `degrees` over a `height` mm wall.
pub(crate) fn offset_of_lean(degrees: f64, height: f64) -> f64 {
    height * degrees.to_radians().tan()
}

/// The lean a drag gives: the start lean, moved by the pointer's movement across the wall. The
/// `per_metre` is the screen movement of 1000 mm towards the front. None when the wall has no
/// length on screen.
pub(crate) fn dragged_lean(
    start: f64,
    offset: egui::Vec2,
    per_metre: egui::Vec2,
    height: f64,
) -> Option<f64> {
    let along = per_metre.length_sq();
    if along <= f32::EPSILON {
        return None;
    }
    let mm = offset_of_lean(start, height)
        + 1000.0 * f64::from(offset.dot(per_metre)) / f64::from(along);
    lean_degrees(mm, height)
}

/// The lean a typed number gives, in degrees and kept to the most a top may lean; None when it
/// is not a number.
pub(crate) fn typed_lean(text: &str) -> Option<f64> {
    text.parse::<f64>()
        .ok()
        .filter(|d| d.is_finite())
        .map(|d| d.clamp(-MAX_LEAN, MAX_LEAN))
}

/// Sets the lean of a curtain wall in degrees, as one undo step. False when `id` is not one.
pub(crate) fn commit_lean(doc: &mut Document, id: u64, degrees: f64) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
    {
        return false;
    }
    doc.edit_opo(id, |o| {
        o.values.insert("lean".to_owned(), json!(degrees));
    });
    true
}

/// The base line's middle, the front and the height of a curtain wall, with its lean. None for
/// anything else, or a path with no length.
fn lean_frame(doc: &Document, id: u64) -> Option<LeanFrame> {
    let object = doc.opo_object(id).filter(|o| o.opo_type == CURTAIN_TYPE)?;
    let path = object.inputs.get(PATH)?;
    // A wall with corners has a front on each segment, and the lean reads one chord for the whole
    // wall: so a wall with corners gets no lean grip until the lean works per segment.
    if path.len() != 2 {
        return None;
    }
    let (a, b) = (path[0], path[1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let height = object.values.get(HEIGHT).and_then(Value::as_f64)?;
    let lean = object
        .values
        .get("lean")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    Some(LeanFrame {
        mid: [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ],
        normal: [uy, -ux],
        height,
        lean,
    })
}

impl Curva {
    /// Draws the lean grip of the one selected curtain wall, over the top of its middle, and runs
    /// its drag.
    pub(crate) fn paint_curtain_lean(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let Some((id, frame)) = self
            .doc
            .selection()
            .into_iter()
            .find_map(|id| lean_frame(&self.doc, id).map(|frame| (id, frame)))
        else {
            return;
        };
        // Escape ends a lean drag and leaves the lean where it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .lean_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.lean_drag = None;
        }
        let drag = self
            .frames
            .lean_drag
            .clone()
            .filter(|d| d.pane == pane && d.object == id);
        let shown = drag.as_ref().map_or(frame.lean, |d| d.now);

        // The top of the middle, leaned by `lean` degrees towards the front.
        let top_at = |lean: f64| -> Point {
            let off = offset_of_lean(lean, frame.height);
            [
                frame.mid[0] + frame.normal[0] * off,
                frame.mid[1] + frame.normal[1] * off,
                frame.mid[2] + frame.height,
            ]
        };
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let beyond = top_at(shown);
        let beyond = [
            beyond[0] + frame.normal[0] * 1000.0,
            beyond[1] + frame.normal[1] * 1000.0,
            beyond[2],
        ];
        let (Some(at), Some(thousand)) = (screen(top_at(shown)), screen(beyond)) else {
            return;
        };
        // Screen movement for 1000 mm towards the front, so the pointer's movement reads as mm.
        let per_metre = thousand - at;
        let painter = ui.painter_at(rect);
        let square = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP));
        painter.rect_filled(square, 0.0, theme::ACCENT);

        let response = ui.interact(
            square.expand(4.0),
            ui.scope_id().with(("curtain lean", id)),
            egui::Sense::drag(),
        );
        if response.drag_started() {
            self.frames.lean_drag = Some(LeanDrag {
                pane,
                object: id,
                start: frame.lean,
                now: frame.lean,
                offset: egui::Vec2::ZERO,
                typed: String::new(),
            });
        }
        if response.dragged()
            && let Some(mut current) = self.frames.lean_drag.clone()
            && current.pane == pane
            && current.object == id
        {
            current.offset += response.drag_delta();
            if current.typed.is_empty()
                && let Some(deg) =
                    dragged_lean(current.start, current.offset, per_metre, frame.height)
            {
                current.now = deg;
            }
            // Digits, a point or a minus typed while the grip is held set the lean in degrees, and
            // Backspace takes one away.
            let typed = ui.input(|i| {
                let mut text = current.typed.clone();
                for event in &i.events {
                    match event {
                        egui::Event::Text(s) => {
                            text.extend(
                                s.chars()
                                    .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-'),
                            );
                        }
                        egui::Event::Key {
                            key: egui::Key::Backspace,
                            pressed: true,
                            ..
                        } => {
                            text.pop();
                        }
                        _ => {}
                    }
                }
                text
            });
            if typed != current.typed {
                current.typed = typed;
                if let Some(deg) = typed_lean(&current.typed) {
                    current.now = deg;
                }
            }
            self.frames.lean_drag = Some(current);
        }
        if response.drag_stopped()
            && self
                .frames
                .lean_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
            && let Some(done) = self.frames.lean_drag.take()
            && (done.now - done.start).abs() > f64::EPSILON
        {
            commit_lean(&mut self.doc, id, done.now);
        }
        if let Some(drag) = self
            .frames
            .lean_drag
            .as_ref()
            .filter(|d| d.pane == pane && d.object == id)
        {
            let label = format!("Lean {:.1}°", drag.now);
            painter.text(
                at + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                theme::ACCENT,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    /// A curtain wall along the x axis, 6 m long and 3 m high, leaning `lean` degrees.
    fn curtain(doc: &mut Document, lean: f64) -> u64 {
        let mut wall = OpoObject::new(CURTAIN_TYPE);
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        wall.values.insert(HEIGHT.to_owned(), json!(3000.0));
        wall.values.insert("lean".to_owned(), json!(lean));
        doc.add_opo(wall)
    }

    #[test]
    fn an_upright_wall_leans_nothing_and_a_45_degree_top_is_its_height() {
        assert_eq!(lean_degrees(0.0, 3000.0), Some(0.0));
        let degrees = lean_degrees(3000.0, 3000.0).expect("a height");
        assert!((degrees - 45.0).abs() < 1e-9);
        assert_eq!(lean_degrees(1.0, 0.0), None, "no height, no lean");
    }

    #[test]
    fn a_lean_is_kept_to_the_most_a_top_may_lean() {
        assert_eq!(lean_degrees(1.0e9, 3000.0), Some(MAX_LEAN));
        assert_eq!(lean_degrees(-1.0e9, 3000.0), Some(-MAX_LEAN));
    }

    #[test]
    fn a_drag_across_the_wall_leans_the_top_by_its_movement() {
        // 1000 mm of movement over a 2000 mm wall: atan(1/2) degrees.
        let lean = dragged_lean(0.0, egui::vec2(100.0, 0.0), egui::vec2(100.0, 0.0), 2000.0)
            .expect("a length on screen");
        assert!((lean - 0.5_f64.atan().to_degrees()).abs() < 1e-6);
        assert_eq!(
            dragged_lean(0.0, egui::vec2(1.0, 0.0), egui::Vec2::ZERO, 2000.0),
            None,
            "a wall with no length on screen does not lean"
        );
    }

    #[test]
    fn a_typed_lean_is_in_degrees_and_kept_to_the_limit() {
        assert_eq!(typed_lean("12.5"), Some(12.5));
        assert_eq!(typed_lean("-7"), Some(-7.0));
        assert_eq!(typed_lean("200"), Some(MAX_LEAN));
        assert_eq!(typed_lean(""), None);
        assert_eq!(typed_lean("inf"), None);
    }

    #[test]
    fn the_front_is_the_right_of_the_path_and_the_lean_is_read_from_the_wall() {
        let mut doc = Document::default();
        let id = curtain(&mut doc, 10.0);
        let frame = lean_frame(&doc, id).expect("a curtain wall with a path and height");
        assert_eq!(frame.mid, [3000.0, 0.0, 0.0]);
        assert_eq!(
            frame.normal,
            [0.0, 1.0],
            "the path runs along +x: its right is -y"
        );
        assert_eq!(frame.height, 3000.0);
        assert_eq!(frame.lean, 10.0);
    }

    #[test]
    fn a_committed_lean_is_one_undo_step_and_only_a_curtain_wall_takes_it() {
        let mut doc = Document::default();
        let id = curtain(&mut doc, 0.0);
        assert!(commit_lean(&mut doc, id, 15.0));
        let lean = |doc: &Document| {
            doc.opo_object(id)
                .and_then(|o| o.values.get("lean"))
                .and_then(Value::as_f64)
        };
        assert_eq!(lean(&doc), Some(15.0));
        assert!(doc.undo());
        assert_eq!(lean(&doc), Some(0.0));
        let plain = doc.add_opo(OpoObject::new("IfcWall"));
        assert!(!commit_lean(&mut doc, plain, 5.0));
    }

    #[test]
    fn a_wall_with_corners_has_no_lean_grip_until_the_lean_works_per_segment() {
        let mut doc = Document::default();
        let id = curtain(&mut doc, 0.0);
        if let Some(wall) = doc.opo_object(id).cloned() {
            let mut bent = wall;
            bent.inputs.insert(
                PATH.to_owned(),
                vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]],
            );
            let bent_id = doc.add_opo(bent);
            assert_eq!(lean_frame(&doc, bent_id), None);
        }
        assert!(
            lean_frame(&doc, id).is_some(),
            "a straight wall still leans"
        );
    }
}
