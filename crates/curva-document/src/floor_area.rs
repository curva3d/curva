//! Floor areas: a closed centre-line loop of a level's outer walls, offset to its faces, and the
//! areas measured from it (see docs/drafts/floor-area.md). Points are in the model's units.

use curva_kernel::Point;

/// What an area is measured to: the outer face of the walls, their centre line or their inner face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Outer,
    Centre,
    Inner,
}

/// The loop's signed area (positive when it runs counter-clockwise).
fn signed_area(loop_: &[Point]) -> f64 {
    loop_
        .iter()
        .zip(loop_.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum::<f64>()
        / 2.0
}

/// The loop offset by `distance` to its left (positive: inward for a counter-clockwise loop, outward
/// for a clockwise one), with each corner moved along the bisector of its two edges. Right angles
/// and other corners that are not degenerate give the exact face of a straight wall.
#[must_use]
pub fn offset_loop(loop_: &[Point], distance: f64) -> Vec<Point> {
    let n = loop_.len();
    let ccw = signed_area(loop_) >= 0.0;
    // A positive distance moves each edge toward the loop's interior when the loop is counter-clockwise.
    let sign = if ccw { 1.0 } else { -1.0 };
    (0..n)
        .map(|i| {
            let prev = loop_[(i + n - 1) % n];
            let at = loop_[i];
            let next = loop_[(i + 1) % n];
            let normal = |a: Point, b: Point| {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dy * dy).sqrt().max(f64::MIN_POSITIVE);
                // The left normal of an edge, for a counter-clockwise loop pointing inward.
                [-dy / len, dx / len]
            };
            let n1 = normal(prev, at);
            let n2 = normal(at, next);
            let dot = n1[0] * n2[0] + n1[1] * n2[1];
            let scale = distance * sign / (1.0 + dot).max(1e-9);
            [
                at[0] + (n1[0] + n2[0]) * scale,
                at[1] + (n1[1] + n2[1]) * scale,
                at[2],
            ]
        })
        .collect()
}

/// The outline a measure gives for a centre loop of walls `thickness` thick: the outer face is half
/// the thickness outside the centre line, the inner face half inside it.
#[must_use]
pub fn measured_outline(centre: &[Point], thickness: f64, measure: Measure) -> Vec<Point> {
    let half = thickness / 2.0;
    match measure {
        Measure::Centre => centre.to_vec(),
        // A positive offset is inward for a counter-clockwise loop, so the outer face is negative.
        Measure::Inner => offset_loop(centre, half),
        Measure::Outer => offset_loop(centre, -half),
    }
}

/// The area of a closed outline in square metres, given the model's millimetres to one unit.
#[must_use]
pub fn square_metres(outline: &[Point], millimetres_per_unit: f64) -> f64 {
    let area_units = signed_area(outline).abs();
    let metres_per_unit = millimetres_per_unit / 1000.0;
    area_units * metres_per_unit * metres_per_unit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A counter-clockwise rectangle of centre lines, `w` by `h` model units.
    fn centre(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    #[test]
    fn an_eight_by_six_metre_centre_line_loop_with_300_mm_walls_measures_52_43_and_48_square_metres() {
        // In a millimetre model: 8000 by 6000 mm of centre line, 300 mm thick.
        let loop_ = centre(8000.0, 6000.0);
        let outer = measured_outline(&loop_, 300.0, Measure::Outer);
        let inner = measured_outline(&loop_, 300.0, Measure::Inner);
        let mid = measured_outline(&loop_, 300.0, Measure::Centre);
        assert!((square_metres(&outer, 1.0) - 52.29).abs() < 1e-9);
        assert!((square_metres(&mid, 1.0) - 48.00).abs() < 1e-9);
        assert!((square_metres(&inner, 1.0) - 43.89).abs() < 1e-9);
    }

    #[test]
    fn the_same_building_in_a_metre_model_measures_the_same_square_metres() {
        // 8 by 6 m of centre line, 0.3 m thick: the millimetres per unit is 1000.
        let loop_ = centre(8.0, 6.0);
        let outer = measured_outline(&loop_, 0.3, Measure::Outer);
        let inner = measured_outline(&loop_, 0.3, Measure::Inner);
        let mid = measured_outline(&loop_, 0.3, Measure::Centre);
        assert!((square_metres(&outer, 1000.0) - 52.29).abs() < 1e-9);
        assert!((square_metres(&mid, 1000.0) - 48.00).abs() < 1e-9);
        assert!((square_metres(&inner, 1000.0) - 43.89).abs() < 1e-9);
    }

    #[test]
    fn a_clockwise_loop_gives_the_same_faces() {
        let mut loop_ = centre(8000.0, 6000.0);
        loop_.reverse();
        let outer = measured_outline(&loop_, 300.0, Measure::Outer);
        assert!((square_metres(&outer, 1.0) - 52.29).abs() < 1e-9);
    }
}

/// A wall for a floor area: its centre path (in the model's units, a closed path repeats its first
/// point at the end or not) and its thickness in the same units.
#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub path: Vec<Point>,
    pub thickness: f64,
}

