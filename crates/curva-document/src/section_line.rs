//! A section line: the plan line a section is cut along, kept in the model as an object with what
//! the section keeps: which side it looks to, how deep it sees and its reference. The line is an
//! ordinary curve object, so it moves, copies and undoes like one; its settings live in
//! [`crate::State`] and are saved with it.
//!
//! Lines made before the record existed keep their settings as user text on the object (the keys
//! below), and their two arrows are curves of their own. [`settings_of`] reads either, so an old line
//! draws and edits as a new one with the same settings; its first edit writes the record. Its arrows
//! stay as they are, and are not drawn a second time as marks.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::shape::{AnnotationDrawing, annotation_drawing};
use crate::{Document, State};
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The depth a new section sees, in millimetres.
pub const DEFAULT_DEPTH_MM: f64 = 10_000.0;
/// The layer the section lines go on.
pub const LAYER: &str = "Sections";
/// The user-text key of an old line's viewing side: "+1" for the left of its direction, "-1" for the right.
pub const VIEWER_KEY: &str = "curva.va.section.viewer";
/// The user-text key of an old line's depth, in millimetres.
pub const DEPTH_KEY: &str = "curva.va.section.depth";
/// The user-text key of an old line's reference.
pub const REFERENCE_KEY: &str = "curva.va.section.reference";

/// The diameter of the circle at each end, on paper, in millimetres.
pub const CIRCLE_MM: f64 = 10.0;
/// The height of the reference text in the circle, on paper, in millimetres.
pub const TEXT_MM: f64 = 3.5;
/// The length of each arrow, on paper, in millimetres.
pub const ARROW_MM: f64 = 3.0;
/// The length of each short dash on the line, on paper, in millimetres.
pub const DASH_MM: f64 = 6.0;
/// A turn of the path, in radians, from which it counts as a bend that gets a dash.
const BEND_RAD: f64 = 0.2;

/// One section line's settings: the curve object it is, and what it keeps.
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
    /// Whether the line's two arrows are curves of their own on the Sections layer, as old lines' are.
    /// Such a line's arrows are not drawn as marks too.
    #[serde(default)]
    pub arrows_stored: bool,
}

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
pub const RUNS_BACK: &str = "error.sectionline.runs_back";
/// Why a section line cannot be drawn: a piece is at an angle to its first piece, neither parallel nor at a right angle.
pub const OTHER_ANGLE: &str = "error.sectionline.other_angle";
/// How far off parallel or a right angle a piece may be, as the sine of the angle: about half a degree.
const ANGLE_TOLERANCE: f64 = 0.0087;

/// Below this, two positions along the view's width are the same.
const SPAN_EPSILON: f64 = 1e-9;

/// The pieces of a section line that the view sees. A piece that runs in the viewing direction
/// (no span along the right axis) cuts nothing to see and is left out. Err when a piece runs back
/// over an earlier one along the right axis. The view's axes are those of the first piece.
fn section_spans(points: &[Point]) -> Result<(), &'static str> {
    let Some(first) = points.first().copied() else {
        return Ok(());
    };
    let Some((_, [_, right, _], _)) = section_frame(points, false) else {
        return Ok(());
    };
    let across = |p: Point| (p[0] - first[0]) * right[0] + (p[1] - first[1]) * right[1];
    let mut spans: Vec<(f64, f64)> = Vec::new();
    for pair in points.windows(2) {
        let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let length = (dx * dx + dy * dy).sqrt();
        if length > SPAN_EPSILON {
            let across_first = right[0] * dy - right[1] * dx;
            let along_first = right[0] * dx + right[1] * dy;
            if across_first.abs() > ANGLE_TOLERANCE * length
                && along_first.abs() > ANGLE_TOLERANCE * length
            {
                return Err(OTHER_ANGLE);
            }
        }
        let (ca, cb) = (across(pair[0]), across(pair[1]));
        let (from, to) = (ca.min(cb), ca.max(cb));
        if to - from <= SPAN_EPSILON {
            continue;
        }
        if spans
            .iter()
            .any(|&(a, b)| from < b - SPAN_EPSILON && a < to - SPAN_EPSILON)
        {
            return Err(RUNS_BACK);
        }
        spans.push((from, to));
    }
    Ok(())
}

