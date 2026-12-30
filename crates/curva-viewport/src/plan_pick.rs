//! Picking on a plan page: the object under a point, and the objects a box takes, from the page's marks
//! and the object each mark was drawn from (live-plans spec §2). A mark drawn from no object is left out.

use std::collections::{HashMap, HashSet};

use curva_document::drawing::{Mark, clip_segment};

/// The side of a grid cell on the page, in millimetres.
const CELL: f64 = 10.0;

/// An object under a point on a page, and how far the point is from its nearest line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanHit {
    /// The object's id.
    pub source: u64,
    /// The distance from the point to the object's nearest line, in millimetres.
    pub distance: f64,
}

/// One straight piece of a line mark, with the object it came from.
#[derive(Clone, Copy, Debug)]
struct Piece {
    a: [f64; 2],
    b: [f64; 2],
    source: u64,
}

/// One fill mark: its outlines, its box, and the object it came from.
#[derive(Clone, Debug)]
struct Fill {
    contours: Vec<Vec<[f64; 2]>>,
    low: [f64; 2],
    high: [f64; 2],
    source: u64,
}

/// The pickable parts of a page, binned on a grid so a point or a box looks only at nearby pieces.
#[derive(Debug, Default)]
pub struct PlanIndex {
    pieces: Vec<Piece>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    fills: Vec<Fill>,
    vertices: HashMap<u64, Vec<[f64; 2]>>,
}

impl PlanIndex {
    /// The index of a page's marks. Marks drawn from no object are not indexed.
    #[must_use]
    pub fn build(marks: &[Mark]) -> Self {
        let mut index = Self::default();
        for mark in marks {
            match mark {
                Mark::Line {
                    points,
                    closed,
                    source: Some(source),
                    ..
                } => index.add_line(points, *closed, *source),
                Mark::Fill {
                    contours,
                    source: Some(source),
                    ..
                } => index.add_fill(contours, *source),
                // A hatched region (a wall's plan body) is picked and boxed by its outline, as a
                // fill is: its lines are far apart and a click inside is not near any of them
                // (#1819).
                Mark::Hatch {
                    rings,
                    source: Some(source),
                    ..
                } => index.add_fill(rings, *source),
                _ => {}
            }
        }
        index
    }

    fn add_line(&mut self, points: &[[f64; 2]], closed: bool, source: u64) {
        for pair in points.windows(2) {
            self.add_piece(pair[0], pair[1], source);
        }
        if let (true, Some(first), Some(last)) = (closed, points.first(), points.last()) {
            self.add_piece(*last, *first, source);
        }
        self.vertices
            .entry(source)
            .or_default()
            .extend_from_slice(points);
    }

    fn add_piece(&mut self, a: [f64; 2], b: [f64; 2], source: u64) {
        let index = self.pieces.len();
        self.pieces.push(Piece { a, b, source });
        let low = [a[0].min(b[0]), a[1].min(b[1])];
        let high = [a[0].max(b[0]), a[1].max(b[1])];
        for cell in cells_in(low, high) {
            self.cells.entry(cell).or_default().push(index);
        }
    }

    fn add_fill(&mut self, contours: &[Vec<[f64; 2]>], source: u64) {
        let points: Vec<[f64; 2]> = contours.iter().flatten().copied().collect();
        self.vertices
            .entry(source)
            .or_default()
            .extend_from_slice(&points);
        if let Some((low, high)) = bounds(&points) {
            self.fills.push(Fill {
                contours: contours.to_vec(),
                low,
                high,
                source,
            });
        }
    }

    /// The object of the line nearest the point, if a line lies within `reach` millimetres of it.
    #[must_use]
    pub fn nearest_line(&self, at: [f64; 2], reach: f64) -> Option<PlanHit> {
        let low = [at[0] - reach, at[1] - reach];
        let high = [at[0] + reach, at[1] + reach];
        let mut seen = HashSet::new();
        let mut best: Option<PlanHit> = None;
        for cell in cells_in(low, high) {
            for &index in self.cells.get(&cell).into_iter().flatten() {
                if !seen.insert(index) {
                    continue;
                }
                let piece = self.pieces[index];
                let distance = distance_to_segment(at, piece.a, piece.b);
                if distance <= reach && best.is_none_or(|hit| distance < hit.distance) {
                    best = Some(PlanHit {
                        source: piece.source,
                        distance,
                    });
                }
            }
        }
        best
    }

