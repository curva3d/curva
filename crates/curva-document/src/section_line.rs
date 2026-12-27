//! A section line: the plan line a section is cut along, kept in the model as an object with what
//! the section keeps: which side it looks to, how deep it sees, its reference text, the view it
//! makes. The line is an ordinary curve object, so it
//! moves, copies and undoes like one; its record lives in [`crate::State`] and is saved with it.
//!
//! The view is linked by its id, which a saved view keeps with the file, so renaming the view
//! needs no change here and an undo that brings back an older name still finds it.

use crate::Document;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// One section line: the curve object it is drawn as, and what it keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionLine {
    /// The curve object the line is.
    pub object: u64,
    /// Whether the section looks to the other side of the line.
    pub flip: bool,
    /// How far the section sees from the line, in the model's unit.
    pub depth: f64,
    /// The reference text, such as `A`, that marks the line and its view.
    pub reference: String,
    /// The name of the saved view the line makes, if one has been made. A view renamed or
    /// deleted by hand leaves the name behind, and the line then has no view
    /// ([`Document::section_view_name`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// The arrow at each end of the mark, if it has been changed. `None` is the triangle it has
    /// always been, so files without it keep their look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow: Option<ArrowMark>,
}

mod arrow;
mod jog;
mod marks;

pub use arrow::{ArrowMark, ArrowShape, arrow_outline};
pub use jog::{jog_points, nearest_inner_vertex, nearest_segment, unjog_points};
pub use marks::{mark_shapes, section_mark_objects};

/// The view of a section line with these points, looking to its left (or its right when `flip`):
/// its middle as the target, the side as forward, the line's direction as right and up as the
/// model's up, and the line's length as the distance. `None` for a line with no length.
#[must_use]
pub fn section_frame(points: &[Point], flip: bool) -> Option<(Point, [Point; 3], f64)> {
    // Only the first piece sets the frame: a line of several pieces is cut along that piece.
    let first = *points.first()?;
    let last = *points.get(1)?;
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0.0 {
        return None;
    }
    let sign = if flip { -1.0 } else { 1.0 };
    let forward = [sign * -dy / length, sign * dx / length, 0.0];
    // Forward crossed with up, so the view's right runs along the line.
    let right = [forward[1], -forward[0], 0.0];
    let up = [0.0, 0.0, 1.0];
    let target = [
        (first[0] + last[0]) / 2.0,
        (first[1] + last[1]) / 2.0,
        first[2],
    ];
    Some((target, [forward, right, up], length))
}

/// Why a section line cannot be drawn: a piece runs back over an earlier one across the view.
pub const RUNS_BACK: &str = "A section line cannot run back over an earlier piece across its view: each piece must go on along the view's width.";

/// Below this, two positions along the view's width are the same.
const SPAN_EPSILON: f64 = 1e-9;

/// One piece of a section line that the view sees: where it starts, which way it looks, and its
/// span along the view's right axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    start: Point,
    forward: Point,
    from: f64,
    to: f64,
}

/// The pieces of a section line that the view sees. A piece that runs in the viewing direction
/// (no span along the right axis) cuts nothing to see and is left out. Err when a piece runs back
/// over an earlier one along the right axis. The view's axes are those of the first piece.
fn section_pieces(points: &[Point], flip: bool) -> Result<Vec<Piece>, &'static str> {
    let Some(first) = points.first().copied() else {
        return Ok(Vec::new());
    };
    let Some((_, [_, right, _], _)) = section_frame(points, flip) else {
        return Ok(Vec::new());
    };
    let across = |p: Point| (p[0] - first[0]) * right[0] + (p[1] - first[1]) * right[1];
    let sign = if flip { -1.0 } else { 1.0 };
    let mut pieces: Vec<Piece> = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dy * dy).sqrt();
        if length <= 0.0 {
            continue;
        }
        let (ca, cb) = (across(a), across(b));
        let (from, to) = (ca.min(cb), ca.max(cb));
        if to - from <= SPAN_EPSILON {
            continue;
        }
        if pieces
            .iter()
            .any(|p| from < p.to - SPAN_EPSILON && p.from < to - SPAN_EPSILON)
        {
            return Err(RUNS_BACK);
        }
        pieces.push(Piece {
            start: a,
            forward: [sign * -dy / length, sign * dx / length, 0.0],
            from,
            to,
        });
    }
    Ok(pieces)
}