/// The reason a section line through `points` cannot be drawn, as its message key, or None when it can.
#[must_use]
pub fn refusal(points: &[Point]) -> Option<&'static str> {
    section_spans(points).err()
}

/// Whether a section line through `points` cannot be drawn: a piece runs back over an earlier one
/// across the view (`RUNS_BACK`). A command checks this before it makes the line.
#[must_use]
pub fn runs_back(points: &[Point]) -> bool {
    section_spans(points).is_err()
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

/// The record of the section line that `object` is, if it has one.
#[must_use]
pub fn record_of(state: &State, object: u64) -> Option<&SectionLine> {
    state
        .section_lines
        .iter()
        .find(|line| line.object == object && state.objects.iter().any(|o| o.id == object))
}

/// The settings of the section line that `object` is, from its record or, for an old line, from its
/// user text. None when it is no section line.
#[must_use]
pub fn settings_of(state: &State, object: u64) -> Option<SectionLine> {
    if let Some(line) = record_of(state, object) {
        return Some(line.clone());
    }
    let found = state.objects.iter().find(|o| o.id == object)?;
    let viewer = found.user_text.get(VIEWER_KEY)?;
    let depth_mm: f64 = found
        .user_text
        .get(DEPTH_KEY)
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_DEPTH_MM);
    Some(SectionLine {
        object,
        flip: viewer.parse::<f64>().is_ok_and(|v| v < 0.0),
        depth: depth_mm / state.unit.millimetres(),
        reference: found
            .user_text
            .get(REFERENCE_KEY)
            .cloned()
            .unwrap_or_default(),
        arrows_stored: true,
    })
}

/// Model units (or paper units on a layout) for one millimetre of a mark: the annotation style's scale,
/// as the other annotations use. Swap this for the annotation scale when that lands.
#[must_use]
pub fn mark_unit(state: &State, space: Option<u64>) -> f64 {
    let styles = if state.annotation_styles.is_empty() {
        crate::annotation::standard_styles(matches!(
            state.unit,
            crate::Unit::Feet | crate::Unit::Inches
        ))
    } else {
        state.annotation_styles.clone()
    };
    let Some(style) = styles.first() else {
        return 1.0;
    };
    let paper = space
        .and_then(|id| state.layouts.iter().find(|l| l.id == id))
        .map(|l| l.unit);
    style.scale_to(state.unit, paper)
}

fn offset(from: Point, along: Point, distance: f64) -> Point {
    std::array::from_fn(|i| from[i] + along[i] * distance)
}

fn unit_between(from: Point, to: Point) -> Option<Point> {
    let d: Point = std::array::from_fn(|i| to[i] - from[i]);
    let len = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    (len > 1e-12).then(|| d.map(|v| v / len))
}

/// The marks of a section line whose path is `points`, in `space`: a short dash at each end and at
/// each bend, a circle at each end with the reference in it, and an arrow at each end on the side the
/// section looks to (unless the line's own arrows are stored). Its sheet number goes under the
/// reference once the section's view is on a sheet; no view yet, so none.
#[must_use]
pub fn section_line_drawing(
    line: &SectionLine,
    points: &[Point],
    state: &State,
    space: Option<u64>,
) -> AnnotationDrawing {
    let mut drawing = AnnotationDrawing::default();
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return drawing;
    };
    if points.len() < 2 {
        return drawing;
    }
    let u = mark_unit(state, space);
    for (a, b) in dashes(points, DASH_MM * u) {
        if let Ok(curve) = Curve::line(a, b) {
            drawing.lines.push(curve);
        }
    }
    end_circles(line, points, first, last, state, space, u, &mut drawing);
    if !line.arrows_stored {
        arrows(line, first, last, u, &mut drawing);
    }
    drawing
}

/// Short dashes: one in from each end, and one across each bend.
fn dashes(points: &[Point], dash: f64) -> Vec<(Point, Point)> {
    let mut lines = Vec::new();
    let first = points[0];
    let last = points[points.len() - 1];
    if let Some(inward) = unit_between(first, points[1]) {
        lines.push((first, offset(first, inward, dash)));
    }
    if let Some(inward) = unit_between(last, points[points.len() - 2]) {
        lines.push((last, offset(last, inward, dash)));
    }
    for i in 1..points.len() - 1 {
        let (Some(before), Some(after)) = (
            unit_between(points[i - 1], points[i]),
            unit_between(points[i], points[i + 1]),
        ) else {
            continue;
        };
        if before.iter().zip(after).map(|(a, b)| a * b).sum::<f64>() < BEND_RAD.cos() {
            lines.push((
                offset(points[i], before, -dash / 2.0),
                offset(points[i], before, dash / 2.0),
            ));
        }
    }
    lines
}

