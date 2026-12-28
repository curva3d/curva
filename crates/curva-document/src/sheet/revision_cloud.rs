//! A revision cloud on a sheet (spec `layouts.md` §4): arcs along a closed outline, each about its
//! arc size on paper, and a triangle tag beside it holding its revision's mark. Its arcs are worked
//! out each time it is drawn, so its sizes stay the same on paper at any scale.
//!
//! Each arc is a semicircle on a chord of the arc size, bulging outward. It is drawn as short
//! segments, so a writer that only draws lines prints it the same way.

use super::{SheetParts, add_text, at, paper_units_per_millimetre, words};
use crate::State;
use crate::annotation::{Text, TextAlign};
use crate::shape::AnnotationDrawing;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The side of the tag's triangle, in paper millimetres.
const TAG_SIDE_MM: f64 = 7.0;

/// The short segments each arc is drawn with.
const SEGMENTS: usize = 8;

/// A revision cloud on a sheet, linked to a revision of the sheet's revision table by its mark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevisionCloud {
    /// The outline it goes around, on the sheet, in order; it is closed by its last point going
    /// back to its first.
    pub outline: Vec<Point>,
    /// The arc size, in paper millimetres.
    pub arc: f64,
    /// The revision it belongs to, by its mark in the sheet's revision table; shown in the tag.
    pub mark: String,
    /// The tag: its triangle's centre, the way it reads, and the height of the mark. Its words are
    /// not used; the mark is shown.
    pub tag: Text,
}

impl RevisionCloud {
    /// The cloud with its outline and tag replaced, as a placement moves them; its arc size and
    /// mark stay.
    #[must_use]
    pub fn with_points(&self, outline: Vec<Point>, tag: Text) -> Self {
        Self {
            outline,
            tag,
            ..self.clone()
        }
    }
}

/// The distance between two points.
fn distance(a: Point, b: Point) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// Points spaced `chord` apart along the closed `outline`, so each arc is about `chord` long.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn arc_ends(outline: &[Point], chord: f64) -> Vec<Point> {
    let n = outline.len();
    if n < 2 || chord <= 0.0 {
        return Vec::new();
    }
    let lengths: Vec<f64> = (0..n)
        .map(|i| distance(outline[i], outline[(i + 1) % n]))
        .collect();
    let perimeter: f64 = lengths.iter().sum();
    if perimeter <= 0.0 {
        return Vec::new();
    }
    let count = ((perimeter / chord).round() as usize).max(3);
    let mut points = Vec::with_capacity(count);
    let (mut edge, mut start) = (0, 0.0);
    for k in 0..count {
        let target = perimeter * k as f64 / count as f64;
        // Move on to the edge that holds this distance along the outline.
        while edge + 1 < n && start + lengths[edge] < target {
            start += lengths[edge];
            edge += 1;
        }
        let t = if lengths[edge] > 0.0 {
            ((target - start) / lengths[edge]).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (a, b) = (outline[edge], outline[(edge + 1) % n]);
        points.push(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t));
    }
    points
}

/// Twice the signed area of the closed outline in its plane: positive when it runs counter-clockwise.
fn turning(points: &[Point]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// The cloud's outline as its arcs, each a semicircle on a chord of `chord` bulging outward, as
/// short segments. The first point of each arc is the chord's start.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn cloud_points(outline: &[Point], chord: f64) -> Vec<Point> {
    let ends = arc_ends(outline, chord);
    let n = ends.len();
    // Outward is to the right of a counter-clockwise outline, to the left of a clockwise one.
    let side = if turning(&ends) > 0.0 { 1.0 } else { -1.0 };
    let mut points = Vec::with_capacity(n * SEGMENTS);
    for i in 0..n {
        let (a, b) = (ends[i], ends[(i + 1) % n]);
        let len = distance(a, b);
        if len <= 1e-12 {
            continue;
        }
        let radius = len / 2.0;
        let along: Point = std::array::from_fn(|c| (b[c] - a[c]) / len);
        let out: Point = [side * along[1], -side * along[0], 0.0];
        let middle: Point = std::array::from_fn(|c| (a[c] + b[c]) / 2.0);
        for j in 0..SEGMENTS {
            let theta = std::f64::consts::PI * j as f64 / SEGMENTS as f64;
            let (sin, cos) = theta.sin_cos();
            points.push(std::array::from_fn(|c| {
                middle[c] + radius * (-cos * along[c] + sin * out[c])
            }));
        }
    }
    points
}

