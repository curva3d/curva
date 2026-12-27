//! Joints between walls of one style, on a drawing. Where two walls of the same style meet, the
//! lines of one that run inside the other (a corner's mitre, the end of a T's stem, the lines of a
//! crossing) are left out, so the pair reads as one outline. Each wall is its convex hull in plan
//! over its printed points, which is its rectangle for a straight wall. Lines of walls of different
//! styles keep the line between them. Applied to a detail's marks, so screen, PDF and DXF agree.

use curva_document::drawing::Mark;
use curva_document::{Shape, State};
use std::collections::HashMap;

/// How far outside a wall a point may be and still count as on its edge, in paper millimetres.
const EPS: f64 = 0.05;

/// The style of a wall object: its `Type` value, or the empty style when it has none. `None` for an
/// object that is not a wall, so its lines are never joined.
#[must_use]
pub fn wall_style(state: &State, id: u64) -> Option<String> {
    match &state.object(id)?.shape {
        // `IfcWall` is the wall type's key in curva-architecture (walls.rs, WALL_TYPE).
        Shape::Opo(opo) if opo.opo_type == "IfcWall" => Some(
            opo.values
                .get("Type")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned(),
        ),
        _ => None,
    }
}

/// A wall as its hull in plan, counter-clockwise, with the style it is.
struct Wall {
    id: u64,
    style: String,
    hull: Vec<[f64; 2]>,
    low: [f64; 2],
    high: [f64; 2],
}

/// Leaves out of the lines of each wall the parts that run inside another wall of the same style.
/// `style_of` gives the style of an object's id, or `None` for a line that is not a wall's.
pub fn remove_shared_joints(marks: &mut Vec<Mark>, style_of: &dyn Fn(u64) -> Option<String>) {
    let mut points: HashMap<u64, Vec<[f64; 2]>> = HashMap::new();
    for mark in marks.iter() {
        if let Mark::Line {
            points: run,
            source: Some(id),
            ..
        } = mark
        {
            points.entry(*id).or_default().extend(run.iter().copied());
        }
    }
    let walls: Vec<Wall> = points
        .into_iter()
        .filter_map(|(id, points)| {
            let style = style_of(id)?;
            let hull = convex_hull(points);
            (hull.len() >= 3).then(|| {
                let (low, high) = bounds(&hull);
                Wall {
                    id,
                    style,
                    hull,
                    low,
                    high,
                }
            })
        })
        .collect();
    if walls.len() < 2 {
        return;
    }
    let mut kept = Vec::with_capacity(marks.len());
    for mark in std::mem::take(marks) {
        let Some(source) = line_source(&mark) else {
            kept.push(mark);
            continue;
        };
        let Some(style) = style_of(source) else {
            kept.push(mark);
            continue;
        };
        kept.extend(clipped(mark, source, &style, &walls));
    }
    *marks = kept;
}

/// The source object of a line mark, if it is one.
fn line_source(mark: &Mark) -> Option<u64> {
    match mark {
        Mark::Line { source, .. } => *source,
        _ => None,
    }
}

/// The line `mark` as the parts of it outside every other wall of its style. A line that no wall
/// touches is kept as it was.
fn clipped(mark: Mark, source: u64, style: &str, walls: &[Wall]) -> Vec<Mark> {
    let (points, closed, colour, width, dashes, own, arc) = match mark {
        Mark::Line {
            points,
            closed,
            colour,
            width,
            dashes,
            source,
            arc,
        } => (points, closed, colour, width, dashes, source, arc),
        other => return vec![other],
    };
    let mut run = points.clone();
    if closed && let Some(first) = points.first().copied() {
        run.push(first);
    }
    let (low, high) = bounds(&run);
    let mut pieces = vec![run.clone()];
    for wall in walls {
        if wall.id == source || wall.style != style || !overlaps(low, high, wall) {
            continue;
        }
        pieces = pieces
            .iter()
            .flat_map(|piece| outside(piece, &wall.hull))
            .collect();
    }
    if pieces.len() == 1 && pieces[0] == run {
        return vec![Mark::Line {
            points,
            closed,
            colour,
            width,
            dashes,
            source: own,
            arc,
        }];
    }
    pieces
        .into_iter()
        .filter(|piece| piece.len() >= 2)
        .map(|piece| Mark::Line {
            points: piece,
            closed: false,
            colour,
            width,
            dashes: dashes.clone(),
            source: own,
            arc: None,
        })
        .collect()
}