/// A circle at each end, beyond it, with the reference in it.
#[allow(clippy::too_many_arguments)]
fn end_circles(
    line: &SectionLine,
    points: &[Point],
    first: Point,
    last: Point,
    state: &State,
    space: Option<u64>,
    u: f64,
    drawing: &mut AnnotationDrawing,
) {
    let radius = CIRCLE_MM * u / 2.0;
    for (end, outward) in [
        (first, unit_between(points[1], first)),
        (last, unit_between(points[points.len() - 2], last)),
    ] {
        let Some(outward) = outward else { continue };
        let centre = offset(end, outward, radius);
        if let Ok(circle) = Curve::circle(centre, radius) {
            drawing.lines.push(circle);
        }
        if !line.reference.is_empty() {
            let text = Text {
                content: line.reference.clone(),
                origin: [centre[0], centre[1] - TEXT_MM * u / 2.0, centre[2]],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: TEXT_MM * u,
                font: None,
                align: TextAlign::Centre,
                style: 0,
            };
            let words = annotation_drawing(&Annotation::Text(text), state, space);
            drawing.lines.extend(words.lines);
            drawing.fills.extend(words.fills);
        }
        // Under the circle, the number of the sheet the section's view is on, when it is on a numbered one.
        if let Some(number) = state.section_sheet_numbers.get(&line.object) {
            let text = Text {
                content: number.clone(),
                origin: [centre[0], centre[1] - radius - TEXT_MM * u * 1.2, centre[2]],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: TEXT_MM * u,
                font: None,
                align: TextAlign::Centre,
                style: 0,
            };
            let words = annotation_drawing(&Annotation::Text(text), state, space);
            drawing.lines.extend(words.lines);
            drawing.fills.extend(words.fills);
        }
    }
}

/// An arrow at each end, on the side the section looks to.
fn arrows(line: &SectionLine, first: Point, last: Point, u: f64, drawing: &mut AnnotationDrawing) {
    let Some(along) = unit_between(first, last) else {
        return;
    };
    let sign = if line.flip { -1.0 } else { 1.0 };
    let normal: Point = [-along[1] * sign, along[0] * sign, 0.0];
    let size = ARROW_MM * u;
    for end in [first, last] {
        let tip = offset(end, normal, size);
        let base_a = offset(end, along, size / 2.0);
        let base_b = offset(end, along, -size / 2.0);
        if let Ok(head) = Curve::polyline(vec![tip, base_a, base_b], true) {
            drawing.lines.push(head.clone());
            drawing.fills.push(vec![head]);
        }
    }
}

impl Document {
    /// The record of the section line that `object` is, if it has one. An old line has none; see
    /// [`Self::section_line_settings`].
    #[must_use]
    pub fn section_line(&self, object: u64) -> Option<&SectionLine> {
        record_of(&self.state, object)
    }

    /// The settings of the section line that `object` is, from its record or, for an old line, from its
    /// user text. None when it is no section line.
    #[must_use]
    pub fn section_line_settings(&self, object: u64) -> Option<SectionLine> {
        settings_of(&self.state, object)
    }

    /// Every section line's settings, records first, then the old lines that have none.
    #[must_use]
    pub fn section_line_list(&self) -> Vec<SectionLine> {
        let mut lines: Vec<SectionLine> = self.state.section_lines.clone();
        for object in &self.state.objects {
            if lines.iter().all(|line| line.object != object.id)
                && let Some(line) = self.section_line_settings(object.id)
            {
                lines.push(line);
            }
        }
        lines
    }

    /// Adds a section line through `points`, with its depth and reference, as a curve object.
    /// Returns the object's id, or None when the points do not make a curve.
    pub fn add_section_line(
        &mut self,
        points: Vec<Point>,
        depth: f64,
        reference: &str,
    ) -> Option<u64> {
        let curve = Curve::polyline(points, false).ok()?;
        let object = self.add(curve);
        self.state.section_lines.push(SectionLine {
            object,
            flip: false,
            depth,
            reference: reference.to_owned(),
            arrows_stored: false,
        });
        Some(object)
    }

