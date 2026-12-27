//! Joins the cut faces of solids that are one material and one style, so a wall and the slab it
//! stands on, or a wall through a slab, print as one body with one outline. Faces of other
//! materials stay separate. Works on paper millimetres, after the faces are placed on the sheet.

use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};

/// A closed loop of points on the paper.
pub type Loop = Vec<[f64; 2]>;

/// The loops of one solid's cut face: an outer loop and its holes, as the paper shows them.
pub type Face = Vec<Loop>;

/// The key that says which faces may join: the same fills and the same colour, so one material
/// and one style. Faces with another key stay separate.
#[must_use]
pub fn body_key(fills: &[[f32; 3]], colour: [f32; 3]) -> String {
    format!("{fills:?}{colour:?}")
}

/// Twice the signed area of a loop, positive for a counter-clockwise loop.
fn area2(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// Whether a point lies inside a loop, by counting crossings of a ray to the right.
fn inside(point: [f64; 2], loop_: &[[f64; 2]]) -> bool {
    let n = loop_.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (loop_[i], loop_[j]);
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// One face as a polygon: its outer loop with the holes inside it. A loop inside another loop
/// counts as a hole of the smallest loop around it, so nested islands are kept apart.
fn polygon_of(face: &[Loop]) -> Vec<Polygon<f64>> {
    let mut loops: Vec<&Loop> = face.iter().filter(|l| l.len() >= 3).collect();
    loops.sort_by(|a, b| area2(b).abs().total_cmp(&area2(a).abs()));
    let depth = |index: usize| {
        let probe = loops[index][0];
        (0..loops.len())
            .filter(|&other| other != index && inside(probe, loops[other]))
            .count()
    };
    let mut polygons: Vec<(usize, Polygon<f64>)> = Vec::new();
    let mut holes: Vec<(usize, Loop)> = Vec::new();
    for index in 0..loops.len() {
        let level = depth(index);
        if level % 2 == 0 {
            let ring = to_line(loops[index]);
            polygons.push((level, Polygon::new(ring, Vec::new())));
        } else {
            holes.push((level, loops[index].clone()));
        }
    }
    // Each hole goes to the smallest outer loop that holds it: the deepest one before it.
    let mut out: Vec<Polygon<f64>> = Vec::new();
    for (level, polygon) in &polygons {
        let mine: Vec<LineString<f64>> = holes
            .iter()
            .filter(|(hole_level, hole)| {
                *hole_level == level + 1
                    && inside(
                        hole[0],
                        polygon
                            .exterior()
                            .0
                            .iter()
                            .map(|c| [c.x, c.y])
                            .collect::<Vec<_>>()
                            .as_slice(),
                    )
            })
            .map(|(_, hole)| to_line(hole))
            .collect();
        out.push(Polygon::new(polygon.exterior().clone(), mine));
    }
    out
}

fn to_line(points: &[[f64; 2]]) -> LineString<f64> {
    LineString::from(
        points
            .iter()
            .map(|p| Coord { x: p[0], y: p[1] })
            .collect::<Vec<_>>(),
    )
}

/// The union of the given faces, as loops on the paper: one outer loop per piece, with its holes.
/// When a face cannot be read as polygons, its loops are kept as they are, so nothing is lost.
#[must_use]
pub fn union(faces: &[Face]) -> Vec<Loop> {
    let mut joined = MultiPolygon::new(Vec::new());
    for face in faces {
        let parts = polygon_of(face);
        if parts.is_empty() {
            return faces.iter().flatten().cloned().collect();
        }
        joined = joined.union(&MultiPolygon::new(parts));
    }
    let mut loops = Vec::new();
    for polygon in joined.0 {
        loops.push(open(polygon.exterior()));
        loops.extend(polygon.interiors().iter().map(open));
    }
    if loops.is_empty() {
        return faces.iter().flatten().cloned().collect();
    }
    loops
}

/// The faces with the holes' area taken away: what is left of the faces where no hole is. Used so
/// a column that stands in a wall wins its own area: the wall's fill stops at the column's outline.
/// With no hole the faces are returned as they are.
#[must_use]
pub fn cut_away(faces: &[Face], holes: &[Face]) -> Vec<Loop> {
    let mut kept = MultiPolygon::new(Vec::new());
    for face in faces {
        let parts = polygon_of(face);
        if parts.is_empty() {
            return faces.iter().flatten().cloned().collect();
        }
        kept = kept.union(&MultiPolygon::new(parts));
    }
    let mut cut = MultiPolygon::new(Vec::new());
    for face in holes {
        cut = cut.union(&MultiPolygon::new(polygon_of(face)));
    }
    let left = if cut.0.is_empty() {
        kept
    } else {
        kept.difference(&cut)
    };
    let mut loops = Vec::new();
    for polygon in left.0 {
        loops.push(open(polygon.exterior()));
        loops.extend(polygon.interiors().iter().map(open));
    }
    loops
}


/// The runs of a hatch with the parts inside the holes' outlines taken away: a hatch line stops at
/// a column that stands in its wall, and resumes past it. A run's pieces come back as two-point runs.
#[must_use]
pub fn clip_runs(runs: Vec<Vec<[f64; 2]>>, holes: &[Face]) -> Vec<Vec<[f64; 2]>> {
    if holes.is_empty() {
        return runs;
    }
    let outlines: Vec<&Loop> = holes
        .iter()
        .filter_map(|face| {
            face.iter()
                .max_by(|a, b| area2(a).abs().total_cmp(&area2(b).abs()))
        })
        .collect();
    let inside_any = |p: [f64; 2]| outlines.iter().any(|l| l.len() >= 3 && inside(p, l));
    let mut out = Vec::new();
    for run in runs {
        for pair in run.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut ts = vec![0.0, 1.0];
            for outline in &outlines {
                let n = outline.len();
                for i in 0..n {
                    if let Some(t) = crossing(a, b, outline[i], outline[(i + 1) % n]) {
                        ts.push(t);
                    }
                }
            }
            ts.sort_by(f64::total_cmp);
            let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            for w in ts.windows(2) {
                if w[1] - w[0] < 1e-9 {
                    continue;
                }
                if !inside_any(at((w[0] + w[1]) / 2.0)) {
                    out.push(vec![at(w[0]), at(w[1])]);
                }
            }
        }
    }
    out
}

/// Where segment `a`-`b` crosses segment `c`-`d`, as its parameter along `a`-`b`, when both are inside.
fn crossing(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<f64> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-12 {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let t = (q[0] * s[1] - q[1] * s[0]) / den;
    let u = (q[0] * r[1] - q[1] * r[0]) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

fn open(ring: &LineString<f64>) -> Loop {
    let mut points: Vec<[f64; 2]> = ring.0.iter().map(|c| [c.x, c.y]).collect();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn outlines(faces: &[Face]) -> usize {
        union(faces).len()
    }

    #[test]
    fn a_wall_standing_on_a_slab_is_one_outline_when_they_share_a_material() {
        // A slab 0 to 10 wide and 0 to 2 high; a wall on it from 0 to 2 high, 2 to 4 up.
        let slab = vec![rect(0.0, 0.0, 10.0, 2.0)];
        let wall = vec![rect(4.0, 2.0, 6.0, 6.0)];
        let joined = union(&[slab, wall]);
        assert_eq!(joined.len(), 1, "one body: {joined:?}");
        assert_eq!(
            joined[0].len(),
            8,
            "the slab's top and the wall's sides, one outline"
        );
    }

    #[test]
    fn a_wall_through_a_slab_is_one_outline() {
        let slab = vec![rect(0.0, 0.0, 10.0, 2.0)];
        let wall = vec![rect(4.0, -2.0, 6.0, 4.0)];
        assert_eq!(outlines(&[slab, wall]), 1);
    }

    #[test]
    fn a_gap_of_one_millimetre_does_not_close() {
        let left = vec![rect(0.0, 0.0, 10.0, 2.0)];
        let right = vec![rect(11.0, 0.0, 20.0, 2.0)];
        assert_eq!(outlines(&[left, right]), 2);
    }

    #[test]
    fn a_hole_is_kept_when_faces_join() {
        // A frame of 0 to 10 with a hole 3 to 7, and a block filling the hole's left side.
        let frame = vec![rect(0.0, 0.0, 10.0, 10.0), rect(3.0, 3.0, 7.0, 7.0)];
        let block = vec![rect(-2.0, 4.0, 3.0, 6.0)];
        let joined = union(&[frame, block]);
        assert_eq!(joined.len(), 2, "one outer loop and its hole: {joined:?}");
    }

    #[test]
    fn a_face_that_cannot_be_read_keeps_its_loops() {
        let degenerate = vec![vec![[0.0, 0.0], [1.0, 0.0]]];
        let kept = union(&[degenerate.clone()]);
        assert_eq!(kept, degenerate.concat());
    }
}

#[cfg(test)]
mod key_tests {
    use super::body_key;

    #[test]
    fn two_materials_have_two_keys_and_one_material_has_one() {
        let concrete = [[0.5, 0.5, 0.5]];
        let brick = [[0.7, 0.3, 0.2]];
        assert_ne!(body_key(&concrete, concrete[0]), body_key(&brick, brick[0]));
        assert_eq!(
            body_key(&concrete, concrete[0]),
            body_key(&concrete, concrete[0])
        );
    }
}

#[cfg(test)]
mod cut_away_tests {
    use super::*;

    fn area(loops: &[Loop]) -> f64 {
        loops.iter().map(|l| area2(l).abs() / 2.0).sum()
    }

    #[test]
    fn a_column_takes_its_area_out_of_a_wall_face_in_millimetres() {
        // A wall 10 mm long and 2 mm thick on the paper: 20 mm². A column 2 mm by 2 mm through it
        // (4 mm²) takes its area out: 16 mm² is left, in two pieces either side of the column.
        let wall: Face = vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 2.0], [0.0, 2.0]]];
        let column: Face = vec![vec![[4.0, 0.0], [6.0, 0.0], [6.0, 2.0], [4.0, 2.0]]];
        let left = cut_away(std::slice::from_ref(&wall), &[column]);
        assert_eq!(left.len(), 2, "one piece either side of the column");
        assert!((area(&left) - 16.0).abs() < 1e-9, "20 minus 4 is 16, got {}", area(&left));
    }

    #[test]
    fn a_wall_with_no_column_keeps_its_whole_area() {
        let wall: Face = vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 2.0], [0.0, 2.0]]];
        let left = cut_away(std::slice::from_ref(&wall), &[]);
        assert!((area(&left) - 20.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod trim_tests {
    use super::*;

    fn length(runs: &[Vec<[f64; 2]>]) -> f64 {
        runs.iter()
            .map(|r| {
                let (a, b) = (r[0], r[r.len() - 1]);
                ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
            })
            .sum()
    }

    fn perimeter(loops: &[Loop]) -> f64 {
        loops
            .iter()
            .map(|l| {
                (0..l.len())
                    .map(|i| {
                        let (a, b) = (l[i], l[(i + 1) % l.len()]);
                        ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
                    })
                    .sum::<f64>()
            })
            .sum()
    }

    #[test]
    fn a_hatch_line_stops_at_a_column_and_resumes_past_it_in_millimetres() {
        // A hatch line 10 mm long across the wall at height 1 mm; the column is 4 to 6 mm along it.
        // Two pieces are left, 4 mm each: 8 mm in all, none of it inside the column.
        let column: Face = vec![vec![[4.0, 0.0], [6.0, 0.0], [6.0, 2.0], [4.0, 2.0]]];
        let run = vec![vec![[0.0, 1.0], [10.0, 1.0]]];
        let clipped = clip_runs(run, &[column]);
        assert_eq!(clipped.len(), 2);
        assert!((length(&clipped) - 8.0).abs() < 1e-9, "10 minus the column's 2 is 8");
        for piece in &clipped {
            let mid = (piece[0][0] + piece[1][0]) / 2.0;
            assert!(!(4.0..=6.0).contains(&mid), "no piece inside the column");
        }
    }

    #[test]
    fn a_wall_outline_stops_at_the_column_as_its_trimmed_face_does_in_millimetres() {
        // The wall's outline is 24 mm (10 + 2 + 10 + 2) before the column. After the column takes
        // its middle, the two 4 by 2 pieces have 12 mm each: 24 mm in all, the column's own edge
        // included, which the column draws itself.
        let wall: Face = vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 2.0], [0.0, 2.0]]];
        let column: Face = vec![vec![[4.0, 0.0], [6.0, 0.0], [6.0, 2.0], [4.0, 2.0]]];
        let left = cut_away(std::slice::from_ref(&wall), &[column]);
        assert!((perimeter(&left) - 24.0).abs() < 1e-9, "got {}", perimeter(&left));
    }
}
