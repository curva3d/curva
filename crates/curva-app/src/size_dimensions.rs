//! The sizes of a selected object, drawn over the view as dimensions, each clicked to type a new
//! value. An object type says which sizes it has: a line from one point to another, the side of
//! the screen its number goes on, its value in millimetres, and how a typed value sets it. This
//! module draws them and takes the typed value, so a new object type needs only its list in
//! [`size_lines`].
//!
//! A typed value sets a size from the end of its line nearer the click (`near`, 0 for the start and
//! 1 for the end). The end that moves is that one; the other stays put, where a setter needs it.

use crate::dimension_edit::{Typing, typed_value, typing_field};
use crate::dimension_layout;
use crate::grips;
use crate::ramp_edit::{self, Side};
use crate::*;
use curva_architecture::ramp_object::RAMP_TYPE;
use curva_architecture::ramp_path;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::Shape;
use curva_document::opo::OpoObject;
use curva_kernel::Point;
use serde_json::json;

/// A typed size for one dimension of a selected object, in the pane it was clicked in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SizeEdit {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) index: usize,
    /// The end of the line nearer the click: 0 for its start, 1 for its end.
    pub(crate) near: usize,
    pub(crate) text: String,
}

/// The setter of one size: the object, the typed value in millimetres, and the end that moves (see
/// the module's notes). Returns false when the value is not taken.
pub(crate) type SizeSetter = fn(&mut Document, u64, f64, usize) -> bool;

/// How a typed value sets a size: by a function of the object, or by one segment of a polyline
/// (its index, which a function pointer cannot carry, so segments have their own variant).
#[derive(Clone, Copy)]
pub(crate) enum Setter {
    Fixed(SizeSetter),
    Segment(usize),
    /// A flight of a ramp, by its place in the path.
    RampFlight(usize),
}

impl Setter {
    /// Sets the size to `mm`, moving the end nearer the click (`near`). False when not taken.
    pub(crate) fn apply(self, doc: &mut Document, id: u64, mm: f64, near: usize) -> bool {
        match self {
            Setter::Fixed(set) => set(doc, id, mm, near),
            Setter::Segment(index) => set_segment(doc, id, index, mm, near),
            Setter::RampFlight(leg) => {
                let length = mm * model_per_mm(doc);
                ramp_edit::set_flight_length(doc, id, leg, length, near).is_ok()
            }
        }
    }
}

/// One size of an object: the line it is drawn along, the side of the screen its number goes on,
/// its value in millimetres, and the setter that a typed value calls.
pub(crate) struct SizeLine {
    pub(crate) name: String,
    pub(crate) from: Point,
    pub(crate) to: Point,
    /// Which side of the line its number goes on, on screen.
    pub(crate) prefer: egui::Vec2,
    pub(crate) mm: f64,
    pub(crate) set: Setter,
}

/// The sizes an object has, in the order they are numbered. Empty for an object with none.
pub(crate) fn size_lines(doc: &Document, id: u64) -> Vec<SizeLine> {
    if let Some((start, end)) = plain_line(doc, id) {
        return vec![line_length(doc, start, end)];
    }
    if let Some(circle) = plain_circle(doc, id) {
        return vec![circle_diameter(doc, circle)];
    }
    if let Some(arc) = plain_arc(doc, id) {
        return vec![arc_radius(doc, arc)];
    }
    if let Some(corners) = plain_rectangle(doc, id) {
        return rectangle_sides(doc, &corners);
    }
    if let Some((points, closed)) = plain_polyline(doc, id) {
        return polyline_segments(doc, &points, closed);
    }
    if let Some(line) = extrusion_height(doc, id) {
        return vec![line];
    }
    let Some(object) = doc.opo_object(id) else {
        return Vec::new();
    };
    match object.opo_type.as_str() {
        WALL_TYPE => wall_lines(doc, id, object),
        RAMP_TYPE => ramp_lines(doc, id),
        _ => Vec::new(),
    }
}

/// An extrusion's height: from its base to its top, along the extrusion, in millimetres. Typing it
/// remakes the extrusion from its own record with the new distance.
fn extrusion_height(doc: &Document, id: u64) -> Option<SizeLine> {
    let (from, to, mm) = doc.extrusion_height_line(id)?;
    Some(SizeLine {
        name: "Height".into(),
        from,
        to,
        prefer: egui::vec2(0.0, 1.0),
        mm,
        set: Setter::Fixed(set_extrusion_height),
    })
}

/// Sets an extrusion's distance from a typed height in millimetres, in the model's units.
fn set_extrusion_height(doc: &mut Document, id: u64, mm: f64, _near: usize) -> bool {
    let distance = mm * model_per_mm(doc);
    doc.set_extrude_distance(id, distance)
}

