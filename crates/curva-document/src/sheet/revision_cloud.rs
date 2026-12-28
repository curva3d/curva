//! A revision cloud on a sheet (spec `layouts.md` §4): arcs along a closed outline, each about its
//! arc size on paper, and a triangle tag beside it holding its revision's mark. Its arcs are worked
//! out each time it is drawn, so its sizes stay the same on paper at any scale.
//!
//! The cloud is a closed polyline with a bulge on each segment (a DXF bulge: the tangent of a quarter
//! of the arc's sweep, positive when the arc bulges to the right of its travel). Each arc is a
//! semicircle on a chord of the arc size, bulging outward. A writer of arcs keeps it as a bulge; a
//! writer of lines gets it flattened to short segments, at most `DEGREES_PER_SEGMENT` apart.

use super::{SheetParts, add_text, at, paper_units_per_millimetre, words};
use crate::State;
use crate::annotation::{Text, TextAlign};
use crate::shape::AnnotationDrawing;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The side of the tag's triangle, in paper millimetres.
const TAG_SIDE_MM: f64 = 7.0;

/// The most an arc turns through in one flattened segment, in degrees, so a large print is smooth.
const DEGREES_PER_SEGMENT: f64 = 2.0;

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

/// The cloud's outline as bulge vertices: each arc starts at its vertex's point and runs to the next
/// vertex's point, as a semicircle bulging outward. Outward is to the right of a counter-clockwise
/// outline, where the bulge is positive, and to the left of a clockwise one, where it is negative.
#[must_use]
pub fn cloud_vertices(outline: &[Point], chord: f64) -> Vec<(Point, f64)> {
    let ends = arc_ends(outline, chord);
    let bulge = if turning(&ends) > 0.0 { 1.0 } else { -1.0 };
    ends.into_iter().map(|p| (p, bulge)).collect()
}

/// The points of the arc from `start` to `end` with `bulge`, including `start` and not `end`, at
/// most `DEGREES_PER_SEGMENT` apart in angle. A bulge of zero, or a zero chord, is just `start`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn bulge_points(start: Point, end: Point, bulge: f64) -> Vec<Point> {
    let chord = distance(start, end);
    if chord <= 1e-12 || bulge.abs() < 1e-12 {
        return vec![start];
    }
    let dir: Point = std::array::from_fn(|c| (end[c] - start[c]) / chord);
    let right: Point = [dir[1], -dir[0], 0.0];
    let middle: Point = std::array::from_fn(|c| (start[c] + end[c]) / 2.0);
    // The sagitta is how far the arc's middle is from the chord, to the right for a positive bulge;
    // the centre lies on the other side of the chord, at the radius from the middle.
    let sagitta = bulge * chord / 2.0;
    let radius = (chord * chord / 4.0 + sagitta * sagitta) / (2.0 * sagitta.abs());
    let centre: Point =
        std::array::from_fn(|c| middle[c] + right[c] * (sagitta - radius * sagitta.signum()));
    let u: Point = std::array::from_fn(|c| (start[c] - centre[c]) / radius);
    let v: Point = [-u[1], u[0], 0.0];
    let sweep = 4.0 * bulge.atan();
    let segments = ((sweep.abs().to_degrees() / DEGREES_PER_SEGMENT).ceil() as usize).max(1);
    (0..segments)
        .map(|j| {
            let (sin, cos) = (sweep * j as f64 / segments as f64).sin_cos();
            std::array::from_fn(|c| centre[c] + radius * (cos * u[c] + sin * v[c]))
        })
        .collect()
}

/// The cloud's outline as flattened points, its arcs in order, closed by the last arc's end going
/// back to the first point.
#[must_use]
pub fn cloud_points(outline: &[Point], chord: f64) -> Vec<Point> {
    let vertices = cloud_vertices(outline, chord);
    let n = vertices.len();
    (0..n)
        .flat_map(|i| bulge_points(vertices[i].0, vertices[(i + 1) % n].0, vertices[i].1))
        .collect()
}

/// Where the tag's centre goes for a cloud around `outline` with arc size `arc_mm`: beside its top
/// right corner, clear of the arcs and the tag's own side.
#[must_use]
pub fn tag_origin(outline: &[Point], arc_mm: f64, state: &State, space: Option<u64>) -> Point {
    let per_mm = paper_units_per_millimetre(state, space);
    let offset = TAG_SIDE_MM * per_mm + arc_mm * per_mm;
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

/// A revision cloud's tag as plain parts: its triangle, and its revision's mark in it as a note.
/// `per_mm` is how many of the tag's units make a millimetre of paper.
#[must_use]
pub fn revision_cloud_tag_parts(cloud: &RevisionCloud, per_mm: f64) -> SheetParts {
    let mut parts = SheetParts::default();
    parts
        .lines
        .extend(tag_triangle(&cloud.tag, TAG_SIDE_MM * per_mm));
    let h = cloud.tag.height;
    let number = words(&cloud.tag, &cloud.mark, 0.0, -h / 2.0, h, TextAlign::Centre);
    add_text(&mut parts, &number);
    parts
}

/// A revision cloud as plain parts: its arcs as a closed line, flattened, its tag's triangle, and
/// the mark in the triangle as a note. Sizes are in paper millimetres, at the sheet's own scale.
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
    let tag = revision_cloud_tag_parts(cloud, per_mm);
    parts.lines.extend(tag.lines);
    parts.texts.extend(tag.texts);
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
    fn a_semicircle_bulge_is_flattened_to_two_degrees_a_segment() {
        // A semicircle of radius 5 about the middle of its chord, bulging to the right of the travel.
        let points = bulge_points([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], 1.0);
        assert_eq!(points.len(), 90, "180 degrees at 2 degrees a segment");
        for p in &points {
            let from_middle = distance(*p, [5.0, 0.0, 0.0]);
            assert!(
                (from_middle - 5.0).abs() < 1e-9,
                "{from_middle} mm from the middle"
            );
        }
        assert!(
            points[45][1] < -4.9,
            "the apex is to the right, at -y: {:?}",
            points[45]
        );
        let flipped = bulge_points([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], -1.0);
        assert!(flipped[45][1] > 4.9, "a negative bulge goes to the left");
    }

    #[test]
    fn a_cloud_is_one_closed_run_of_arcs_with_one_bulge_each() {
        let vertices = cloud_vertices(&square(100.0), 5.0);
        assert_eq!(vertices.len(), 80);
        assert!(vertices.iter().all(|(_, b)| (*b - 1.0).abs() < 1e-12));
        let mut reversed = square(100.0);
        reversed.reverse();
        assert!(
            cloud_vertices(&reversed, 5.0)
                .iter()
                .all(|(_, b)| (*b + 1.0).abs() < 1e-12)
        );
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
