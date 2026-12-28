//! The dimensions of a selected door or window in its wall: its width, its sill height, and its
//! distance to each neighbour (or to the wall's end). Each number is clickable and takes a typed
//! value as one undo step. Placement is `dimension_layout`'s, one tier further out than a wall's
//! own dimensions, so the two never share a line.

use crate::dimension_edit::{Typing, typed_value, typing_field};
use crate::dimension_layout::{self, place_dimension_at};
use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::settings;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::opo::OpoObject;
use curva_document::{Document, Shape};
use curva_kernel::Point;
use serde_json::json;

/// Which number of an opening is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Width,
    Sill,
    /// The distance from the opening to the end before it (or the wall's start).
    Start,
    /// The distance from the opening to the end after it (or the wall's end).
    End,
    /// The opening's height, from its foot to its head.
    Height,
}

/// A typed value for an opening's number, in the pane it was clicked in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OpeningEdit {
    pub(crate) pane: usize,
    pub(crate) opening: u64,
    pub(crate) part: Part,
    pub(crate) text: String,
}

/// The number a stored value gives, in millimetres (values are kept in metres).
fn stored_mm(opening: &OpoObject, key: &str) -> Option<f64> {
    opening
        .values
        .get(key)
        .and_then(serde_json::Value::as_f64)
        .map(|metres| metres * 1000.0)
}

/// The type's own default for a parameter, in millimetres. An object stores only what differs
/// from it, so this is what it has when a value is not stored.
fn default_mm(opening: &OpoObject, key: &str) -> Option<f64> {
    settings::parameters(&opening.opo_type)
        .iter()
        .find(|p| p.name == key)
        .and_then(|p| p.default.as_f64())
        .map(|metres| metres * 1000.0)
}

/// A length of an opening, in millimetres, the way the builder reads it: the object's own value,
/// then its style's named size, then the type's default.
fn length_mm(opening: &OpoObject, key: &str) -> Option<f64> {
    stored_mm(opening, key).or_else(|| default_mm(opening, key))
}