/// A polyline with many segments shows only the one nearest the pointer, to keep the view calm.
/// None when there are few enough segments to show them all.
fn crowded_focus(
    ui: &egui::Ui,
    lines: &[SizeLine],
    ends: &[Option<(egui::Pos2, egui::Pos2)>],
) -> Option<Option<usize>> {
    let segments: Vec<usize> = (0..lines.len())
        .filter(|&i| matches!(lines[i].set, Setter::Segment(_)))
        .collect();
    (segments.len() > CROWDED_SEGMENTS)
        .then(|| nearest_segment(&segments, ends, ui.input(|i| i.pointer.hover_pos())))
}

/// The ends of a plain straight line, if the object is one.
fn plain_line(doc: &Document, id: u64) -> Option<(Point, Point)> {
    match &doc.state().object(id)?.shape {
        Shape::Curve(curva_kernel::Curve::Line { start, end }) => Some((*start, *end)),
        _ => None,
    }
}

/// A plain circle's centre, radius and plane's X and Y directions, if the object is one.
type Circle = (Point, f64, Point, Point);

fn plain_circle(doc: &Document, id: u64) -> Option<Circle> {
    match &doc.state().object(id)?.shape {
        Shape::Curve(curva_kernel::Curve::Circle {
            centre,
            radius,
            x,
            y,
        }) => Some((*centre, *radius, *x, *y)),
        _ => None,
    }
}

/// A plain circle's diameter, drawn across its centre along its plane's X direction.
fn circle_diameter(doc: &Document, circle: Circle) -> SizeLine {
    let (centre, radius, x, _) = circle;
    let across = |sign: f64| -> Point { std::array::from_fn(|k| centre[k] + sign * radius * x[k]) };
    SizeLine {
        name: "Diameter".into(),
        from: across(-1.0),
        to: across(1.0),
        prefer: egui::vec2(0.0, 1.0),
        mm: mm_of(doc, 2.0 * radius),
        set: Setter::Fixed(set_circle_diameter),
    }
}

/// Sets a plain circle's diameter, keeping its centre and plane. False for an object that is not
/// a circle, or a diameter that is not positive.
pub(crate) fn set_circle_diameter(doc: &mut Document, id: u64, mm: f64, _near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let Some((centre, _, x, y)) = plain_circle(doc, id) else {
        return false;
    };
    let radius = mm / 2.0 * model_per_mm(doc);
    match curva_kernel::Curve::circle_on(centre, radius, x, y) {
        Ok(curve) => {
            doc.replace_shape(id, Shape::Curve(curve));
            true
        }
        Err(_) => false,
    }
}

/// The corners of a plain rectangle: a closed four-point polyline with square corners.
fn plain_rectangle(doc: &Document, id: u64) -> Option<Vec<Point>> {
    let Shape::Curve(curva_kernel::Curve::Polyline {
        points,
        closed: true,
    }) = &doc.state().object(id)?.shape
    else {
        return None;
    };
    if points.len() != 4 {
        return None;
    }
    let square = (0..4).all(|i| {
        let (p, q, r) = (points[i], points[(i + 1) % 4], points[(i + 2) % 4]);
        let (a, b): (Point, Point) = (
            std::array::from_fn(|k| p[k] - q[k]),
            std::array::from_fn(|k| r[k] - q[k]),
        );
        let dot: f64 = (0..3).map(|k| a[k] * b[k]).sum();
        let (la, lb) = (
            (0..3).map(|k| a[k] * a[k]).sum::<f64>().sqrt(),
            (0..3).map(|k| b[k] * b[k]).sum::<f64>().sqrt(),
        );
        la > f64::EPSILON && lb > f64::EPSILON && dot.abs() <= 1e-6 * la * lb
    });
    square.then(|| points.clone())
}

/// A rectangle's two sides, each a size row: its length, from one corner to the next.
fn rectangle_sides(doc: &Document, corners: &[Point]) -> Vec<SizeLine> {
    let side = |i: usize| -> (Point, Point) { (corners[i], corners[(i + 1) % 4]) };
    let (a0, a1) = side(0);
    let (b0, b1) = side(1);
    let length = |p: Point, q: Point| (0..3).map(|k| (q[k] - p[k]).powi(2)).sum::<f64>().sqrt();
    vec![
        SizeLine {
            name: "Side 1".into(),
            from: a0,
            to: a1,
            prefer: egui::vec2(0.0, 1.0),
            mm: mm_of(doc, length(a0, a1)),
            set: Setter::Fixed(set_rectangle_side_1),
        },
        SizeLine {
            name: "Side 2".into(),
            from: b0,
            to: b1,
            prefer: egui::vec2(1.0, 0.0),
            mm: mm_of(doc, length(b0, b1)),
            set: Setter::Fixed(set_rectangle_side_2),
        },
    ]
}