    /// The first letter reference no section line has yet: A, then B, and so on. Existing references,
    /// old S-numbers included, are kept as they are.
    #[must_use]
    pub fn next_section_reference(&self) -> String {
        let used = self.section_line_list();
        (0..)
            .map(reference_name)
            .find(|name| {
                !used
                    .iter()
                    .any(|line| line.reference.eq_ignore_ascii_case(name))
            })
            .unwrap_or_default()
    }

    /// Whether another section line already has `reference`.
    #[must_use]
    pub fn section_reference_taken(&self, reference: &str, except: u64) -> bool {
        self.section_line_list()
            .iter()
            .any(|line| line.object != except && line.reference.eq_ignore_ascii_case(reference))
    }

    /// Gives an old line its record, from its user text, if it has none yet.
    fn ensure_section_record(&mut self, object: u64) {
        if self.state.section_lines.iter().any(|l| l.object == object) {
            return;
        }
        if let Some(line) = self.section_line_settings(object) {
            self.state.section_lines.push(line);
        }
    }

    fn section_record_mut(&mut self, object: u64) -> Option<&mut SectionLine> {
        self.ensure_section_record(object);
        self.state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
    }

    /// Turns the side a section line looks to. Returns false when `object` is no section line.
    pub fn flip_section_line(&mut self, object: u64) -> bool {
        match self.section_record_mut(object) {
            Some(line) => {
                line.flip = !line.flip;
                true
            }
            None => false,
        }
    }

    /// Sets the depth of a section line, in model units. Returns false when `object` is no section
    /// line or the depth is not above zero.
    pub fn set_section_line_depth(&mut self, object: u64, depth: f64) -> bool {
        if depth <= 0.0 {
            return false;
        }
        match self.section_record_mut(object) {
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
        if reference.is_empty() || self.section_reference_taken(reference, object) {
            return false;
        }
        match self.section_record_mut(object) {
            Some(line) => {
                line.reference = reference.to_owned();
                true
            }
            None => false,
        }
    }

    /// Gives each copy of a section line its own record, with the same side, depth and reference.
    /// `pairs` are (from, to).
    pub(crate) fn copy_section_lines(&mut self, pairs: &[(u64, u64)]) {
        let copies: Vec<SectionLine> = pairs
            .iter()
            .filter_map(|&(from, to)| {
                let line = self.section_line_settings(from)?;
                Some(SectionLine { object: to, ..line })
            })
            .collect();
        self.state.section_lines.extend(copies);
    }

    /// Drops the records of the objects being removed. Undo brings them back with the state.
    pub(crate) fn forget_section_lines(&mut self, ids: &[u64]) {
        self.state
            .section_lines
            .retain(|line| !ids.contains(&line.object));
    }
}

#[cfg(test)]
mod tests {
    use super::{DEPTH_KEY, REFERENCE_KEY, VIEWER_KEY, reference_name};
    use crate::Document;
    use curva_kernel::Curve;

    fn line(doc: &mut Document, reference: &str) -> u64 {
        doc.add_section_line(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], 3.0, reference)
            .expect("a line")
    }

    #[test]
    fn references_are_letters_and_skip_those_in_use() {
        assert_eq!(reference_name(0), "A");
        assert_eq!(reference_name(25), "Z");
        assert_eq!(reference_name(26), "AA");
        let mut doc = Document::default();
        assert_eq!(doc.next_section_reference(), "A");
        line(&mut doc, "A");
        line(&mut doc, "S4");
        assert_eq!(doc.next_section_reference(), "B");
    }

    #[test]
    fn flip_depth_and_reference_are_one_record_and_refuse_a_taken_reference() {
        let mut doc = Document::default();
        let a = line(&mut doc, "A");
        let b = line(&mut doc, "B");
        assert!(doc.flip_section_line(a));
        assert!(doc.section_line(a).expect("a record").flip);
        assert!(doc.set_section_line_depth(a, 5.0));
        assert_eq!(doc.section_line(a).expect("a record").depth, 5.0);
        assert!(!doc.set_section_line_reference(b, "a"));
        assert!(doc.set_section_line_reference(b, "Entrance"));
        assert_eq!(doc.section_line(b).expect("a record").reference, "Entrance");
    }