/// A length in millimetres as its edit field shows it: in the model's unit, without trailing zeros.
fn field_text(doc: &Document, mm: f64) -> String {
    let shown = format!("{:.3}", in_model_unit(doc, mm));
    shown.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A length given in millimetres, in the model's unit, as the rest of the model's sizes are written.
fn in_model_unit(doc: &Document, mm: f64) -> f64 {
    mm / doc.state().unit.millimetres()
}

/// The width of an opening in millimetres: a window's `width`, a door's `nominal_width`.
pub(crate) fn width_mm(opening: &OpoObject) -> Option<f64> {
    let key = if opening.opo_type == WINDOW_TYPE {
        "width"
    } else {
        "nominal_width"
    };
    length_mm(opening, key)
}

/// The height of an opening in millimetres: a window's `height`, a door's `nominal_height`.
pub(crate) fn height_mm(opening: &OpoObject) -> Option<f64> {
    let key = if opening.opo_type == WINDOW_TYPE {
        "height"
    } else {
        "nominal_height"
    };
    length_mm(opening, key)
}

/// A window's sill height in millimetres, from its own value or the type's; a door has none.
pub(crate) fn sill_mm(opening: &OpoObject) -> Option<f64> {
    if opening.opo_type != WINDOW_TYPE {
        return None;
    }
    stored_mm(opening, "sill_height").or_else(|| default_mm(opening, "sill_height"))
}

/// The other openings of a wall, as (distance, width) in millimetres, leaving out `this`.
pub(crate) fn others_in(doc: &Document, wall: u64, this: u64) -> Vec<(f64, f64)> {
    let unit_mm = doc.state().unit.millimetres();
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if o.id != this && is_opening(&x.opo_type) => {
                let host = x.host.as_ref().filter(|h| h.wall == wall)?;
                let width = width_mm(x)?;
                Some((host.distance * unit_mm - width / 2.0, width))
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
        Part::Height if opening.opo_type == WINDOW_TYPE => "height",
        Part::Height => "nominal_height",
        _ => return false,
    };
    let positive = matches!(part, Part::Width | Part::Height);
    if !mm.is_finite() || (positive && mm <= 0.0) {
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
    let (Some(host), Some(width)) = (opening.host, width_mm(opening)) else {
        return false;
    };
    let Some(wall_length) = wall_length_mm(doc, host.wall) else {
        return false;
    };
    let unit_mm = doc.state().unit.millimetres();
    let others = others_in(doc, host.wall, id);
    let edge = host.distance * unit_mm - width / 2.0;
    let (left, right) = bounds(edge, width, &others, wall_length);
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
            h.distance = (distance + width / 2.0) / unit_mm;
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
    Some(crate::wall_dimensions::plan_length(*a, *b) * doc.state().unit.millimetres())
}

/// One number of a selected opening, with the marks that carry it.
pub(crate) struct Number {
    pub(crate) part: Part,
    pub(crate) value: f64,
    pub(crate) text: String,
    pub(crate) marks: dimension_layout::Placement,
}

/// The numbers to draw for the one selected opening, placed on screen. `screen` maps a model
/// point to the screen, or `None` when it is not visible: a camera, or a plain scale in a test.
/// Empty when the object is not a door or window in a wall, or when its longest side on screen is
/// under the size at which dimensions show.
/// An opening's place along its wall, in millimetres: the wall's first point and the direction
/// along it, the opening's distance and width, its sill and height, and the edges that bound it.
struct Place {
    a: Point,
    dir: [f64; 2],
    distance: f64,
    width: f64,
    sill: Option<f64>,
    height: f64,
    left: f64,
    right: f64,
    /// Millimetres per model unit, to place points in the model.
    unit_mm: f64,
}

impl Place {
    /// A point along the wall at `d` millimetres, and `z` millimetres above its base.
    fn point(&self, d: f64, z: f64) -> Point {
        let k = 1.0 / self.unit_mm;
        [
            self.a[0] + self.dir[0] * d * k,
            self.a[1] + self.dir[1] * d * k,
            self.a[2] + z * k,
        ]
    }

    /// The height of the opening's foot above its wall's base: its sill, or 0.
    fn base(&self) -> f64 {
        self.sill.unwrap_or(0.0)
    }

    /// The height of the opening's head above its wall's base.
    fn top(&self) -> f64 {
        self.base() + self.height
    }
}

/// The place of an opening in its wall, or None for anything that is not one.
fn place_of(doc: &Document, id: u64) -> Option<Place> {
    let opening = doc.opo_object(id).filter(|o| is_opening(&o.opo_type))?;
    let host = opening.host?;
    let width = width_mm(opening)?;
    let ends = crate::wall_edit::corners(doc, host.wall);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let length = crate::wall_dimensions::plan_length(*a, *b);
    if length <= f64::EPSILON {
        return None;
    }
    let dir = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let unit_mm = doc.state().unit.millimetres();
    let others = others_in(doc, host.wall, id);
    let edge = host.distance * unit_mm - width / 2.0;
    let (left, right) = bounds(edge, width, &others, length * unit_mm);
    Some(Place {
        a: *a,
        dir,
        distance: host.distance * unit_mm - width / 2.0,
        unit_mm,
        width,
        sill: sill_mm(opening),
        height: height_mm(opening).unwrap_or(0.0),
        left,
        right,
    })
}

pub(crate) fn opening_numbers(
    doc: &Document,
    id: u64,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
) -> Vec<Number> {
    let Some(place) = place_of(doc, id) else {
        return Vec::new();
    };
    // The opening's own longest side on screen: its width, or its height from the sill up.
    let (d, w) = (place.distance, place.width);
    let corners: Vec<egui::Pos2> = [
        place.point(d, place.base()),
        place.point(d + w, place.base()),
        place.point(d, place.top()),
        place.point(d + w, place.top()),
    ]
    .into_iter()
    .filter_map(screen)
    .collect();
    if !dimension_layout::shows_handles(dimension_layout::screen_extent(&corners)) {
        return Vec::new();
    }
    let mut numbers = Vec::new();
    push_width_and_gaps(&place, screen, &mut numbers);
    push_sill(&place, screen, &mut numbers);
    push_height(&place, screen, &mut numbers);
    numbers
}

/// The opening's height, from its foot to its head, beside its far (right-hand) edge.
fn push_height(
    place: &Place,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    numbers: &mut Vec<Number>,
) {
    if place.height <= 0.0 {
        return;
    }
    let edge = place.distance + place.width;
    if let (Some(foot), Some(head)) = (
        screen(place.point(edge, place.base())),
        screen(place.point(edge, place.top())),
    ) && let Some(marks) = place_dimension_at(
        foot,
        head,
        egui::vec2(1.0, 0.0),
        crate::ui_kit::DIMENSION_OFFSET,
    ) {
        numbers.push(Number {
            part: Part::Height,
            value: place.height,
            text: format!("{:.0}", place.height),
            marks,
        });
    }
}

/// The width along the foot, and the gaps to the openings or wall ends on either side.
fn push_width_and_gaps(
    place: &Place,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    numbers: &mut Vec<Number>,
) {
    let (d, w) = (place.distance, place.width);
    let s0 = screen(place.point(d, 0.0));
    let s1 = screen(place.point(d + w, 0.0));
    if let (Some(s0), Some(s1)) = (s0, s1)
        && let Some(marks) = dimension_layout::place_label(s0, s1)
    {
        numbers.push(Number {
            part: Part::Width,
            value: w,
            text: format!("{w:.0}"),
            marks,
        });
    }
    let gap_start = d - place.left;
    if let (Some(from), Some(s0)) = (screen(place.point(place.left, 0.0)), s0)
        && let Some(marks) = dimension_layout::place_label(from, s0)
    {
        numbers.push(Number {
            part: Part::Start,
            value: gap_start,
            text: format!("{gap_start:.0}"),
            marks,
        });
    }
    let gap_end = place.right - (d + w);
    if let (Some(s1), Some(to)) = (s1, screen(place.point(place.right, 0.0)))
        && let Some(marks) = dimension_layout::place_label(s1, to)
    {
        numbers.push(Number {
            part: Part::End,
            value: gap_end,
            text: format!("{gap_end:.0}"),
            marks,
        });
    }
}

/// The sill's height, from the foot of the opening up, beside it.
fn push_sill(
    place: &Place,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    numbers: &mut Vec<Number>,
) {
    let Some(sill) = place.sill else {
        return;
    };
    let d = place.distance;
    if let (Some(foot), Some(head)) = (screen(place.point(d, 0.0)), screen(place.point(d, sill)))
        && let Some(marks) = place_dimension_at(
            foot,
            head,
            egui::vec2(-1.0, 0.0),
            crate::ui_kit::DIMENSION_OFFSET,
        )
    {
        numbers.push(Number {
            part: Part::Sill,
            value: sill,
            text: format!("{sill:.0}"),
            marks,
        });
    }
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
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let numbers = opening_numbers(&self.doc, id, &screen);
        if numbers.is_empty() {
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        for number in &numbers {
            grips::dimension_marks(&painter, &number.marks, colour);
        }

        for number in numbers {
            let editing = self
                .frames
                .opening_edit
                .as_ref()
                .is_some_and(|e| e.pane == pane && e.opening == id && e.part == number.part);
            if editing {
                self.opening_field(ui, number.marks.label);
                continue;
            }
            let label_rect = grips::number_label(
                &painter,
                number.marks.label,
                egui::Align2::CENTER_CENTER,
                &number.text,
                &font,
                colour,
            );
            let hint = match number.part {
                Part::Width => format!("Width {:.0} mm", number.value),
                Part::Sill => format!("Sill height {:.0} mm", number.value),
                Part::Start => format!("Distance to the start {:.0} mm", number.value),
                Part::End => format!("Distance to the end {:.0} mm", number.value),
                Part::Height => format!("Height {:.0} mm", number.value),
            };
            let response = ui.interact(
                label_rect,
                ui.scope_id()
                    .with(("opening dimension", id, number.part as u8)),
                egui::Sense::click(),
            );
            let response = crate::ui_kit::whole_text(response, hint);
            if response.clicked() {
                self.frames.opening_edit = Some(OpeningEdit {
                    pane,
                    opening: id,
                    part: number.part,
                    text: field_text(&self.doc, number.value),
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
        let key = ui.make_persistent_id(("opening edit", edit.opening));
        match typing_field(ui, key, &mut edit.text, field) {
            Typing::Pending => {}
            Typing::Cancel => self.frames.opening_edit = None,
            Typing::Apply => {
                let Some(edit) = self.frames.opening_edit.take() else {
                    return;
                };
                let Some(value) = typed_value(&edit.text) else {
                    self.refuse_typed_length();
                    return;
                };
                // The field is in the model's unit; the openings are set in millimetres.
                let mm = value * self.doc.state().unit.millimetres();
                match edit.part {
                    Part::Width | Part::Sill | Part::Height => {
                        set_size(&mut self.doc, edit.opening, edit.part, value);
                    }
                    Part::Start | Part::End => {
                        set_gap(&mut self.doc, edit.opening, edit.part, mm);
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
        // The window ends at 1500, so the door's left edge is at 2000 and its centre at 2450.
        assert!((distance_of(&doc, door) - 2450.0).abs() < 1e-6);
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
        assert!(set_gap(&mut doc, window, Part::End, 1000.0));
        // The door after the window starts at 2550 (its left edge), so a gap of 1000 puts the window's
        // left edge at 550 and its centre at 1050.
        assert!((distance_of(&doc, window) - 1050.0).abs() < 1e-6);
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

    /// In a metre model the gaps are measured in millimetres: a window 1 m wide at 1 m (centre) in a 5 m
    /// wall, with a 0.9 m door at 3 m, has its left edge at 500 mm and its right gap to the door's
    /// left edge at 2550 mm. A typed end gap of 500 mm moves the window to a centre of 1.55 m.
    #[test]
    fn the_gaps_in_a_metre_model_are_in_millimetres() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]),
        );
        let mut window = OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 1.0));
        window.values.insert("width".to_owned(), json!(1.0));
        let window = doc.add_opo(window);
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 3.0));
        door.values.insert("nominal_width".to_owned(), json!(0.9));
        doc.add_opo(door);
        let place = place_of(&doc, window).expect("the window is in its wall");
        assert!(
            (place.distance - 500.0).abs() < 1e-9,
            "left edge in millimetres"
        );
        assert!(
            (place.right - 2550.0).abs() < 1e-9,
            "right gap in millimetres"
        );
        assert!(set_gap(&mut doc, window, Part::End, 500.0));
        let centre = distance_of(&doc, window);
        assert!(
            (centre - 1.55).abs() < 1e-9,
            "stored in model units, metres here"
        );
    }

    #[test]
    fn a_typed_height_is_stored_in_metres_for_a_window_and_a_door() {
        let (mut doc, _, window, door) = wall_with_openings();
        assert!(set_size(&mut doc, window, Part::Height, 1500.0));
        let height = doc.opo_object(window).expect("a window").values["height"].as_f64();
        assert_eq!(height, Some(1.5));
        assert!(set_size(&mut doc, door, Part::Height, 2100.0));
        let nominal = doc.opo_object(door).expect("a door").values["nominal_height"].as_f64();
        assert_eq!(nominal, Some(2.1));
        assert!(
            !set_size(&mut doc, window, Part::Height, 0.0),
            "a height is a size"
        );
    }
}

#[cfg(test)]
mod numbers_tests {
    use super::*;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::opo::{Host, PATH};

    /// A 6 m wall along X, with a window 1 m wide and 1.2 m high at 1 m on a sill of 900 mm.
    fn wall_and_window() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let mut window = OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 1000.0));
        window
            .values
            .insert("panel_1_operation".to_owned(), json!("fixed"));
        let window = doc.add_opo(window);
        (doc, wall, window)
    }

    /// A plan-like view at `scale` pixels per millimetre: model x runs right, model z runs down.
    fn view(scale: f32) -> impl Fn(Point) -> Option<egui::Pos2> {
        move |p: Point| Some(egui::pos2((p[0] as f32) * scale, (-p[2] as f32) * scale))
    }

    #[test]
    fn a_selected_window_in_a_six_metre_wall_gets_its_five_numbers() {
        let (doc, _, window) = wall_and_window();
        // 0.1 px/mm: the window's height is 210 px, well past the 80 px it needs.
        let numbers = opening_numbers(&doc, window, &view(0.1));
        let parts: Vec<Part> = numbers.iter().map(|n| n.part).collect();
        assert_eq!(
            parts,
            vec![
                Part::Width,
                Part::Start,
                Part::End,
                Part::Sill,
                Part::Height
            ]
        );
        let width = numbers
            .iter()
            .find(|n| n.part == Part::Width)
            .expect("width");
        assert_eq!(
            width.text, "1200",
            "the type's width, as the command places it"
        );
        let end = numbers.iter().find(|n| n.part == Part::End).expect("end");
        assert_eq!(
            end.text, "4400",
            "6000 less the window's end at 1600 (its centre at 1000, half its 1200 width each side)"
        );
    }

    #[test]
    fn a_small_window_shows_no_numbers_and_nor_do_objects_outside_a_wall() {
        let (doc, _, window) = wall_and_window();
        assert!(
            opening_numbers(&doc, window, &view(0.01)).is_empty(),
            "under 80 px"
        );
        assert!(
            opening_numbers(&doc, 999_999, &view(0.1)).is_empty(),
            "no such object"
        );
    }

    #[test]
    fn a_door_gets_its_width_and_gaps_but_no_sill() {
        let (mut doc, wall, _) = wall_and_window();
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 3000.0));
        door.values.insert("nominal_width".to_owned(), json!(0.9));
        door.values.insert("nominal_height".to_owned(), json!(2.1));
        let door = doc.add_opo(door);
        let parts: Vec<Part> = opening_numbers(&doc, door, &view(0.1))
            .iter()
            .map(|n| n.part)
            .collect();
        assert_eq!(
            parts,
            vec![Part::Width, Part::Start, Part::End, Part::Height]
        );
    }

    #[test]
    fn the_gap_the_width_and_the_gap_share_one_line_outside_the_wall() {
        let (doc, _, window) = wall_and_window();
        let numbers = opening_numbers(&doc, window, &view(0.1));
        let line = |part: Part| {
            numbers
                .iter()
                .find(|n| n.part == part)
                .expect("a number")
                .marks
                .line
        };
        let (start, width, end) = (line(Part::Start), line(Part::Width), line(Part::End));
        assert!(
            (start[0].y - width[0].y).abs() < 1e-3,
            "start and width on one line"
        );
        assert!(
            (width[0].y - end[0].y).abs() < 1e-3,
            "width and end on one line"
        );
    }

    #[test]
    fn from_above_the_sill_and_height_do_not_show() {
        let (doc, _, window) = wall_and_window();
        let from_above = |p: Point| Some(egui::pos2((p[0] as f32) * 0.1, (p[1] as f32) * 0.1));
        let parts: Vec<Part> = opening_numbers(&doc, window, &from_above)
            .iter()
            .map(|n| n.part)
            .collect();
        assert_eq!(parts, vec![Part::Width, Part::Start, Part::End]);
    }
}