/// Sets the first side of a rectangle. See [`set_rectangle_side`].
fn set_rectangle_side_1(doc: &mut Document, id: u64, mm: f64, near: usize) -> bool {
    set_rectangle_side(doc, id, 0, mm, near)
}

/// Sets the second side of a rectangle. See [`set_rectangle_side`].
fn set_rectangle_side_2(doc: &mut Document, id: u64, mm: f64, near: usize) -> bool {
    set_rectangle_side(doc, id, 1, mm, near)
}

/// Sets one side of a rectangle to a typed length. The corner nearer the click moves along the side
/// and the opposite side moves with it, so the rectangle stays square; the other two corners stay.
/// False for an object that is not a rectangle, or a length that is not positive.
fn set_rectangle_side(doc: &mut Document, id: u64, side: usize, mm: f64, near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let Some(corners) = plain_rectangle(doc, id) else {
        return false;
    };
    let start = side;
    let end = (side + 1) % 4;
    let (moving, fixed) = if near == 0 {
        (start, end)
    } else {
        (end, start)
    };
    let other = if (fixed + 1) % 4 == moving {
        (fixed + 3) % 4
    } else {
        (fixed + 1) % 4
    };
    let opposite = (fixed + 2) % 4;
    let (c_m, c_f) = (corners[moving], corners[fixed]);
    let delta: [f64; 3] = std::array::from_fn(|k| c_m[k] - c_f[k]);
    let len = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
    if len <= f64::EPSILON {
        return false;
    }
    let scale = mm * model_per_mm(doc) / len;
    let new_moving: Point = std::array::from_fn(|k| c_f[k] + delta[k] * scale);
    let new_opposite: Point = std::array::from_fn(|k| corners[other][k] + delta[k] * scale);
    let mut made = corners.clone();
    made[moving] = new_moving;
    made[opposite] = new_opposite;
    match curva_kernel::Curve::polyline(made, true) {
        Ok(curve) => {
            doc.replace_shape(id, Shape::Curve(curve));
            true
        }
        Err(_) => false,
    }
}

/// A plain arc's centre, radius, plane directions and sweep, if the object is one.
type PlainArc = (Point, f64, Point, Point, f64);

fn plain_arc(doc: &Document, id: u64) -> Option<PlainArc> {
    match &doc.state().object(id)?.shape {
        Shape::Curve(curva_kernel::Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        }) => Some((*centre, *radius, *x, *y, *sweep)),
        _ => None,
    }
}

/// An arc's radius: from its centre along its start direction, to the arc.
fn arc_radius(doc: &Document, arc: PlainArc) -> SizeLine {
    let (centre, radius, x, _, _) = arc;
    SizeLine {
        name: "Radius".into(),
        from: centre,
        to: std::array::from_fn(|k| centre[k] + radius * x[k]),
        prefer: egui::vec2(0.0, 1.0),
        mm: mm_of(doc, radius),
        set: Setter::Fixed(set_arc_radius),
    }
}

/// Sets an arc's radius, keeping its centre, plane and sweep. False for an object that is not an
/// arc, or a radius that is not positive.
pub(crate) fn set_arc_radius(doc: &mut Document, id: u64, mm: f64, _near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let Some((centre, _, x, y, sweep)) = plain_arc(doc, id) else {
        return false;
    };
    let radius = mm * model_per_mm(doc);
    doc.replace_shape(
        id,
        Shape::Curve(curva_kernel::Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        }),
    );
    true
}

/// The points and closedness of a plain polyline (a rectangle is handled before it).
fn plain_polyline(doc: &Document, id: u64) -> Option<(Vec<Point>, bool)> {
    match &doc.state().object(id)?.shape {
        Shape::Curve(curva_kernel::Curve::Polyline { points, closed }) if points.len() >= 2 => {
            Some((points.clone(), *closed))
        }
        _ => None,
    }
}