/// Whether a run's box meets a wall's box.
fn overlaps(low: [f64; 2], high: [f64; 2], wall: &Wall) -> bool {
    low[0] <= wall.high[0] + EPS
        && high[0] >= wall.low[0] - EPS
        && low[1] <= wall.high[1] + EPS
        && high[1] >= wall.low[1] - EPS
}

/// The parts of a polyline outside a convex hull, as polylines.
fn outside(run: &[[f64; 2]], hull: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    let mut pieces = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();
    for pair in run.windows(2) {
        let (p, q) = (pair[0], pair[1]);
        match inside_span(p, q, hull) {
            None => {
                if current.is_empty() {
                    current.push(p);
                }
                current.push(q);
            }
            Some((a, b)) => {
                if a > 1e-9 {
                    if current.is_empty() {
                        current.push(p);
                    }
                    current.push(at(p, q, a));
                    pieces.push(std::mem::take(&mut current));
                } else if !current.is_empty() {
                    pieces.push(std::mem::take(&mut current));
                }
                if b < 1.0 - 1e-9 {
                    current = vec![at(p, q, b), q];
                }
            }
        }
    }
    if current.len() >= 2 {
        pieces.push(current);
    }
    pieces
}

/// The span of a segment `p` to `q` inside a convex hull, as fractions along it, or `None` when
/// none of it is inside.
fn inside_span(p: [f64; 2], q: [f64; 2], hull: &[[f64; 2]]) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for edge in hull.iter().zip(hull.iter().cycle().skip(1)) {
        let (a, b) = edge;
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let length = ex.hypot(ey);
        // Signed distance inside, positive on the hull's side: cross(edge, point - a) / length.
        let dist = |x: [f64; 2]| (ex * (x[1] - a[1]) - ey * (x[0] - a[0])) / length;
        let (d0, d1) = (dist(p), dist(q));
        let rate = d1 - d0;
        if rate.abs() < 1e-12 {
            if d0 < -EPS {
                return None;
            }
            continue;
        }
        // Inside while d0 + t * rate >= -EPS.
        let t = (-EPS - d0) / rate;
        if rate > 0.0 {
            lo = lo.max(t);
        } else {
            hi = hi.min(t);
        }
        if lo >= hi {
            return None;
        }
    }
    (hi - lo > 1e-9).then_some((lo, hi))
}

