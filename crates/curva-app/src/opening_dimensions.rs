//! The dimensions of a selected door or window in its wall: its width, its sill height, and its
//! distance to each neighbour (or to the wall's end). Each number is clickable and takes a typed
//! value as one undo step. Placement is `dimension_layout`'s, one tier further out than a wall's
//! own dimensions, so the two never share a line.

use crate::dimension_layout::{self, place_dimension_at};
use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::opo::OpoObject;
use curva_document::{Document, Shape};
use curva_kernel::Point;
use serde_json::json;

/// The tier of the distances to neighbours, outside a wall's own length, in pixels.
const GAP_OFFSET: f32 = 2.0 * dimension_layout::OFFSET;
/// The tier of the width, outside the distances, in pixels.
const WIDTH_OFFSET: f32 = 3.0 * dimension_layout::OFFSET;

/// Which number of an opening is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Width,
    Sill,
    /// The distance from the opening to the end before it (or the wall's start).
    Start,
    /// The distance from the opening to the end after it (or the wall's end).
    End,
}

/// A typed value for an opening's number, in the pane it was clicked in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OpeningEdit {
    pub(crate) pane: usize,
    pub(crate) opening: u64,
    pub(crate) part: Part,
    pub(crate) text: String,
}

/// The width of an opening in millimetres: a window's `width`, a door's `nominal_width`.
pub(crate) fn width_mm(opening: &OpoObject) -> Option<f64> {
    let key = if opening.opo_type == WINDOW_TYPE {
        "width"
    } else {
        "nominal_width"
    };
    opening
        .values
        .get(key)
        .and_then(serde_json::Value::as_f64)
        .map(|metres| metres * 1000.0)
}

/// A window's sill height in millimetres; a door has none.
pub(crate) fn sill_mm(opening: &OpoObject) -> Option<f64> {
    if opening.opo_type != WINDOW_TYPE {
        return None;
    }
    opening
        .values
        .get("sill_height")
        .and_then(serde_json::Value::as_f64)
        .map(|metres| metres * 1000.0)
}

/// The other openings of a wall, as (distance, width) in millimetres, leaving out `this`.
pub(crate) fn others_in(doc: &Document, wall: u64, this: u64) -> Vec<(f64, f64)> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if o.id != this && is_opening(&x.opo_type) => {
                let host = x.host.as_ref().filter(|h| h.wall == wall)?;
                Some((host.distance, width_mm(x)?))
            }
            _ => None,
        })
        .collect()
}

/// The edges that bound an opening along its wall, in millimetres: the end of the opening before
/// it, or 0, and the start of the one after it, or the wall's length.
pub(crate) fn bounds(
    distance: f64,
    width: f64,
    others: &[(f64, f64)],
    wall_length: f64,
) -> (f64, f64) {
    let left = others
        .iter()
        .filter(|(d, w)| d + w <= distance + 1e-6)
        .map(|(d, w)| d + w)
        .fold(0.0, f64::max);
    let right = others
        .iter()
        .filter(|(d, _)| *d >= distance + width - 1e-6)
        .map(|(d, _)| *d)
        .fold(wall_length, f64::min);
    (left, right)
}

/// Sets an opening's width or sill height, in millimetres, as one undo step. False when the part
/// does not apply to the object, or the value is not a size.
pub(crate) fn set_size(doc: &mut Document, id: u64, part: Part, mm: f64) -> bool {
    let Some(opening) = doc.opo_object(id).filter(|o| is_opening(&o.opo_type)) else {
        return false;
    };
    let key = match part {
        Part::Width if opening.opo_type == WINDOW_TYPE => "width",
        Part::Width => "nominal_width",
        Part::Sill if opening.opo_type == WINDOW_TYPE && mm >= 0.0 => "sill_height",
        _ => return false,
    };
    if !mm.is_finite() || (part == Part::Width && mm <= 0.0) {
        return false;
    }
    let metres = mm / 1000.0;
    doc.edit_opo(id, |o| {
        o.values.insert(key.to_owned(), json!(metres));
    });
    true
}

/// Moves an opening so its distance to the end before it (or after it) is `mm`, as one undo step.
/// False when the opening is not in a wall, or the move would leave the wall.
pub(crate) fn set_gap(doc: &mut Document, id: u64, part: Part, mm: f64) -> bool {
    let Some(opening) = doc.opo_object(id).filter(|o| is_opening(&o.opo_type)) else {
        return false;
    };
    let (Some(host), Some(width)) = (opening.host.clone(), width_mm(opening)) else {
        return false;
    };
    let Some(wall_length) = wall_length_mm(doc, host.wall) else {
        return false;
    };
    let others = others_in(doc, host.wall, id);
    let (left, right) = bounds(host.distance, width, &others, wall_length);
    let distance = match part {
        Part::Start => left + mm,
        Part::End => right - mm - width,
        _ => return false,
    };
    if !mm.is_finite() || mm < 0.0 || distance < -1e-6 || distance + width > wall_length + 1e-6 {
        return false;
    }
    doc.edit_opo(id, |o| {
        if let Some(h) = o.host.as_mut() {
            h.distance = distance;
        }
    });
    true
}