#[cfg(test)]
mod label_unit_tests {
    use super::{in_model_unit, width_mm};
    use curva_architecture::doors::DOOR_TYPE;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, Unit};

    #[test]
    fn the_edit_field_shows_a_900_mm_door_in_the_models_unit() {
        let mut metres = Document::default();
        metres.set_unit(Unit::Metres, false);
        assert_eq!(super::field_text(&metres, 900.0), "0.9");
        let mut millimetres = Document::default();
        millimetres.set_unit(Unit::Millimetres, false);
        assert_eq!(super::field_text(&millimetres, 900.0), "900");
    }

    #[test]
    fn a_900_mm_door_is_900_mm_in_each_unit() {
        // A door stores its width in metres: 0.9 is 900 mm, whatever unit the model is in.
        let door = OpoObject::new(DOOR_TYPE).with_value("nominal_width", serde_json::json!(0.9));
        let mm = width_mm(&door).expect("a width");
        assert!((mm - 900.0).abs() < 1e-9, "{mm}");
        for unit in [Unit::Millimetres, Unit::Metres, Unit::Feet] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            let shown = in_model_unit(&doc, mm);
            assert!(
                (shown * unit.millimetres() - 900.0).abs() < 1e-9,
                "{unit:?}"
            );
        }
    }
}