    /// The object of the smallest fill that holds the point, by the fill's box, so a fill inside
    /// another wins over it.
    #[must_use]
    pub fn fill_at(&self, at: [f64; 2]) -> Option<u64> {
        self.fills
            .iter()
            .filter(|fill| inside_point(at, fill.low, fill.high) && contains(&fill.contours, at))
            .min_by(|a, b| size(a).total_cmp(&size(b)))
            .map(|fill| fill.source)
    }

    /// The object a click picks: a line near the point wins over a fill under it.
    #[must_use]
    pub fn pick(&self, at: [f64; 2], reach: f64) -> Option<u64> {
        self.nearest_line(at, reach)
            .map(|hit| hit.source)
            .or_else(|| self.fill_at(at))
    }

    /// The objects a box takes, each once and in id order. Left to right (`crossing` false) takes
    /// those whose marks are all inside the box; right to left (`crossing` true) takes those any
    /// part of which touches it. An object with marks in several places is judged on all of them.
    #[must_use]
    pub fn in_box(&self, low: [f64; 2], high: [f64; 2], crossing: bool) -> Vec<u64> {
        let mut found: Vec<u64> = if crossing {
            self.touching(low, high)
        } else {
            self.candidates(low, high)
                .into_iter()
                .filter(|&source| self.wholly_inside(source, low, high))
                .collect()
        };
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The objects with a piece or a fill that touches the box, from the pieces in its cells.
    fn touching(&self, low: [f64; 2], high: [f64; 2]) -> Vec<u64> {
        let mut found = Vec::new();
        for cell in cells_in(low, high) {
            for &index in self.cells.get(&cell).into_iter().flatten() {
                let piece = self.pieces[index];
                if clip_segment(piece.a, piece.b, [low, high]).is_some() {
                    found.push(piece.source);
                }
            }
        }
        for fill in &self.fills {
            if fill_touches(fill, low, high) {
                found.push(fill.source);
            }
        }
        found
    }

    /// The objects with a piece or a fill near the box: the only ones it could take.
    fn candidates(&self, low: [f64; 2], high: [f64; 2]) -> Vec<u64> {
        let mut found = Vec::new();
        for cell in cells_in(low, high) {
            for &index in self.cells.get(&cell).into_iter().flatten() {
                found.push(self.pieces[index].source);
            }
        }
        for fill in &self.fills {
            if overlaps(fill.low, fill.high, low, high) {
                found.push(fill.source);
            }
        }
        found
    }

    fn wholly_inside(&self, source: u64, low: [f64; 2], high: [f64; 2]) -> bool {
        self.vertices
            .get(&source)
            .is_some_and(|points| points.iter().all(|&p| inside_point(p, low, high)))
    }

    /// The pieces of lines near a point that `allowed` accepts, each once.
    fn pieces_near(&self, at: [f64; 2], reach: f64, allowed: &dyn Fn(u64) -> bool) -> Vec<Piece> {
        let low = [at[0] - reach, at[1] - reach];
        let high = [at[0] + reach, at[1] + reach];
        let mut seen = HashSet::new();
        let mut near = Vec::new();
        for cell in cells_in(low, high) {
            for &index in self.cells.get(&cell).into_iter().flatten() {
                let piece = self.pieces[index];
                if seen.insert(index) && allowed(piece.source) {
                    near.push(piece);
                }
            }
        }
        near
    }

    /// The snap nearest the point, within `reach` millimetres: an end (`kinds[0]`), a middle
    /// (`kinds[1]`) or a crossing of two lines (`kinds[2]`), among the pieces `allowed` accepts. Where
    /// two are equally near, the one found first wins, and ends are found first.
    #[must_use]
    pub fn snap(
        &self,
        at: [f64; 2],
        reach: f64,
        kinds: [bool; 3],
        allowed: &dyn Fn(u64) -> bool,
    ) -> Option<(PageSnap, [f64; 2])> {
        self.snap_source(at, reach, kinds, allowed)
            .map(|(kind, point, _)| (kind, point))
    }

    /// As `snap`, and the object of the line the snap is on, for an end or a middle; `None` for a
    /// crossing, which is between two lines. The caller may take an exact point from that object.
    #[must_use]
    pub fn snap_source(
        &self,
        at: [f64; 2],
        reach: f64,
        kinds: [bool; 3],
        allowed: &dyn Fn(u64) -> bool,
    ) -> Option<(PageSnap, [f64; 2], Option<u64>)> {
        let near = self.pieces_near(at, reach, allowed);
        let mut best: Option<(f64, PageSnap, [f64; 2], Option<u64>)> = None;
        let mut offer = |kind: PageSnap, point: [f64; 2], source: Option<u64>| {
            let distance = (point[0] - at[0]).hypot(point[1] - at[1]);
            if distance <= reach && best.is_none_or(|(held, ..)| distance < held) {
                best = Some((distance, kind, point, source));
            }
        };
        for piece in &near {
            if kinds[0] {
                offer(PageSnap::End, piece.a, Some(piece.source));
                offer(PageSnap::End, piece.b, Some(piece.source));
            }
            if kinds[1] {
                let middle = [
                    (piece.a[0] + piece.b[0]) / 2.0,
                    (piece.a[1] + piece.b[1]) / 2.0,
                ];
                offer(PageSnap::Mid, middle, Some(piece.source));
            }
        }
        if kinds[2] {
            for (i, first) in near.iter().enumerate() {
                for second in &near[i + 1..] {
                    if let Some(point) = crossing_point(*first, *second) {
                        offer(PageSnap::Crossing, point, None);
                    }
                }
            }
        }
        best.map(|(_, kind, point, source)| (kind, point, source))
    }
}

/// What a snap on a page is: an end of a line, the middle of one, or where two lines cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSnap {
    /// An end of a line.
    End,
    /// The middle of a line.
    Mid,
    /// Where two lines cross.
    Crossing,
}

