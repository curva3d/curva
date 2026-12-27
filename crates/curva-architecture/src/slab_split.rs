//! Splitting a slab along a line or a closed curve, in plan (`SlabSplit`). The slab's outline and
//! holes are cut by the cutter, and each piece is an outline with the holes that lie in it. Points
//! are taken as they are: the caller works in the model's unit, and the result comes back in it.

use curva_kernel::Point;
use geo::{Area, BooleanOps, LineString, MultiPolygon, Polygon};

/// What cuts a slab.
#[derive(Clone, Debug, PartialEq)]
pub enum Cutter {
    /// A straight line in plan through two points, which cuts the slab wherever it crosses it.
    Line(Point, Point),
    /// A closed outline in plan: the slab splits into what lies inside it and what lies outside.
    Ring(Vec<Point>),
}

/// One piece of a split slab: its outline and the holes that lie in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The outline, its last point not repeating the first.
    pub outline: Vec<Point>,
    /// The holes in it, each as its outline.
    pub holes: Vec<Vec<Point>>,
}

/// The pieces a slab with this outline and these holes makes when `cutter` cuts it. For a line,
/// the piece on its left comes first. `None` when the cutter does not divide the slab into two or
/// more pieces, such as a line that misses it.
#[must_use]
pub fn split(outline: &[Point], holes: &[Vec<Point>], cutter: &Cutter) -> Option<Vec<Piece>> {
    let z = outline.first()?[2];
    let base = MultiPolygon(vec![polygon(outline, holes)]);
    let parts = match cutter {
        Cutter::Line(a, b) => {
            let (left, right) = half_planes(outline, *a, *b)?;
            vec![base.intersection(&left), base.intersection(&right)]
        }
        Cutter::Ring(ring) => {
            let inside = MultiPolygon(vec![polygon(ring, &[])]);
            vec![base.intersection(&inside), base.difference(&inside)]
        }
    };
    let pieces: Vec<Piece> = parts
        .into_iter()
        .flat_map(|part| part.0)
        .filter(|p| p.unsigned_area() > 1e-9)
        .map(|p| piece(&p, z))
        .collect();
    (pieces.len() >= 2).then_some(pieces)
}

/// The points in plan, without their heights.
fn flat(points: &[Point]) -> LineString<f64> {
    LineString::from(points.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>())
}

fn polygon(outline: &[Point], holes: &[Vec<Point>]) -> Polygon<f64> {
    Polygon::new(flat(outline), holes.iter().map(|h| flat(h)).collect())
}

/// The two half-planes either side of the line from `a` to `b`, each large enough to hold the
/// outline. Left first. `None` when `a` and `b` are the same point.
fn half_planes(
    outline: &[Point],
    a: Point,
    b: Point,
) -> Option<(MultiPolygon<f64>, MultiPolygon<f64>)> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let (nx, ny) = (-uy, ux);
    // The outline's box and how far it lies from the line's start, so the half-planes hold it.
    let (lo, hi) = outline
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
    let diagonal = (hi[0] - lo[0]).hypot(hi[1] - lo[1]);
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let reach = 2.0 * (diagonal + (a[0] - centre[0]).hypot(a[1] - centre[1])) + 1.0;
    let start = (a[0] - ux * reach, a[1] - uy * reach);
    let end = (a[0] + ux * reach, a[1] + uy * reach);
    let side = |sign: f64| {
        let (sx, sy) = (sign * nx * reach, sign * ny * reach);
        let corners = vec![
            start,
            end,
            (end.0 + sx, end.1 + sy),
            (start.0 + sx, start.1 + sy),
        ];
        MultiPolygon(vec![Polygon::new(LineString::from(corners), Vec::new())])
    };
    Some((side(1.0), side(-1.0)))
}

/// A piece of a split slab, at the height `z` of its outline.
fn piece(polygon: &Polygon<f64>, z: f64) -> Piece {
    let to_points = |line: &LineString<f64>| {
        let mut points: Vec<Point> = line.0.iter().map(|c| [c.x, c.y, z]).collect();
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        points
    };
    Piece {
        outline: to_points(polygon.exterior()),
        holes: polygon.interiors().iter().map(to_points).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slab 6 m by 4 m, at height 0.
    fn slab() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ]
    }

    #[test]
    fn a_line_across_a_slab_makes_a_piece_either_side_left_first() {
        let cutter = Cutter::Line([2500.0, -1000.0, 0.0], [2500.0, 5000.0, 0.0]);
        let pieces = split(&slab(), &[], &cutter).expect("two pieces");
        assert_eq!(pieces.len(), 2);
        let max_x = |p: &Piece| p.outline.iter().map(|q| q[0]).fold(f64::MIN, f64::max);
        let min_x = |p: &Piece| p.outline.iter().map(|q| q[0]).fold(f64::MAX, f64::min);
        assert!(
            (max_x(&pieces[0]) - 2500.0).abs() < 1e-6,
            "the left piece ends at the line"
        );
        assert!(
            (min_x(&pieces[1]) - 2500.0).abs() < 1e-6,
            "the right piece starts at it"
        );
    }

    #[test]
    fn a_line_that_misses_the_slab_makes_no_split() {
        let cutter = Cutter::Line([9000.0, 0.0, 0.0], [9000.0, 4000.0, 0.0]);
        assert!(split(&slab(), &[], &cutter).is_none());
    }

    #[test]
    fn a_closed_curve_inside_a_slab_makes_its_inside_and_an_outside_with_a_hole() {
        let square = vec![
            [1000.0, 1000.0, 0.0],
            [2000.0, 1000.0, 0.0],
            [2000.0, 2000.0, 0.0],
            [1000.0, 2000.0, 0.0],
        ];
        let pieces = split(&slab(), &[], &Cutter::Ring(square)).expect("two pieces");
        assert_eq!(pieces.len(), 2);
        assert!(
            pieces.iter().any(|p| p.holes.len() == 1),
            "the outside keeps the square as a hole"
        );
        assert!(
            pieces.iter().any(|p| p.holes.is_empty()),
            "the inside is the square itself"
        );
    }
}