/// A wall's length in millimetres, from its path's ends.
fn wall_length_mm(doc: &Document, wall: u64) -> Option<f64> {
    let ends = crate::wall_edit::corners(doc, wall);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    Some(crate::wall_dimensions::plan_length(*a, *b))
}

impl Curva {
    /// Paints the dimensions of the one selected door or window, and takes a click on a number.
    pub(crate) fn paint_opening_dimensions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            self.frames.opening_edit = None;
            return;
        };
        let id = *id;
        let Some(opening) = self.doc.opo_object(id).filter(|o| is_opening(&o.opo_type)) else {
            return;
        };
        let Some(host) = opening.host.clone() else {
            return;
        };
        let Some(width) = width_mm(opening) else {
            return;
        };
        let sill = sill_mm(opening);
        let wall = host.wall;
        let ends = crate::wall_edit::corners(&self.doc, wall);
        let [a, b] = ends.as_slice() else {
            return;
        };
        let (a, b) = (*a, *b);
        let length = crate::wall_dimensions::plan_length(a, b);
        if length <= f64::EPSILON {
            return;
        }
        let dir = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        // A point along the wall at `d` millimetres, and `z` millimetres above its base.
        let point = |d: f64, z: f64| -> Point { [a[0] + dir[0] * d, a[1] + dir[1] * d, a[2] + z] };
        let distance = host.distance;
        let others = others_in(&self.doc, wall, id);
        let (left, right) = bounds(distance, width, &others, length);

        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        // A wall too small on screen shows none of its openings' dimensions either.
        let (Some(s_a), Some(s_b)) = (screen(a), screen(b)) else {
            return;
        };
        if !dimension_layout::shows_handles(s_a.distance(s_b)) {
            return;
        }
        let (Some(s0), Some(s1)) = (
            screen(point(distance, 0.0)),
            screen(point(distance + width, 0.0)),
        ) else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        let panel = crate::ui_kit::colours::panel();

        let below = egui::vec2(0.0, 1.0);
        let mut numbers: Vec<(Part, f64, String, egui::Pos2)> = Vec::new();
        if let Some(place) = place_dimension_at(s0, s1, below, WIDTH_OFFSET) {
            grips::dimension_marks(&painter, &place, colour);
            numbers.push((Part::Width, width, format!("{width:.0}"), place.label));
        }
        if let Some(from) = screen(point(left, 0.0))
            && let Some(place) = place_dimension_at(from, s0, below, GAP_OFFSET)
        {
            grips::dimension_marks(&painter, &place, colour);
            let gap = distance - left;
            numbers.push((Part::Start, gap, format!("{gap:.0}"), place.label));
        }
        if let Some(to) = screen(point(right, 0.0))
            && let Some(place) = place_dimension_at(s1, to, below, GAP_OFFSET)
        {
            grips::dimension_marks(&painter, &place, colour);
            let gap = right - (distance + width);
            numbers.push((Part::End, gap, format!("{gap:.0}"), place.label));
        }
        if let Some(sill) = sill
            && let (Some(base), Some(top)) =
                (screen(point(distance, 0.0)), screen(point(distance, sill)))
            && let Some(place) =
                place_dimension_at(base, top, egui::vec2(-1.0, 0.0), dimension_layout::OFFSET)
        {
            grips::dimension_marks(&painter, &place, colour);
            numbers.push((Part::Sill, sill, format!("{sill:.0}"), place.label));
        }

        for (part, value, text, at) in numbers {
            let editing = self
                .frames
                .opening_edit
                .as_ref()
                .is_some_and(|e| e.pane == pane && e.opening == id && e.part == part);
            if editing {
                self.opening_field(ui, at);
                continue;
            }
            let label_rect = grips::number_label(
                &painter,
                at,
                egui::Align2::CENTER_CENTER,
                &text,
                &font,
                colour,
                panel,
            );
            let hint = match part {
                Part::Width => format!("Width {value:.0} mm"),
                Part::Sill => format!("Sill height {value:.0} mm"),
                Part::Start => format!("Distance to the start {value:.0} mm"),
                Part::End => format!("Distance to the end {value:.0} mm"),
            };
            let response = ui
                .interact(
                    label_rect,
                    ui.scope_id().with(("opening dimension", id, part as u8)),
                    egui::Sense::click(),
                )
                .on_hover_text(hint);
            if response.clicked() {
                self.frames.opening_edit = Some(OpeningEdit {
                    pane,
                    opening: id,
                    part,
                    text: format!("{value:.0}"),
                });
            }
        }
    }

    /// The field a typed opening value is entered in, at the number's place. Enter applies it as
    /// one undo step; Escape leaves the opening as it was.
    fn opening_field(&mut self, ui: &egui::Ui, at: egui::Pos2) {
        let field = egui::Rect::from_min_size(at - egui::vec2(50.0, 9.0), egui::vec2(100.0, 18.0));
        let Some(edit) = self.frames.opening_edit.as_mut() else {
            return;
        };
        let response = egui::Area::new(ui.make_persistent_id(("opening edit", edit.opening)))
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
            self.frames.opening_edit = None;
        } else if enter && let Some(edit) = self.frames.opening_edit.take() {
            if let Ok(value) = edit.text.trim().parse::<f64>() {
                match edit.part {
                    Part::Width | Part::Sill => {
                        set_size(&mut self.doc, edit.opening, edit.part, value);
                    }
                    Part::Start | Part::End => {
                        set_gap(&mut self.doc, edit.opening, edit.part, value);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::opo::{Host, PATH};

    /// A 5 m wall along +X, a window of 1 m at 1 m with a sill of 900 mm, and a door of 900 mm at
    /// 3 m.
    fn wall_with_openings() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let mut window = OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 1000.0));
        window.values.insert("width".to_owned(), json!(1.0));
        window.values.insert("sill_height".to_owned(), json!(0.9));
        let window = doc.add_opo(window);
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 3000.0));
        door.values.insert("nominal_width".to_owned(), json!(0.9));
        let door = doc.add_opo(door);
        (doc, wall, window, door)
    }

    fn distance_of(doc: &Document, id: u64) -> f64 {
        doc.opo_object(id)
            .and_then(|o| o.host.as_ref())
            .map_or(f64::NAN, |h| h.distance)
    }

    #[test]
    fn the_gaps_are_to_the_neighbour_or_to_the_wall_end() {
        assert_eq!(
            bounds(3000.0, 900.0, &[(1000.0, 1000.0)], 5000.0),
            (2000.0, 5000.0)
        );
        assert_eq!(
            bounds(1000.0, 1000.0, &[(3000.0, 900.0)], 5000.0),
            (0.0, 3000.0)
        );
        assert_eq!(bounds(1000.0, 1000.0, &[], 5000.0), (0.0, 5000.0));
    }

    #[test]
    fn a_typed_start_gap_moves_the_opening_and_undo_puts_it_back() {
        let (mut doc, _, window, door) = wall_with_openings();
        assert!(set_gap(&mut doc, door, Part::Start, 500.0));
        assert!((distance_of(&doc, door) - 2500.0).abs() < 1e-6);
        doc.undo();
        assert!((distance_of(&doc, door) - 3000.0).abs() < 1e-6);
        assert!(
            (distance_of(&doc, window) - 1000.0).abs() < 1e-6,
            "the window stays"
        );
    }

    #[test]
    fn a_typed_end_gap_is_measured_to_the_opening_after_it() {
        let (mut doc, _, window, _) = wall_with_openings();
        assert!(set_gap(&mut doc, window, Part::End, 2000.0));
        // The door after the window starts at 3000, so a gap of 2000 puts the window at 0.
        assert!((distance_of(&doc, window) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn a_typed_width_or_sill_is_stored_in_metres_and_only_where_it_applies() {
        let (mut doc, _, window, door) = wall_with_openings();
        assert!(set_size(&mut doc, window, Part::Width, 1200.0));
        let width = doc.opo_object(window).expect("a window").values["width"].as_f64();
        assert_eq!(width, Some(1.2));
        assert!(set_size(&mut doc, window, Part::Sill, 1100.0));
        let sill = doc.opo_object(window).expect("a window").values["sill_height"].as_f64();
        assert_eq!(sill, Some(1.1));
        assert!(
            !set_size(&mut doc, door, Part::Sill, 1000.0),
            "a door has no sill"
        );
        assert!(
            !set_size(&mut doc, window, Part::Width, 0.0),
            "a width is a size"
        );
        assert!(
            !set_gap(&mut doc, window, Part::End, 9000.0),
            "a gap cannot leave the wall"
        );
    }
}