/// The point where two pieces cross, if they cross within both.
fn crossing_point(first: Piece, second: Piece) -> Option<[f64; 2]> {
    let r = [first.b[0] - first.a[0], first.b[1] - first.a[1]];
    let s = [second.b[0] - second.a[0], second.b[1] - second.a[1]];
    let denominator = r[0] * s[1] - r[1] * s[0];
    if denominator.abs() < 1e-12 {
        return None;
    }
    let qp = [second.a[0] - first.a[0], second.a[1] - first.a[1]];
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denominator;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denominator;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u))
        .then(|| [first.a[0] + r[0] * t, first.a[1] + r[1] * t])
}

/// The grid cells a box `[low, high]` covers.
fn cells_in(low: [f64; 2], high: [f64; 2]) -> impl Iterator<Item = (i64, i64)> {
    let (x0, x1) = (cell_of(low[0]), cell_of(high[0]));
    let (y0, y1) = (cell_of(low[1]), cell_of(high[1]));
    (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
}

fn cell_of(value: f64) -> i64 {
    (value / CELL).floor() as i64
}

fn bounds(points: &[[f64; 2]]) -> Option<([f64; 2], [f64; 2])> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(low, high), p| {
        (
            [low[0].min(p[0]), low[1].min(p[1])],
            [high[0].max(p[0]), high[1].max(p[1])],
        )
    }))
}

fn overlaps(a_low: [f64; 2], a_high: [f64; 2], b_low: [f64; 2], b_high: [f64; 2]) -> bool {
    a_low[0] <= b_high[0] && b_low[0] <= a_high[0] && a_low[1] <= b_high[1] && b_low[1] <= a_high[1]
}

fn inside_point(p: [f64; 2], low: [f64; 2], high: [f64; 2]) -> bool {
    p[0] >= low[0] && p[0] <= high[0] && p[1] >= low[1] && p[1] <= high[1]
}

fn size(fill: &Fill) -> f64 {
    (fill.high[0] - fill.low[0]) * (fill.high[1] - fill.low[1])
}

/// Whether a fill touches a box: one of its outline edges enters the box, or the box's corner lies
/// inside the fill.
fn fill_touches(fill: &Fill, low: [f64; 2], high: [f64; 2]) -> bool {
    if !overlaps(fill.low, fill.high, low, high) {
        return false;
    }
    let edge_enters = fill.contours.iter().any(|contour| {
        (0..contour.len()).any(|i| {
            let a = contour[i];
            let b = contour[(i + 1) % contour.len()];
            clip_segment(a, b, [low, high]).is_some()
        })
    });
    edge_enters || contains(&fill.contours, low)
}