/// A polyline's segments, each a size row, in order. Every segment has one, however many there are.
fn polyline_segments(doc: &Document, points: &[Point], closed: bool) -> Vec<SizeLine> {
    let n = points.len();
    let count = if closed { n } else { n - 1 };
    (0..count)
        .map(|i| {
            let (from, to) = (points[i], points[(i + 1) % n]);
            let length = (0..3)
                .map(|k| (to[k] - from[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            SizeLine {
                name: format!("Segment {}", i + 1),
                from,
                to,
                prefer: egui::vec2(0.0, 1.0),
                mm: mm_of(doc, length),
                set: Setter::Segment(i),
            }
        })
        .collect()
}

/// A polyline with more segments than this shows only the one nearest the pointer.
const CROWDED_SEGMENTS: usize = 24;

/// The segment whose middle is nearest the pointer, among the segments on screen. None without a
/// pointer, so no segment shows then.
fn nearest_segment(
    segments: &[usize],
    ends: &[Option<(egui::Pos2, egui::Pos2)>],
    pointer: Option<egui::Pos2>,
) -> Option<usize> {
    let pointer = pointer?;
    segments
        .iter()
        .filter_map(|&i| {
            let (a, b) = ends[i]?;
            let middle = egui::pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            Some((i, pointer.distance(middle)))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(i, _)| i)
}

/// Sets segment `index` of a polyline to a typed length. The point nearer the click moves along
/// the segment; the other point and the rest of the polyline stay. False when there is no such
/// segment, or a length that is not positive.
fn set_segment(doc: &mut Document, id: u64, index: usize, mm: f64, near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let Some((mut points, closed)) = plain_polyline(doc, id) else {
        return false;
    };
    let n = points.len();
    if index >= n || (!closed && index + 1 >= n) {
        return false;
    }
    let next = (index + 1) % n;
    let (moving, fixed) = if near == 0 {
        (index, next)
    } else {
        (next, index)
    };
    let delta: [f64; 3] = std::array::from_fn(|k| points[moving][k] - points[fixed][k]);
    let len = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
    if len <= f64::EPSILON {
        return false;
    }
    let scale = mm * model_per_mm(doc) / len;
    points[moving] = std::array::from_fn(|k| points[fixed][k] + delta[k] * scale);
    match curva_kernel::Curve::polyline(points, closed) {
        Ok(curve) => {
            doc.replace_shape(id, Shape::Curve(curve));
            true
        }
        Err(_) => false,
    }
}

/// A plain line's length, from its start to its end.
fn line_length(doc: &Document, start: Point, end: Point) -> SizeLine {
    let length = (0..3)
        .map(|k| (end[k] - start[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    SizeLine {
        name: "Length".into(),
        from: start,
        to: end,
        prefer: egui::vec2(0.0, 1.0),
        mm: mm_of(doc, length),
        set: Setter::Fixed(set_line_length),
    }
}

/// Sets a plain line's length: the end `near` moves along the line, the other end stays. False
/// for an object that is not a line, or a length that is not positive.
pub(crate) fn set_line_length(doc: &mut Document, id: u64, mm: f64, near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let Some((start, end)) = plain_line(doc, id) else {
        return false;
    };
    let (moving, fixed) = if near == 0 {
        (start, end)
    } else {
        (end, start)
    };
    let delta: [f64; 3] = std::array::from_fn(|k| moving[k] - fixed[k]);
    let len = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
    if len <= f64::EPSILON {
        return false;
    }
    let scale = mm * model_per_mm(doc) / len;
    let to: Point = std::array::from_fn(|k| fixed[k] + delta[k] * scale);
    let (a, b) = if near == 0 { (to, end) } else { (start, to) };
    match curva_kernel::Curve::line(a, b) {
        Ok(curve) => {
            doc.replace_shape(id, Shape::Curve(curve));
            true
        }
        Err(_) => false,
    }
}

/// A ramp's sizes: each flight's length, the width across the middle flight, and the rise from its
/// start up to its top. A typed flight length moves one of its ends, a typed width moves the right
/// side, and the ramp's own checks refuse what it cannot be.
fn ramp_lines(doc: &Document, id: u64) -> Vec<SizeLine> {
    let Some((ramp, path)) = ramp_edit::ramp_of(doc, id) else {
        return Vec::new();
    };
    let per_mm = model_per_mm(doc);
    let lifted = |p: Point, by: f64| [p[0], p[1], p[2] + ramp.base_offset + by];
    let mut lines: Vec<SizeLine> = Vec::new();
    for (leg, pair) in path.windows(2).enumerate() {
        // Along the outside of the bend, so the line is clear of the ramp and its other flights.
        let outside = if turns_left(&path, leg) { -1.0 } else { 1.0 };
        let Some(edge) = ramp_path::offset(pair, outside * ramp.width / 2.0) else {
            continue;
        };
        lines.push(SizeLine {
            name: format!("Flight {}", leg + 1),
            from: lifted(edge[0], 0.0),
            to: lifted(edge[1], 0.0),
            prefer: egui::vec2(0.0, 1.0),
            mm: (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]) / per_mm,
            set: Setter::RampFlight(leg),
        });
    }
    let edges = [1.0, -1.0].map(|side| ramp_path::offset(&path, side * ramp.width / 2.0));
    if let [Some(left), Some(right)] = edges {
        let leg = (path.len() - 1) / 2;
        let middle = |edge: &[Point]| {
            let (a, b) = (edge[leg], edge[leg + 1]);
            lifted([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]], 0.0)
        };
        lines.push(SizeLine {
            name: "Width".into(),
            from: middle(&left),
            to: middle(&right),
            prefer: egui::vec2(0.0, -1.0),
            mm: ramp.width / per_mm,
            set: Setter::Fixed(|doc, id, mm, _| {
                let width = mm * model_per_mm(doc);
                ramp_edit::set_width(doc, id, width, Side::Right).is_ok()
            }),
        });
    }
    if let Some(start) = path.first() {
        lines.push(SizeLine {
            name: "Rise".into(),
            from: lifted(*start, 0.0),
            to: lifted(*start, ramp.rise),
            prefer: egui::vec2(-1.0, 0.0),
            mm: ramp.rise / per_mm,
            set: Setter::Fixed(|doc, id, mm, _| {
                let rise = mm * model_per_mm(doc);
                ramp_edit::set_rise(doc, id, rise).is_ok()
            }),
        });
    }
    lines
}

/// Whether a path turns to its left at the end of flight `leg`, or at its start for the last one. A
/// straight one counts as turning left, so its size is on its right.
fn turns_left(path: &[Point], leg: usize) -> bool {
    let corner = (leg + 1).min(path.len().saturating_sub(2)).max(1);
    let [Some(a), Some(b), Some(c)] = [corner - 1, corner, corner + 1].map(|i| path.get(i)) else {
        return true;
    };
    (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) >= 0.0
}

/// A wall's length along its plan line, and its height above its start.
fn wall_lines(doc: &Document, id: u64, wall: &OpoObject) -> Vec<SizeLine> {
    let ends = crate::wall_edit::corners(doc, id);
    let [a, b] = ends.as_slice() else {
        return Vec::new();
    };
    let (a, b) = (*a, *b);
    let length = crate::wall_dimensions::plan_length(a, b);
    let mut lines = vec![SizeLine {
        name: "Length".into(),
        from: a,
        to: b,
        prefer: egui::vec2(0.0, 1.0),
        mm: mm_of(doc, length),
        set: Setter::Fixed(set_wall_length),
    }];
    if let Some(height) = wall
        .values
        .get("unconnected_height")
        .and_then(serde_json::Value::as_f64)
    {
        // The height is kept in metres; the top of the line is that many model units up.
        let mm = height * 1000.0;
        lines.push(SizeLine {
            name: "Height".into(),
            from: a,
            to: [a[0], a[1], a[2] + mm * model_per_mm(doc)],
            prefer: egui::vec2(-1.0, 0.0),
            mm,
            set: Setter::Fixed(set_wall_height),
        });
    }
    if let Some(layers) = wall
        .values
        .get("layers")
        .and_then(serde_json::Value::as_array)
    {
        let alignment = wall
            .values
            .get("location_line")
            .and_then(serde_json::Value::as_str)
            .and_then(curva_architecture::walls::Alignment::from_opo);
        if let Some((left, right)) =
            curva_architecture::wall_thickness::face_distances(alignment, layers)
        {
            let mm = crate::wall_dimensions::thickness_mm(layers);
            lines.push(thickness_line(doc, a, b, left, right, mm));
        }
    }
    lines
}

/// A wall's thickness as a size line across it, from its right face to its left face, at the base.
fn thickness_line(
    doc: &Document,
    a: Point,
    b: Point,
    left_mm: f64,
    right_mm: f64,
    mm: f64,
) -> SizeLine {
    let k = model_per_mm(doc);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    let normal = if len <= f64::EPSILON {
        [0.0, 0.0]
    } else {
        [-dy / len, dx / len]
    };
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let at = |side: f64, dist: f64| -> Point {
        [
            mid[0] + side * normal[0] * dist * k,
            mid[1] + side * normal[1] * dist * k,
            a[2],
        ]
    };
    SizeLine {
        name: "Thickness".into(),
        from: at(-1.0, right_mm),
        to: at(1.0, left_mm),
        prefer: egui::vec2(0.0, 1.0),
        mm,
        set: Setter::Fixed(set_wall_thickness),
    }
}

/// A typed thickness sets the wall's core layer, and the left face stays where it is. Refused for a
/// wall with no core layer, or a value that leaves no core.
fn set_wall_thickness(doc: &mut Document, id: u64, mm: f64, _near: usize) -> bool {
    curva_architecture::wall_thickness::set_thickness_from_face(doc, id, true, mm)
}

/// Model units per millimetre: a length in millimetres times this is the length in the model's own
/// units, whatever its unit is (millimetres, metres, feet or inches).
pub(crate) fn model_per_mm(doc: &Document) -> f64 {
    1.0 / doc.state().unit.millimetres()
}

/// A length in the model's own units, as millimetres.
pub(crate) fn mm_of(doc: &Document, model: f64) -> f64 {
    model * doc.state().unit.millimetres()
}

/// Sets a wall's length: the end `near` moves along the wall, the other end stays, and any wall
/// joined at the moving end stays joined. False for a wall with no two ends, or a length that is
/// not positive.
pub(crate) fn set_wall_length(doc: &mut Document, id: u64, mm: f64, near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    let ends = crate::wall_edit::corners(doc, id);
    let [a, b] = ends.as_slice() else {
        return false;
    };
    let (moving, fixed) = if near == 0 { (*a, *b) } else { (*b, *a) };
    let (dx, dy) = (moving[0] - fixed[0], moving[1] - fixed[1]);
    let len = dx.hypot(dy);
    if len <= f64::EPSILON {
        return false;
    }
    // The typed length is in millimetres; the wall's own points are in model units.
    let model = mm * model_per_mm(doc);
    let to = [
        fixed[0] + dx / len * model,
        fixed[1] + dy / len * model,
        moving[2],
    ];
    let mut drag = crate::wall_edit::CornerDrag::start(moving);
    drag.drag_to(to);
    drag.commit(doc);
    true
}

/// Sets a wall's own height, in millimetres, as its `unconnected_height` in metres.
fn set_wall_height(doc: &mut Document, id: u64, mm: f64, _near: usize) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !doc.opo_object(id).is_some_and(|w| w.opo_type == WALL_TYPE)
    {
        return false;
    }
    doc.edit_opo(id, |wall| {
        wall.values
            .insert("unconnected_height".to_owned(), json!(mm / 1000.0));
    });
    true
}

impl crate::Curva {
    /// Each size line's ends on screen, measured before anything is changed.
    fn size_line_ends(
        &self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        lines: &[SizeLine],
    ) -> Vec<Option<(egui::Pos2, egui::Pos2)>> {
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        lines
            .iter()
            .map(|line| Some((screen(line.from)?, screen(line.to)?)))
            .collect()
    }

    /// Draws the sizes of the one selected object over the view, each a clickable number that
    /// takes a typed value. Nothing for no selection, several objects, or an object with no sizes.
    pub(crate) fn paint_size_lines(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            self.frames.size_edit = None;
            return;
        };
        let id = *id;
        let lines = size_lines(&self.doc, id);
        if lines.is_empty() {
            return;
        }
        let ends = self.size_line_ends(pane, rect, size, &lines);
        let focus = crowded_focus(ui, &lines, &ends);
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        for (index, (line, ends)) in lines.iter().zip(ends).enumerate() {
            let Some((start, end)) = ends else {
                continue;
            };
            if focus.is_some_and(|nearest| {
                matches!(line.set, Setter::Segment(_)) && nearest != Some(index)
            }) {
                continue;
            }
            if !dimension_layout::shows_handles(dimension_layout::screen_extent(&[start, end])) {
                continue;
            }
            let Some(place) = dimension_layout::place_dimension(start, end, line.prefer) else {
                continue;
            };
            grips::dimension_marks(&painter, &place, colour);
            let editing = self
                .frames
                .size_edit
                .as_ref()
                .is_some_and(|e| e.pane == pane && e.object == id && e.index == index);
            if editing {
                self.edit_size_field(ui, id, index, place.label);
                continue;
            }
            let label_rect = grips::number_label(
                &painter,
                place.label,
                egui::Align2::CENTER_CENTER,
                &format!("{:.0}", line.mm),
                &font,
                colour,
            );
            let response = ui.interact(
                label_rect,
                ui.scope_id().with(("size dimension", id, index)),
                egui::Sense::click(),
            );
            let response =
                crate::ui_kit::whole_text(response, format!("{} {:.0} mm", line.name, line.mm));
            if response.clicked() {
                let pointer = response.interact_pointer_pos().unwrap_or(place.label);
                self.frames.size_edit = Some(SizeEdit {
                    pane,
                    object: id,
                    index,
                    near: usize::from(pointer.distance(end) < pointer.distance(start)),
                    text: format!("{:.0}", line.mm),
                });
            }
        }
    }

    /// Shows the typing field over one size's number, and applies the typed value on Enter.
    fn edit_size_field(&mut self, ui: &egui::Ui, id: u64, index: usize, label: egui::Pos2) {
        let field =
            egui::Rect::from_min_size(label - egui::vec2(50.0, 9.0), egui::vec2(100.0, 18.0));
        let key = ui.make_persistent_id(("size edit", id, index));
        let Some(edit) = self.frames.size_edit.as_mut() else {
            return;
        };
        match typing_field(ui, key, &mut edit.text, field) {
            Typing::Pending => {}
            Typing::Cancel => self.frames.size_edit = None,
            Typing::Apply => {
                if let Some(edit) = self.frames.size_edit.take() {
                    match typed_value(&edit.text) {
                        Some(mm) => self.apply_size(edit.object, edit.index, edit.near, mm),
                        None => self.refuse_typed_length(),
                    }
                }
            }
        }
    }

    /// Sets one size of an object to a typed value, as one undo step.
    fn apply_size(&mut self, id: u64, index: usize, near: usize, mm: f64) {
        let lines = size_lines(&self.doc, id);
        if let Some(line) = lines.get(index) {
            line.set.apply(&mut self.doc, id, mm, near);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;
    use curva_document::opo::PATH;

    /// Each flight's size is on the outside of the bend, clear of the ramp, and measures its path.
    #[test]
    fn a_ramps_flights_are_measured_on_the_outside_of_its_bend() {
        for turn in [1.0, -1.0] {
            let mut doc = Document::default();
            let path = vec![
                [0.0; 3],
                [20000.0, 0.0, 0.0],
                [20000.0, 15000.0 * turn, 0.0],
            ];
            let id = doc.add_opo(OpoObject::new(RAMP_TYPE).with_input(PATH, path));
            let lines = size_lines(&doc, id);
            assert_eq!(lines.len(), 4, "two flights, the width and the rise");
            assert!((lines[0].mm - 20000.0).abs() < 1e-6 && (lines[1].mm - 15000.0).abs() < 1e-6);
            assert!((lines[0].from[1] + 600.0 * turn).abs() < 1e-6);
            assert!((lines[1].from[0] - 20600.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_plain_line_has_a_length_and_a_typed_length_sets_it_from_the_end_nearer_the_click() {
        let mut doc = Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [3000.0, 0.0, 0.0]).unwrap());
        let lines = size_lines(&doc, id);
        assert_eq!(lines.len(), 1);
        assert!((lines[0].mm - 3000.0).abs() < 1e-6, "{}", lines[0].mm);
        assert!(lines[0].set.apply(&mut doc, id, 5000.0, 1));
        let after = size_lines(&doc, id);
        assert!((after[0].mm - 5000.0).abs() < 1e-6, "{}", after[0].mm);
        assert_eq!(after[0].from, [0.0; 3]);
    }

    #[test]
    fn a_circle_has_a_diameter_and_a_typed_diameter_sets_its_radius_and_keeps_its_centre() {
        let mut doc = Document::default();
        let id = doc.add(curva_kernel::Curve::circle([1000.0, 0.0, 0.0], 1500.0).unwrap());
        let lines = size_lines(&doc, id);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].name, "Diameter");
        assert!((lines[0].mm - 3000.0).abs() < 1e-6, "{}", lines[0].mm);
        assert!(lines[0].set.apply(&mut doc, id, 4000.0, 0));
        let after = size_lines(&doc, id);
        assert!((after[0].mm - 4000.0).abs() < 1e-6, "{}", after[0].mm);
        assert_eq!(after[0].from, [-1000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_rectangles_side_typed_keeps_it_square_and_the_other_side_stays() {
        let mut doc = Document::default();
        let corners = vec![
            [0.0, 0.0, 0.0],
            [3000.0, 0.0, 0.0],
            [3000.0, 2000.0, 0.0],
            [0.0, 2000.0, 0.0],
        ];
        let id = doc.add(curva_kernel::Curve::polyline(corners, true).unwrap());
        let lines = size_lines(&doc, id);
        assert_eq!(lines.len(), 2);
        assert!((lines[0].mm - 3000.0).abs() < 1e-6 && (lines[1].mm - 2000.0).abs() < 1e-6);
        // The end of side 1 nearer the click moves: the corner at (3000, 0).
        assert!(lines[0].set.apply(&mut doc, id, 4000.0, 1));
        let after = size_lines(&doc, id);
        assert!((after[0].mm - 4000.0).abs() < 1e-6, "{}", after[0].mm);
        assert!((after[1].mm - 2000.0).abs() < 1e-6, "{}", after[1].mm);
        let near_to = |p: Point, q: Point| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-6);
        assert!(near_to(after[0].to, [4000.0, 0.0, 0.0]));
        assert!(near_to(after[1].to, [4000.0, 2000.0, 0.0]));
    }

    #[test]
    fn an_arc_has_a_radius_and_a_typed_radius_keeps_its_centre_and_sweep() {
        let mut doc = Document::default();
        let arc = curva_kernel::Curve::Arc {
            centre: [0.0; 3],
            radius: 1500.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            sweep: std::f64::consts::FRAC_PI_2,
        };
        let id = doc.add(arc);
        let lines = size_lines(&doc, id);
        assert_eq!(lines[0].name, "Radius");
        assert!((lines[0].mm - 1500.0).abs() < 1e-6, "{}", lines[0].mm);
        assert!(lines[0].set.apply(&mut doc, id, 2000.0, 1));
        let after = size_lines(&doc, id);
        assert!((after[0].mm - 2000.0).abs() < 1e-6, "{}", after[0].mm);
    }

    #[test]
    fn a_polyline_segment_typed_moves_its_near_point_and_keeps_the_others() {
        let mut doc = Document::default();
        let id = doc.add(
            curva_kernel::Curve::polyline(
                vec![[0.0; 3], [1000.0, 0.0, 0.0], [1000.0, 2000.0, 0.0]],
                false,
            )
            .unwrap(),
        );
        let lines = size_lines(&doc, id);
        assert_eq!(lines.len(), 2);
        assert!((lines[0].mm - 1000.0).abs() < 1e-6);
        // The point nearer the click on segment 1 is its end, at (1000, 0).
        assert!(lines[0].set.apply(&mut doc, id, 2000.0, 1));
        let after = size_lines(&doc, id);
        assert!((after[0].mm - 2000.0).abs() < 1e-6, "{}", after[0].mm);
        assert_eq!(after[0].from, [0.0; 3]);
        assert_eq!(after[1].to, [1000.0, 2000.0, 0.0]);
    }

    #[test]
    fn a_polyline_of_many_segments_has_a_row_for_each_and_the_pointer_picks_one() {
        let mut doc = Document::default();
        let points: Vec<Point> = (0..31).map(|i| [i as f64 * 1000.0, 0.0, 0.0]).collect();
        let id = doc.add(curva_kernel::Curve::polyline(points, false).unwrap());
        let lines = size_lines(&doc, id);
        assert_eq!(lines.len(), 30);
        assert_eq!(lines[29].name, "Segment 30");
        assert!(lines[29].set.apply(&mut doc, id, 2000.0, 1));
        let after = size_lines(&doc, id);
        assert!((after[29].mm - 2000.0).abs() < 1e-6, "{}", after[29].mm);
        let ends: Vec<Option<(egui::Pos2, egui::Pos2)>> = (0..30)
            .map(|i| {
                let x = i as f32 * 10.0;
                Some((egui::pos2(x, 0.0), egui::pos2(x + 10.0, 0.0)))
            })
            .collect();
        let segments: Vec<usize> = (0..30).collect();
        assert_eq!(
            nearest_segment(&segments, &ends, Some(egui::pos2(124.0, 5.0))),
            Some(12)
        );
        assert_eq!(nearest_segment(&segments, &ends, None), None);
    }

    /// A wall 3 m long along x and 3 m high, in a model drawn in metres.
    fn metre_wall(doc: &mut Document) -> u64 {
        doc.set_unit(curva_document::Unit::Metres, false);
        let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0; 3], [3.0, 0.0, 0.0]]);
        wall.values
            .insert("unconnected_height".to_owned(), json!(3.0));
        doc.add_opo(wall)
    }

    #[test]
    fn a_metre_wall_reads_its_length_and_height_in_millimetres() {
        let mut doc = Document::default();
        let id = metre_wall(&mut doc);
        let lines = size_lines(&doc, id);
        let length = lines
            .iter()
            .find(|l| l.name == "Length")
            .expect("a length line");
        assert!(
            (length.mm - 3000.0).abs() < 1e-6,
            "3 m reads as {} mm",
            length.mm
        );
        let height = lines
            .iter()
            .find(|l| l.name == "Height")
            .expect("a height line");
        assert!(
            (height.mm - 3000.0).abs() < 1e-6,
            "height reads as {} mm",
            height.mm
        );
        // The top of the height line is 3 model units (metres) above the foot.
        assert!((height.to[2] - height.from[2] - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_typed_4000_mm_makes_a_metre_wall_4_m_long() {
        let mut doc = Document::default();
        let id = metre_wall(&mut doc);
        assert!(set_wall_length(&mut doc, id, 4000.0, 1));
        let ends = crate::wall_edit::corners(&doc, id);
        let length = (ends[1][0] - ends[0][0]).hypot(ends[1][1] - ends[0][1]);
        assert!(
            (length - 4.0).abs() < 1e-9,
            "4000 mm made {length} model units, not 4"
        );
    }

    #[test]
    fn an_object_without_sizes_has_no_lines() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new("IfcSlab"));
        assert!(size_lines(&doc, id).is_empty());
    }
}