/// The point a fraction `t` of the way from `p` to `q`.
fn at(p: [f64; 2], q: [f64; 2], t: f64) -> [f64; 2] {
    [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
}

/// The convex hull of points, counter-clockwise (monotone chain).
fn convex_hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(points.len() * 2);
    for &p in &points {
        while hull.len() >= 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    let lower = hull.len() + 1;
    for &p in points.iter().rev().skip(1) {
        while hull.len() >= lower && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
    hull
}

/// The lowest and highest corners of a set of points.
fn bounds(points: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    points
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(low, high), p| {
            (
                [low[0].min(p[0]), low[1].min(p[1])],
                [high[0].max(p[0]), high[1].max(p[1])],
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle's four sides as lines, from one object.
    fn rect(id: u64, [x0, y0, x1, y1]: [f64; 4]) -> Vec<Mark> {
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        corners
            .windows(2)
            .map(|pair| Mark::Line {
                points: pair.to_vec(),
                closed: false,
                colour: [0.0; 3],
                width: 0.25,
                dashes: Vec::new(),
                source: Some(id),
                arc: None,
            })
            .collect()
    }

    /// Whether a point is inside a rectangle, a millimetre in from its sides.
    fn strictly_inside(p: [f64; 2], [x0, y0, x1, y1]: [f64; 4]) -> bool {
        p[0] > x0 + 1.0 && p[0] < x1 - 1.0 && p[1] > y0 + 1.0 && p[1] < y1 - 1.0
    }

    /// The lines of one object, as their points.
    fn runs_of(marks: &[Mark], id: u64) -> Vec<Vec<[f64; 2]>> {
        marks
            .iter()
            .filter_map(|m| match m {
                Mark::Line { points, source, .. } if *source == Some(id) => Some(points.clone()),
                _ => None,
            })
            .collect()
    }

    /// Checks that no line of `id` runs through the inside of `other`, at its midpoint.
    fn no_line_through(marks: &[Mark], id: u64, other: [f64; 4]) {
        for run in runs_of(marks, id) {
            for pair in run.windows(2) {
                let mid = [
                    (pair[0][0] + pair[1][0]) / 2.0,
                    (pair[0][1] + pair[1][1]) / 2.0,
                ];
                assert!(
                    !strictly_inside(mid, other),
                    "a line of {id} runs inside the wall it joins: {pair:?}"
                );
            }
        }
    }

    fn run_with(style: &str) -> impl Fn(u64) -> Option<String> + '_ {
        move |_| Some(style.to_owned())
    }

    #[test]
    fn an_l_of_one_style_reads_as_one_outline_with_no_line_through_its_corner() {
        let wall_a = [0.0, 0.0, 1000.0, 100.0];
        let wall_b = [900.0, 0.0, 1000.0, 1000.0];
        let mut marks: Vec<Mark> = rect(1, wall_a).into_iter().chain(rect(2, wall_b)).collect();
        remove_shared_joints(&mut marks, &run_with("Brick"));
        no_line_through(&marks, 1, wall_b);
        no_line_through(&marks, 2, wall_a);
        // The outer top of the first wall stops where the second wall's inside begins.
        assert!(
            runs_of(&marks, 1).iter().any(|run| run
                .iter()
                .any(|p| (p[0] - 900.0).abs() < 0.1 && (p[1] - 100.0).abs() < 0.1)),
            "the outer top of the first wall still reaches the corner"
        );
    }

    #[test]
    fn a_t_of_one_style_has_no_line_where_the_stem_meets_the_through_wall() {
        let through = [0.0, 0.0, 1000.0, 100.0];
        let stem = [450.0, 100.0, 550.0, 1000.0];
        let mut marks: Vec<Mark> = rect(1, through).into_iter().chain(rect(2, stem)).collect();
        remove_shared_joints(&mut marks, &run_with("Brick"));
        no_line_through(&marks, 1, stem);
        no_line_through(&marks, 2, through);
        // The stem's own sides still run up from the through wall.
        assert!(
            runs_of(&marks, 2).iter().any(|run| run
                .iter()
                .any(|p| (p[0] - 450.0).abs() < 1e-6 && p[1] > 500.0)),
            "the stem's side is kept"
        );
    }

    #[test]
    fn a_crossing_of_one_style_has_no_line_inside_either_wall() {
        let across = [0.0, 0.0, 1000.0, 100.0];
        let crossing = [450.0, -500.0, 550.0, 600.0];
        let mut marks: Vec<Mark> = rect(1, across)
            .into_iter()
            .chain(rect(2, crossing))
            .collect();
        remove_shared_joints(&mut marks, &run_with("Brick"));
        no_line_through(&marks, 1, crossing);
        no_line_through(&marks, 2, across);
        // Each wall keeps its outside ends.
        assert!(
            runs_of(&marks, 1)
                .iter()
                .any(|run| run.iter().any(|p| p[0] < 450.0))
        );
        assert!(
            runs_of(&marks, 1)
                .iter()
                .any(|run| run.iter().any(|p| p[0] > 550.0))
        );
    }

    #[test]
    fn walls_of_different_styles_keep_the_line_between_them() {
        let wall_a = [0.0, 0.0, 1000.0, 100.0];
        let wall_b = [900.0, 0.0, 1000.0, 1000.0];
        let mut marks: Vec<Mark> = rect(1, wall_a).into_iter().chain(rect(2, wall_b)).collect();
        let before = marks.len();
        let style = |id: u64| Some(if id == 1 { "Brick" } else { "Block" }.to_owned());
        remove_shared_joints(&mut marks, &style);
        assert_eq!(marks.len(), before, "nothing is joined between two styles");
    }

    #[test]
    fn a_line_that_is_not_a_wall_is_kept() {
        let wall_a = [0.0, 0.0, 1000.0, 100.0];
        let wall_b = [900.0, 0.0, 1000.0, 1000.0];
        let mut marks: Vec<Mark> = rect(1, wall_a).into_iter().chain(rect(2, wall_b)).collect();
        let style = |id: u64| (id == 1).then(|| "Brick".to_owned());
        let before = marks.len();
        remove_shared_joints(&mut marks, &style);
        assert_eq!(
            marks.len(),
            before,
            "a line of an object that is no wall stays"
        );
    }
}