/// Whether a section line through `points` cannot be drawn: a piece runs back over an earlier one
/// across the view (`RUNS_BACK`). A command checks this before it makes the line.
#[must_use]
pub fn runs_back(points: &[Point]) -> bool {
    section_pieces(points, false).is_err()
}

/// The reference for the `n`th section, counting from zero: A to Z, then AA, AB, and so on.
#[must_use]
pub fn reference_name(mut n: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

impl Document {
    /// The section line that `object` is, if it is one and still in the model.
    #[must_use]
    pub fn section_line(&self, object: u64) -> Option<&SectionLine> {
        self.state
            .section_lines
            .iter()
            .find(|line| line.object == object && self.state.objects.iter().any(|o| o.id == object))
    }

    /// The name of the saved view a section line makes, if the view is still saved under that
    /// name. `None` when the line has no view, or its view was renamed or deleted by hand.
    #[must_use]
    pub fn section_view_name(&self, line: &SectionLine) -> Option<&str> {
        let name = line.view.as_deref()?;
        self.saved_view(name).map(|view| view.name.as_str())
    }

    /// Adds a section line through `points`, with its depth and reference, as a curve object.
    /// Returns the object's id, or None when the points do not make a curve.
    pub fn add_section_line(
        &mut self,
        points: Vec<Point>,
        depth: f64,
        reference: &str,
    ) -> Option<u64> {
        // Refused, with `RUNS_BACK`, when a piece runs back over an earlier one across the view.
        section_pieces(&points, false).ok()?;
        let curve = Curve::polyline(points, false).ok()?;
        let object = self.add(curve);
        // The line between the mark's ends is drawn dash-dot, as a section line is.
        self.set_linetype(&[object], crate::Linetype::DashDot);
        self.state.section_lines.push(SectionLine {
            object,
            flip: false,
            depth,
            reference: reference.to_owned(),
            view: None,
            arrow: None,
        });
        self.make_section_view(object);
        Some(object)
    }

    /// Makes the saved view of a section line, named "Section" and its reference, looking along
    /// its side from its middle. A view already called so is left as it is.
    pub(crate) fn make_section_view(&mut self, object: u64) {
        let Some(points) = self.section_points(object) else {
            return;
        };
        let Some(line) = self.section_line(object).cloned() else {
            return;
        };
        let name = format!("Section {}", line.reference);
        if self.saved_view(&name).is_some() {
            return;
        }
        let Some((target, axes, distance)) = section_frame(&points, line.flip) else {
            return;
        };
        let view = serde_json::json!({
            "name": name,
            "kind": "Section",
            "target": target,
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": distance,
            "axes": axes,
            "parallel": true,
            "locked": false,
        });
        let Ok(view) = serde_json::from_value(view) else {
            return;
        };
        self.save_view(view);
        if let Some(line) = self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            line.view = Some(name);
        }
    }

    /// Moves every section line's view to where its line is now and to its side, so the view
    /// follows the line as it is moved, turned or flipped.
    pub(crate) fn follow_section_views(&mut self) {
        let linked: Vec<(u64, bool, String)> = self
            .state
            .section_lines
            .iter()
            .filter_map(|line| Some((line.object, line.flip, line.view.clone()?)))
            .collect();
        for (object, flip, view) in linked {
            let Some(points) = self.section_points(object) else {
                continue;
            };
            let Some((target, axes, distance)) = section_frame(&points, flip) else {
                continue;
            };
            if let Some(saved) = self
                .views
                .iter_mut()
                .find(|saved| saved.name.eq_ignore_ascii_case(&view))
            {
                saved.target = target;
                saved.axes = Some(axes);
                saved.distance = distance;
            }
        }
    }

    /// The points of the curve a section line is drawn as, if it still exists.
    fn section_points(&self, object: u64) -> Option<Vec<Point>> {
        match &self.state.objects.iter().find(|o| o.id == object)?.shape {
            crate::Shape::Curve(curve) => curve.control_points().ok(),
            _ => None,
        }
    }

    /// The first reference no section line has yet: A, B, … Z, then AA, AB, and so on. Two
    /// sections called the same would be wrong on a drawing.
    #[must_use]
    pub fn next_section_reference(&self) -> String {
        (0usize..)
            .map(reference_name)
            .find(|name| {
                !self
                    .state
                    .section_lines
                    .iter()
                    .any(|line| line.reference.eq_ignore_ascii_case(name))
            })
            .unwrap_or_default()
    }

    /// Turns the side a section line looks to. Returns false when `object` is no section line.
    pub fn flip_section_line(&mut self, object: u64) -> bool {
        let flipped = match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.flip = !line.flip;
                true
            }
            None => false,
        };
        self.follow_section_views();
        flipped
    }

    /// Sets the depth of a section line, in model units. Returns false when `object` is no section
    /// line or the depth is not above zero.
    pub fn set_section_line_depth(&mut self, object: u64, depth: f64) -> bool {
        if depth <= 0.0 {
            return false;
        }
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.depth = depth;
                true
            }
            None => false,
        }
    }

    /// Sets the reference of a section line. Returns false when `object` is no section line, the
    /// reference is empty, or another section line already has it.
    pub fn set_section_line_reference(&mut self, object: u64, reference: &str) -> bool {
        let reference = reference.trim();
        if reference.is_empty()
            || self
                .state
                .section_lines
                .iter()
                .any(|line| line.object != object && line.reference.eq_ignore_ascii_case(reference))
        {
            return false;
        }
        let Some(index) = self
            .state
            .section_lines
            .iter()
            .position(|line| line.object == object)
        else {
            return false;
        };
        self.state.section_lines[index].reference = reference.to_owned();
        // The view is named for the reference, so it follows.
        // If the view cannot take the new name, it keeps its old one and the line keeps that too.
        if let Some(old) = self.state.section_lines[index].view.clone() {
            let new = format!("Section {reference}");
            if self.rename_view(&old, &new) {
                self.state.section_lines[index].view = Some(new);
            }
        }
        true
    }

    /// Sets how far a section line sees, in the model's unit. The caller records the undo step.
    /// False when `object` is no section line.
    pub fn set_section_depth(&mut self, object: u64, depth: f64) -> bool {
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.depth = depth;
                true
            }
            None => false,
        }
    }

    /// Gives each copy of a section line its own record, with the same side, depth and arrow,
    /// the next free reference and no view: the copy makes its own view and its own mark.
    /// `originals` and `copies` pair up in order.
    pub(crate) fn copy_section_lines(&mut self, originals: &[u64], copies: &[u64]) {
        for (&from, &to) in originals.iter().zip(copies) {
            let Some(line) = self.section_line(from).cloned() else {
                continue;
            };
            let reference = self.next_section_reference();
            self.state.section_lines.push(SectionLine {
                object: to,
                reference,
                view: None,
                ..line
            });
            self.make_section_view(to);
        }
    }

    /// Forgets the records of the section lines among `ids`, which go with their objects. Undo
    /// brings them back with the state.
    pub(crate) fn forget_section_lines(&mut self, ids: &[u64]) {
        self.state
            .section_lines
            .retain(|line| !ids.contains(&line.object));
    }
}

#[cfg(test)]
mod tests;