    #[test]
    fn an_old_line_reads_its_user_text_and_its_first_edit_writes_a_record() {
        let mut doc = Document::default();
        let curve =
            Curve::polyline(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], false).expect("a curve");
        let old = doc.add(curve);
        doc.set_user_text(&[old], VIEWER_KEY, "-1");
        doc.set_user_text(&[old], DEPTH_KEY, "4500");
        doc.set_user_text(&[old], REFERENCE_KEY, "S3");
        let settings = doc.section_line_settings(old).expect("an old line");
        assert!(settings.flip);
        assert_eq!(settings.depth, 4500.0);
        assert_eq!(settings.reference, "S3");
        assert!(settings.arrows_stored);
        assert!(doc.section_line(old).is_none());
        assert!(doc.set_section_line_depth(old, 6000.0));
        assert_eq!(doc.section_line(old).expect("a record").depth, 6000.0);
        assert!(doc.section_line(old).expect("a record").flip);
        assert!(doc.section_line(old).expect("a record").arrows_stored);
    }

    #[test]
    fn a_line_has_marks_at_its_ends_and_dashes_not_its_whole_length() {
        let mut doc = Document::default();
        let object = line(&mut doc, "A");
        let settings = doc.section_line_settings(object).expect("a line");
        let state = doc.state();
        let drawing = super::section_line_drawing(
            &settings,
            &[[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]],
            state,
            None,
        );
        // Two dashes, two circles, the reference text in each circle, and two arrows.
        assert!(drawing.fills.len() >= 2);
        let longest = drawing
            .lines
            .iter()
            .filter_map(|c| c.length().ok())
            .fold(0.0_f64, f64::max);
        assert!(
            longest < 10000.0 / 2.0,
            "a mark is not the whole line: {longest}"
        );
    }

    /// On paper the marks are the same size whatever the sheet is drawn in: one millimetre of
    /// the mark's own size is one millimetre on the sheet, in millimetres or in inches.
    #[test]
    fn a_mark_is_one_millimetre_per_millimetre_on_paper_in_either_sheet_unit() {
        for (paper, mm_per_unit) in [
            (crate::layouts::PaperUnit::Millimetres, 1.0),
            (crate::layouts::PaperUnit::Inches, 25.4),
        ] {
            let mut doc = Document::default();
            let sheet = doc.add_layout_sized("Sheet".to_owned(), [297.0, 210.0], paper);
            let state = doc.state();
            let unit = state
                .layouts
                .iter()
                .find(|l| l.id == sheet)
                .expect("sheet")
                .unit;
            assert_eq!(unit.millimetres(), mm_per_unit);
            // A circle of CIRCLE_MM in the sheet's own units is CIRCLE_MM on paper.
            let circle_on_sheet = super::CIRCLE_MM * super::mark_unit(state, Some(sheet));
            assert!(
                (circle_on_sheet * mm_per_unit - super::CIRCLE_MM).abs() < 1e-9,
                "{circle_on_sheet} sheet units is {} mm",
                circle_on_sheet * mm_per_unit
            );
        }
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    fn at(x: f64, y: f64) -> Point {
        [x, y, 0.0]
    }

    #[test]
    fn a_piece_that_runs_on_along_the_view_is_allowed() {
        let line = [at(0.0, 0.0), at(1000.0, 0.0), at(2000.0, 0.0)];
        assert!(!runs_back(&line));
    }

    #[test]
    fn a_piece_that_runs_back_over_an_earlier_one_is_refused() {
        let line = [at(0.0, 0.0), at(1000.0, 0.0), at(500.0, 0.0)];
        assert!(runs_back(&line));
    }

    #[test]
    fn a_single_piece_is_never_refused() {
        assert!(!runs_back(&[at(0.0, 0.0), at(1000.0, 0.0)]));
    }

    #[test]
    fn a_piece_at_another_angle_is_refused_with_its_reason() {
        let diagonal = [at(0.0, 0.0), at(0.0, 10.0), at(3.0, 13.0)];
        assert_eq!(refusal(&diagonal), Some(OTHER_ANGLE));
        let jogged = [at(0.0, 0.0), at(0.0, 10.0), at(3.0, 10.0), at(3.0, 20.0)];
        assert_eq!(
            refusal(&jogged),
            None,
            "a jog at a right angle, then a parallel piece"
        );
    }
}