/// One building's footprint: its outer outline (counter-clockwise, at its outer faces) and its area
/// in square metres, with the courtyards inside it taken out.
#[derive(Clone, Debug, PartialEq)]
pub struct Footprint {
    pub outline: Vec<Point>,
    pub area_m2: f64,
}

/// Rounds a point to a key for matching the ends of walls (a micro-unit grid).
fn key_of(p: Point) -> (i64, i64) {
    ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64)
}

/// The wall segments of a path, as (start, end): a closed path (its last point is its first) closes
/// on itself.
fn segments_of(path: &[Point]) -> Vec<(Point, Point)> {
    let mut pts = path.to_vec();
    let closed = pts.len() > 2 && key_of(pts[0]) == key_of(pts[pts.len() - 1]);
    if closed {
        pts.pop();
    }
    let n = pts.len();
    let count = if closed { n } else { n.saturating_sub(1) };
    (0..count).map(|i| (pts[i], pts[(i + 1) % n])).collect()
}

/// The loop without the corners that lie on a straight run between their neighbours.
fn straightened(pts: &[Point]) -> Vec<Point> {
    let n = pts.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            cross.abs() > 1e-9
        })
        .map(|i| pts[i])
        .collect()
}

/// The footprints of a level's walls: each building's outer outline and area, with the courtyards
/// (given by a point inside each) taken out. The walls are bands `thickness` wide about their centre
/// paths; the buildings are the parts of the bands' union, with the rooms inside them kept.
///
/// Only walls square to the axes are measured for now. A wall that does not close gives an error
/// naming the place of each gap, as do walls that are not square to the axes.
///
/// # Errors
///
/// The message names each gap's place, or the wall that is not square to the axes.
pub fn footprints(
    walls: &[Wall],
    courtyards: &[Point],
    millimetres_per_unit: f64,
) -> Result<Vec<Footprint>, String> {
    let segments: Vec<(Point, Point, f64)> = walls
        .iter()
        .flat_map(|wall| {
            segments_of(&wall.path)
                .into_iter()
                .map(move |(a, b)| (a, b, wall.thickness / 2.0))
        })
        .collect();
    // Each end's count: a point two walls share is joined, and a band there reaches the join.
    let mut ends: std::collections::BTreeMap<(i64, i64), (Point, usize)> = Default::default();
    for (a, b, _) in &segments {
        for p in [*a, *b] {
            ends.entry(key_of(p)).or_insert((p, 0)).1 += 1;
        }
    }
    let gaps: Vec<String> = ends
        .values()
        .filter(|(_, count)| *count == 1)
        .map(|(p, _)| format!("({:.0}, {:.0})", p[0], p[1]))
        .collect();
    if !gaps.is_empty() {
        return Err(format!("the walls do not close: a gap at {}", gaps.join(", ")));
    }
    let reach = |p: Point, h: f64| -> f64 {
        if ends.get(&key_of(p)).is_some_and(|(_, count)| *count >= 2) {
            h
        } else {
            0.0
        }
    };
    // Each segment's band, as x0, x1, y0, y1.
    let mut rects: Vec<[f64; 4]> = Vec::new();
    for (a, b, h) in &segments {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx.abs() > 1e-9 && dy.abs() > 1e-9 {
            return Err(format!(
                "a wall from ({:.0}, {:.0}) to ({:.0}, {:.0}) is not square to the axes; it is not measured yet",
                a[0], a[1], b[0], b[1]
            ));
        }
        let (ea, eb) = (reach(*a, *h), reach(*b, *h));
        if dy.abs() <= 1e-9 {
            let (lo, hi, ext_lo, ext_hi) = if dx >= 0.0 {
                (a[0], b[0], ea, eb)
            } else {
                (b[0], a[0], eb, ea)
            };
            rects.push([lo - ext_lo, hi + ext_hi, a[1] - h, a[1] + h]);
        } else {
            let (lo, hi, ext_lo, ext_hi) = if dy >= 0.0 {
                (a[1], b[1], ea, eb)
            } else {
                (b[1], a[1], eb, ea)
            };
            rects.push([a[0] - h, a[0] + h, lo - ext_lo, hi + ext_hi]);
        }
    }
    let mut xs: Vec<f64> = rects.iter().flat_map(|r| [r[0], r[1]]).collect();
    let mut ys: Vec<f64> = rects.iter().flat_map(|r| [r[2], r[3]]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    ys.sort_by(f64::total_cmp);
    ys.dedup();
    if xs.len() < 2 || ys.len() < 2 {
        return Ok(Vec::new());
    }
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    // Padded by one cell all round, so the outside is always one connected region.
    let (w, h) = (nx + 2, ny + 2);
    let index = |v: &[f64], x: f64| v.iter().position(|&c| (c - x).abs() < 1e-9);
    let mut filled = vec![false; w * h];
    for r in &rects {
        let (Some(i0), Some(i1), Some(j0), Some(j1)) =
            (index(&xs, r[0]), index(&xs, r[1]), index(&ys, r[2]), index(&ys, r[3]))
        else {
            continue;
        };
        for i in i0..i1 {
            for j in j0..j1 {
                filled[(i + 1) * h + (j + 1)] = true;
            }
        }
    }
    // The outside: unfilled cells reachable from the padding.
    let flood = |start: usize, mask: &dyn Fn(usize) -> bool, seen: &mut Vec<bool>| {
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(c) = stack.pop() {
            let (i, j) = (c / h, c % h);
            let mut next = Vec::with_capacity(4);
            if i > 0 {
                next.push(c - h);
            }
            if i + 1 < w {
                next.push(c + h);
            }
            if j > 0 {
                next.push(c - 1);
            }
            if j + 1 < h {
                next.push(c + 1);
            }
            for n in next {
                if !seen[n] && mask(n) {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
    };
    let mut outside = vec![false; w * h];
    flood(0, &|c| !filled[c], &mut outside);
    // A courtyard is a hole given by a point: its unfilled cells are taken out with the outside.
    let mut court = vec![false; w * h];
    for p in courtyards {
        let (Some(i), Some(j)) = (
            xs.windows(2).position(|s| p[0] >= s[0] && p[0] < s[1]),
            ys.windows(2).position(|s| p[1] >= s[0] && p[1] < s[1]),
        ) else {
            continue;
        };
        let start = (i + 1) * h + (j + 1);
        if !filled[start] && !outside[start] && !court[start] {
            flood(start, &|c| !filled[c] && !outside[c], &mut court);
        }
    }
    let envelope = |c: usize| !outside[c] && !court[c];
    // Each building: a connected part of the envelope.
    let mut label = vec![usize::MAX; w * h];
    let mut footprints = Vec::new();
    let scale = (millimetres_per_unit / 1000.0).powi(2);
    for start in 0..w * h {
        // Only interior cells are part of a building.
        let (i, j) = (start / h, start % h);
        if i == 0 || j == 0 || i + 1 >= w || j + 1 >= h {
            continue;
        }
        if !envelope(start) || label[start] != usize::MAX {
            continue;
        }
        let mut members = vec![false; w * h];
        flood(start, &|c| envelope(c), &mut members);
        for (c, m) in members.iter().enumerate() {
            if *m {
                label[c] = start;
            }
        }
        let mut area_units = 0.0;
        let mut next: std::collections::HashMap<(usize, usize), (usize, usize)> = Default::default();
        for c in (0..w * h).filter(|&c| members[c]) {
            let (i, j) = (c / h, c % h);
            let (ci, cj) = (i - 1, j - 1);
            area_units += (xs[ci + 1] - xs[ci]) * (ys[cj + 1] - ys[cj]);
            // Each side with a neighbour outside the building: its edge, the building on its left.
            // The padded index runs `c - h` to the left, `c + h` to the right, `c - 1` below and `c + 1` above.
            if !members[c - h] {
                next.insert((ci, cj + 1), (ci, cj));
            }
            if !members[c + h] {
                next.insert((ci + 1, cj), (ci + 1, cj + 1));
            }
            if !members[c - 1] {
                next.insert((ci, cj), (ci + 1, cj));
            }
            if !members[c + 1] {
                next.insert((ci + 1, cj + 1), (ci, cj + 1));
            }
        }
        // The loop with the largest area is the outer outline; the others are courtyards' edges.
        let mut best: Option<(f64, Vec<Point>)> = None;
        while let Some(&first) = next.keys().next() {
            let mut loop_ = vec![first];
            let mut at = first;
            while let Some(to) = next.remove(&at) {
                at = to;
                if at == first {
                    break;
                }
                loop_.push(at);
            }
            let pts: Vec<Point> = straightened(&loop_.iter().map(|&(x, y)| [xs[x], ys[y], 0.0]).collect::<Vec<Point>>());
            let area = signed_area(&pts);
            if best.as_ref().map_or(true, |(a, _)| area.abs() > a.abs()) {
                best = Some((area, pts));
            }
        }
        if let Some((area, outline)) = best {
            let outline = if area < 0.0 {
                outline.into_iter().rev().collect()
            } else {
                outline
            };
            footprints.push(Footprint {
                outline,
                area_m2: area_units.abs() * scale,
            });
        }
    }
    Ok(footprints)
}

#[cfg(test)]
mod footprint_tests {
    use super::*;

    /// A closed centre path of an L shape: 8000 by 6000 with the top right 4000 by 3000 cut away.
    fn l_shape(unit: f64) -> Vec<Point> {
        [
            [0.0, 0.0],
            [8000.0, 0.0],
            [8000.0, 3000.0],
            [4000.0, 3000.0],
            [4000.0, 6000.0],
            [0.0, 6000.0],
            [0.0, 0.0],
        ]
        .iter()
        .map(|p| [p[0] / unit, p[1] / unit, 0.0])
        .collect()
    }

    fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64, unit: f64) -> Vec<Point> {
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]
            .iter()
            .map(|p| [p[0] / unit, p[1] / unit, 0.0])
            .collect()
    }

    #[test]
    fn an_l_shape_is_measured_round_its_outer_faces_in_both_units() {
        // Centre lines 8000 by 6000 with a 4000 by 3000 notch; 300 mm walls: outer faces 8300 by
        // 3300 plus 4300 by 3000 = 40.29 m².
        for (unit, mm_per_unit) in [(1.0, 1.0), (1000.0, 1000.0)] {
            let walls = vec![Wall { path: l_shape(unit), thickness: 300.0 / mm_per_unit }];
            let found = footprints(&walls, &[], mm_per_unit).expect("a closed L");
            assert_eq!(found.len(), 1);
            assert!((found[0].area_m2 - 40.29).abs() < 1e-9, "got {}", found[0].area_m2);
            assert_eq!(found[0].outline.len(), 6, "an L has six corners");
        }
    }

    #[test]
    fn a_courtyard_is_taken_out_of_the_outer_faces_in_both_units() {
        // Outer walls: centre 8000 by 6000. Courtyard walls: centre 4000 by 2000 at (2000, 2000).
        // Outer faces 52.29 m²; the courtyard's inner faces 3700 by 1700 = 6.29 m²; 46.00 m² left.
        for (unit, mm_per_unit) in [(1.0, 1.0), (1000.0, 1000.0)] {
            let walls = vec![
                Wall { path: rectangle(0.0, 0.0, 8000.0, 6000.0, unit), thickness: 300.0 / mm_per_unit },
                Wall { path: rectangle(2000.0, 2000.0, 6000.0, 4000.0, unit), thickness: 300.0 / mm_per_unit },
            ];
            let at = [4000.0 / unit, 3000.0 / unit, 0.0];
            let found = footprints(&walls, &[at], mm_per_unit).expect("a closed courtyard");
            assert_eq!(found.len(), 1);
            assert!((found[0].area_m2 - 46.00).abs() < 1e-9, "got {}", found[0].area_m2);
        }
    }

    #[test]
    fn two_separate_buildings_give_two_areas() {
        let walls = vec![
            Wall { path: rectangle(0.0, 0.0, 4000.0, 3000.0, 1.0), thickness: 300.0 },
            Wall { path: rectangle(10000.0, 0.0, 14000.0, 3000.0, 1.0), thickness: 300.0 },
        ];
        let found = footprints(&walls, &[], 1.0).expect("two closed rectangles");
        assert_eq!(found.len(), 2);
        assert!((found[0].area_m2 + found[1].area_m2 - 2.0 * 4.3 * 3.3).abs() < 1e-9);
    }

    #[test]
    fn a_wall_that_does_not_close_names_the_place_of_the_gap() {
        let open = vec![[0.0, 0.0, 0.0], [8000.0, 0.0, 0.0], [8000.0, 6000.0, 0.0], [0.0, 6000.0, 0.0]];
        let walls = vec![Wall { path: open, thickness: 300.0 }];
        let err = footprints(&walls, &[], 1.0).expect_err("an open wall has a gap");
        assert!(err.contains("(0, 0)") && err.contains("(0, 6000)"), "got {err}");
    }
}