/// The side of the tag's triangle, in sheet units.
fn tag_side(state: &State, space: Option<u64>) -> f64 {
    TAG_SIDE_MM * paper_units_per_millimetre(state, space)
}

/// Where the tag's centre goes for a cloud around `outline` with arc size `arc_mm`: beside its top
/// right corner, clear of the arcs and the tag's own side.
#[must_use]
pub fn tag_origin(outline: &[Point], arc_mm: f64, state: &State, space: Option<u64>) -> Point {
    let offset = tag_side(state, space) + arc_mm * paper_units_per_millimetre(state, space);
    let high = |axis: usize| {
        outline
            .iter()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let z = outline.first().map_or(0.0, |p| p[2]);
    [high(0) + offset, high(1) + offset, z]
}

/// The tag's triangle, pointing up, centred on the tag's origin, as an outline.
fn tag_triangle(tag: &Text, side: f64) -> Option<Curve> {
    let r = side / 3_f64.sqrt();
    let corners = [[0.0, r], [-side / 2.0, -r / 2.0], [side / 2.0, -r / 2.0]];
    Curve::polyline(corners.iter().map(|c| at(tag, c[0], c[1])).collect(), true).ok()
}

/// A revision cloud as plain parts: its arcs as a closed line, its tag's triangle, and the mark
/// in the triangle as a note. Sizes are in paper millimetres, at the sheet's own scale.
#[must_use]
pub fn revision_cloud_parts(
    cloud: &RevisionCloud,
    state: &State,
    space: Option<u64>,
) -> SheetParts {
    let per_mm = paper_units_per_millimetre(state, space);
    let mut parts = SheetParts::default();
    let points = cloud_points(&cloud.outline, cloud.arc * per_mm);
    parts.lines.extend(Curve::polyline(points, true).ok());
    parts
        .lines
        .extend(tag_triangle(&cloud.tag, tag_side(state, space)));
    let h = cloud.tag.height;
    let number = words(&cloud.tag, &cloud.mark, 0.0, -h / 2.0, h, TextAlign::Centre);
    add_text(&mut parts, &number);
    parts
}

/// What a revision cloud draws.
#[must_use]
pub fn revision_cloud_drawing(
    cloud: &RevisionCloud,
    state: &State,
    space: Option<u64>,
) -> AnnotationDrawing {
    revision_cloud_parts(cloud, state, space).drawing()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
        ]
    }

    #[test]
    fn a_hundred_millimetre_square_has_arcs_of_the_arc_size() {
        let ends = arc_ends(&square(100.0), 5.0);
        assert_eq!(ends.len(), 80, "400 mm of outline at 5 mm an arc");
        for i in 0..ends.len() {
            let chord = distance(ends[i], ends[(i + 1) % ends.len()]);
            assert!((chord - 5.0).abs() < 1e-6, "arc {i} is {chord} mm");
        }
    }

    #[test]
    fn the_arcs_bulge_outward_whichever_way_the_outline_runs() {
        let mut reversed = square(100.0);
        reversed.reverse();
        for outline in [square(100.0), reversed] {
            let points = cloud_points(&outline, 5.0);
            let outside = points
                .iter()
                .filter(|p| {
                    p[0] < -1e-6 || p[0] > 100.0 + 1e-6 || p[1] < -1e-6 || p[1] > 100.0 + 1e-6
                })
                .count();
            assert!(
                outside > points.len() / 2,
                "most of the arc points lie outside"
            );
        }
    }

    #[test]
    fn the_tag_holds_the_revision_mark() {
        let state = State::default();
        let tag = Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: String::new(),
            origin: [120.0, 120.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Centre,
            style: 0,
        };
        let cloud = RevisionCloud {
            outline: square(100.0),
            arc: 5.0,
            mark: "B".to_owned(),
            tag,
        };
        let parts = revision_cloud_parts(&cloud, &state, None);
        assert_eq!(parts.texts.len(), 1);
        assert_eq!(parts.texts[0].content, "B");
        assert_eq!(parts.lines.len(), 2, "the cloud and the triangle");
    }
}