/// Whether a point lies inside the outlines, by the even-odd rule over all of them.
fn contains(contours: &[Vec<[f64; 2]>], at: [f64; 2]) -> bool {
    let mut inside = false;
    for contour in contours {
        let n = contour.len();
        for i in 0..n {
            let a = contour[i];
            let b = contour[(i + 1) % n];
            if (a[1] > at[1]) != (b[1] > at[1])
                && at[0] < a[0] + (at[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
            {
                inside = !inside;
            }
        }
    }
    inside
}

/// The distance from a point to a segment.
fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length_squared = d[0] * d[0] + d[1] * d[1];
    let t = if length_squared > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - (a[0] + d[0] * t)).hypot(p[1] - (a[1] + d[1] * t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[[f64; 2]], closed: bool, source: Option<u64>) -> Mark {
        Mark::Line {
            points: points.to_vec(),
            closed,
            colour: [0.0; 3],
            width: 0.25,
            dashes: Vec::new(),
            source,
            arc: None,
        }
    }

    fn fill(contours: Vec<Vec<[f64; 2]>>, source: u64) -> Mark {
        Mark::Fill {
            contours,
            colour: [0.0; 3],
            source: Some(source),
        }
    }

    fn hatch(rings: Vec<Vec<[f64; 2]>>, source: u64) -> Mark {
        Mark::Hatch {
            rings,
            pattern: curva_document::hatch::Pattern {
                name: "test".to_owned(),
                description: String::new(),
                lines: Vec::new(),
            },
            scale: 1.0,
            base: [0.0, 0.0],
            colour: [0.0; 3],
            width: 0.13,
            source: Some(source),
        }
    }

    fn square(low: f64, high: f64) -> Vec<[f64; 2]> {
        vec![[low, low], [high, low], [high, high], [low, high]]
    }

    #[test]
    fn a_click_on_a_line_picks_its_object() {
        let index = PlanIndex::build(&[line(&[[0.0, 0.0], [100.0, 0.0]], false, Some(7))]);
        assert_eq!(index.pick([50.0, 2.0], 3.0), Some(7));
        assert_eq!(index.pick([50.0, 4.0], 3.0), None);
    }

    #[test]
    fn a_closing_edge_of_a_closed_line_is_picked() {
        let index = PlanIndex::build(&[line(&square(0.0, 100.0), true, Some(4))]);
        assert_eq!(index.pick([0.0, 50.0], 2.0), Some(4));
    }

    #[test]
    fn a_line_wins_over_a_fill_under_the_cursor() {
        let index = PlanIndex::build(&[
            fill(vec![square(0.0, 100.0)], 1),
            line(&[[40.0, 50.0], [60.0, 50.0]], false, Some(2)),
        ]);
        assert_eq!(index.pick([50.0, 51.0], 3.0), Some(2));
        assert_eq!(index.pick([20.0, 20.0], 3.0), Some(1));
    }

    #[test]
    fn the_smaller_fill_wins_over_the_larger() {
        let index = PlanIndex::build(&[
            fill(vec![square(0.0, 100.0)], 1),
            fill(vec![square(40.0, 60.0)], 2),
        ]);
        assert_eq!(index.pick([50.0, 50.0], 1.0), Some(2));
        assert_eq!(index.pick([10.0, 10.0], 1.0), Some(1));
    }

    #[test]
    fn a_hole_in_a_fill_is_not_picked() {
        let index = PlanIndex::build(&[fill(vec![square(0.0, 100.0), square(40.0, 60.0)], 9)]);
        assert_eq!(index.pick([50.0, 50.0], 1.0), None);
        assert_eq!(index.pick([10.0, 10.0], 1.0), Some(9));
    }

    #[test]
    fn marks_from_no_object_are_not_picked() {
        let index = PlanIndex::build(&[line(&[[0.0, 0.0], [100.0, 0.0]], false, None)]);
        assert_eq!(index.pick([50.0, 0.0], 3.0), None);
    }

    #[test]
    fn a_box_left_to_right_takes_only_objects_wholly_inside() {
        let index = PlanIndex::build(&[
            line(&[[10.0, 10.0], [20.0, 20.0]], false, Some(1)),
            line(&[[40.0, 40.0], [90.0, 40.0]], false, Some(2)),
        ]);
        let (low, high) = ([0.0, 0.0], [50.0, 50.0]);
        assert_eq!(index.in_box(low, high, false), vec![1]);
        assert_eq!(index.in_box(low, high, true), vec![1, 2]);
    }

    #[test]
    fn an_object_with_marks_in_two_places_is_judged_on_all_of_them() {
        let index = PlanIndex::build(&[
            line(&[[5.0, 5.0], [10.0, 5.0]], false, Some(3)),
            line(&[[200.0, 200.0], [210.0, 200.0]], false, Some(3)),
        ]);
        let (low, high) = ([0.0, 0.0], [50.0, 50.0]);
        assert!(index.in_box(low, high, false).is_empty());
        assert_eq!(index.in_box(low, high, true), vec![3]);
    }

    #[test]
    fn a_fill_is_taken_by_a_box_that_only_crosses_its_edge() {
        let index = PlanIndex::build(&[fill(vec![square(40.0, 90.0)], 5)]);
        let (low, high) = ([0.0, 0.0], [50.0, 50.0]);
        assert!(index.in_box(low, high, false).is_empty());
        assert_eq!(index.in_box(low, high, true), vec![5]);
    }

    /// A wall's plan body is drawn as a hatched region (#1819): a click inside it, far from its
    /// outline lines, picks the wall, and a crossing box takes it; a window box needs all of it.
    #[test]
    fn a_hatched_wall_region_is_picked_inside_and_taken_by_a_box() {
        let wall = hatch(
            vec![vec![
                [0.0, 0.0],
                [5000.0, 0.0],
                [5000.0, 230.0],
                [0.0, 230.0],
            ]],
            12,
        );
        let index = PlanIndex::build(&[wall]);
        // At 7.5 mm a pixel, a 6 px reach is 45 mm, and the middle is 115 mm from every line.
        assert_eq!(index.pick([2500.0, 115.0], 45.0), Some(12));
        assert_eq!(index.in_box([2400.0, 0.0], [2600.0, 230.0], true), vec![12]);
        assert!(
            index
                .in_box([2400.0, 0.0], [2600.0, 230.0], false)
                .is_empty()
        );
        assert_eq!(index.in_box([0.0, 0.0], [5000.0, 230.0], false), vec![12]);
    }

    const ALL: [bool; 3] = [true, true, true];

    #[test]
    fn a_snap_to_an_end_takes_the_nearest_end() {
        let index = PlanIndex::build(&[line(&[[0.0, 0.0], [100.0, 0.0]], false, Some(1))]);
        let found = index.snap([99.0, 1.0], 3.0, ALL, &|_| true);
        assert_eq!(found, Some((PageSnap::End, [100.0, 0.0])));
    }

    #[test]
    fn a_snap_to_a_middle_is_the_middle_of_the_line() {
        let index = PlanIndex::build(&[line(&[[0.0, 0.0], [100.0, 0.0]], false, Some(1))]);
        let found = index.snap([49.0, 1.0], 3.0, [false, true, false], &|_| true);
        assert_eq!(found, Some((PageSnap::Mid, [50.0, 0.0])));
    }

    #[test]
    fn a_snap_to_a_crossing_is_where_two_lines_meet() {
        let index = PlanIndex::build(&[
            line(&[[0.0, -10.0], [0.0, 10.0]], false, Some(1)),
            line(&[[-10.0, 0.0], [10.0, 0.0]], false, Some(2)),
        ]);
        let found = index.snap([1.0, 1.0], 3.0, [false, false, true], &|_| true);
        assert_eq!(found, Some((PageSnap::Crossing, [0.0, 0.0])));
    }

    #[test]
    fn a_snap_leaves_out_lines_the_filter_refuses_and_kinds_not_asked_for() {
        let index = PlanIndex::build(&[line(&[[0.0, 0.0], [100.0, 0.0]], false, Some(1))]);
        assert_eq!(index.snap([99.0, 1.0], 3.0, ALL, &|_| false), None);
        assert_eq!(index.snap([99.0, 1.0], 3.0, [false; 3], &|_| true), None);
    }
}
