//! MeshSelfIntersect, for triangles: the polylines where a mesh's triangles cut through each other. The
//! cut of two triangles is a segment on the line where their planes meet; segments that meet end to end
//! are chained into polylines.
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through `Mesh.GetSelfIntersections(0.001, ...)`,
//! whose `perforations` output is the crossing polylines. The command's prompts and defaults are **to
//! confirm on screen**. "Shares an edge" below means two corner positions in common, welded or not.
//!
//! - **Crossing:** a triangle cutting through another gives one perforation, the segment of the cut.
//! - **Sharing one corner:** still compared; a cut from the shared corner is reported.
//! - **Sharing an edge:** never reported, whether coplanar or folded, welded or not.
//! - **Touching along part of an edge:** the overlap of the two edges is reported.
//! - **Touching at a point:** nothing.
//! - **Coplanar overlap:** no perforation. Rhino gives an overlap polyline instead, which is not
//!   implemented here.
//! - **Chaining:** a sheet cut by a sheet gives one polyline through every point where the cut passes an
//!   edge of either sheet. A closed cut gives a closed polyline whose last point repeats its first.
//! - **Order:** Rhino's start point and direction are not matched; this module's are whatever chaining
//!   gives.
//! - **Not implemented:** overlap polylines, the overlap mesh, and faces with more than three corners,
//!   which are skipped.

use crate::{Mesh, Point};

impl Mesh {
    /// The polylines where the mesh's triangles cut each other, chained end to end. Pairs of triangles that
    /// share an edge are not compared, and faces with more than three corners are skipped. Every other pair
    /// is tested, so the time grows with the square of the face count. `tolerance` joins segment ends,
    /// decides coplanarity and decides when two corners are the same point. See the module notes.
    // CUSTOM MESH OPERATION: mesh-self-intersect
    #[must_use]
    pub fn self_intersection_polylines(&self, tolerance: f64) -> Vec<Vec<Point>> {
        let points = self.vertices();
        let triangles: Vec<[Point; 3]> = (0..self.face_count())
            .filter_map(|f| {
                let &[a, b, c] = self.face(f) else {
                    return None;
                };
                Some([a, b, c].map(|v| points[v as usize]))
            })
            .collect();
        let mut segments = Vec::new();
        for (i, t) in triangles.iter().enumerate() {
            for u in &triangles[i + 1..] {
                if shared_corners(t, u, tolerance) >= 2 {
                    continue;
                }
                if let Some(segment) = crossing(*t, *u, tolerance) {
                    segments.push(segment);
                }
            }
        }
        chain(segments, tolerance)
    }
}

/// How many corners of `t` are the same point as a corner of `u`.
fn shared_corners(t: &[Point; 3], u: &[Point; 3], tol: f64) -> usize {
    t.iter()
        .filter(|p| u.iter().any(|q| near(**p, *q, tol)))
        .count()
}

/// The segment where two triangles cross, or `None` when they miss, touch at one point or are coplanar.
fn crossing(t: [Point; 3], u: [Point; 3], tol: f64) -> Option<(Point, Point)> {
    let (nt, nu) = (normal(t), normal(u));
    let (ct, cu) = (dot(nt, t[0]), dot(nu, u[0]));
    let du = u.map(|p| dot(nt, p) - ct);
    let dt = t.map(|p| dot(nu, p) - cu);
    if du.iter().all(|d| d.abs() <= tol) || dt.iter().all(|d| d.abs() <= tol) {
        return None;
    }
    // Each triangle's section by the other's plane lies on the line where the two planes meet.
    let section_t = section(t, dt, tol)?;
    let section_u = section(u, du, tol)?;
    let dir = cross(nt, nu);
    let lam = |p: Point| dot(p, dir);
    let (t_lo, t_hi) = ordered(section_t, lam);
    let (u_lo, u_hi) = ordered(section_u, lam);
    let lo = if lam(t_lo) >= lam(u_lo) { t_lo } else { u_lo };
    let hi = if lam(t_hi) <= lam(u_hi) { t_hi } else { u_hi };
    let length = dot(dir, dir).sqrt();
    (lam(hi) - lam(lo) > tol * length).then_some((lo, hi))
}

/// The two distinct points where a triangle meets a plane, given its corners' signed distances to that
/// plane; `None` when it meets the plane at fewer than two points.
fn section(tri: [Point; 3], dist: [f64; 3], tol: f64) -> Option<[Point; 2]> {
    let mut found: Vec<Point> = Vec::new();
    let mut add = |p: Point| {
        if found.iter().all(|q| distance2(*q, p) > tol * tol) {
            found.push(p);
        }
    };
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let (p, q) = (tri[a], tri[b]);
        let (dp, dq) = (dist[a], dist[b]);
        if dp.abs() <= tol {
            add(p);
        }
        if dp * dq < 0.0 {
            let s = dp / (dp - dq);
            add([0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * s));
        }
    }
    found.try_into().ok()
}

/// The two ends of a segment, lower then higher by `key`.
fn ordered(ends: [Point; 2], key: impl Fn(Point) -> f64) -> (Point, Point) {
    if key(ends[0]) <= key(ends[1]) {
        (ends[0], ends[1])
    } else {
        (ends[1], ends[0])
    }
}

/// Joins segments that meet end to end into polylines. A segment joins the first polyline it meets at an
/// end; polylines that then meet end to end are joined in turn.
fn chain(segments: Vec<(Point, Point)>, tol: f64) -> Vec<Vec<Point>> {
    let mut lines: Vec<Vec<Point>> = Vec::new();
    for (p, q) in segments {
        if !lines.iter_mut().any(|line| attach(line, p, q, tol)) {
            lines.push(vec![p, q]);
        }
    }
    while let Some((i, j)) = meeting_pair(&lines, tol) {
        let tail = lines.remove(j);
        // Removing line `j` moves a later line down one place.
        let head = if j < i { i - 1 } else { i };
        lines[head].extend(tail.into_iter().skip(1));
    }
    lines
}

/// Adds the segment `p`-`q` to `line` if it meets one of the line's ends; `false` when it does not.
fn attach(line: &mut Vec<Point>, p: Point, q: Point, tol: f64) -> bool {
    let (first, last) = (line[0], line[line.len() - 1]);
    if near(last, p, tol) {
        line.push(q);
    } else if near(last, q, tol) {
        line.push(p);
    } else if near(first, q, tol) {
        line.insert(0, p);
    } else if near(first, p, tol) {
        line.insert(0, q);
    } else {
        return false;
    }
    true
}

/// Two polylines `(i, j)` where line `i` ends where line `j` starts; `i` may come before or after `j`.
fn meeting_pair(lines: &[Vec<Point>], tol: f64) -> Option<(usize, usize)> {
    (0..lines.len()).find_map(|i| {
        let last = lines[i][lines[i].len() - 1];
        (0..lines.len())
            .find(|&j| j != i && near(last, lines[j][0], tol))
            .map(|j| (i, j))
    })
}

fn near(a: Point, b: Point, tol: f64) -> bool {
    distance2(a, b) <= tol * tol
}

fn normal(t: [Point; 3]) -> Point {
    cross(sub(t[1], t[0]), sub(t[2], t[0]))
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn distance2(a: Point, b: Point) -> f64 {
    dot(sub(a, b), sub(a, b))
}

#[cfg(test)]
mod tests {
    use super::chain;
    use crate::{Mesh, Point};

    const FLAT: [Point; 3] = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 4.0, 0.0]];
    const CROSSING: [Point; 3] = [[1.0, -1.0, 0.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]];

    /// A mesh of the given triangles, each with corners of its own, so no two share a point index.
    fn mesh_of(tris: &[[Point; 3]]) -> Mesh {
        let points: Vec<Point> = tris.iter().flatten().copied().collect();
        let faces: Vec<Vec<u32>> = (0..tris.len() as u32)
            .map(|t| vec![3 * t, 3 * t + 1, 3 * t + 2])
            .collect();
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// The cuts of a mesh of the given triangles, each with corners of its own.
    fn cuts(tris: &[[Point; 3]]) -> Vec<Vec<Point>> {
        mesh_of(tris).self_intersection_polylines(0.001)
    }

    fn same(p: Point, q: Point) -> bool {
        (0..3).all(|k| (p[k] - q[k]).abs() < 1e-9)
    }

    /// Whether the polyline runs from `a` to `b`, in either direction.
    fn runs_between(line: &[Point], a: Point, b: Point) -> bool {
        let (first, last) = (line[0], line[line.len() - 1]);
        (same(first, a) && same(last, b)) || (same(first, b) && same(last, a))
    }

    #[test]
    fn a_crossing_pair_gives_its_segment() {
        // Rhino 8: one perforation, from (1, 0, 0) to (1, 1, 0).
        let lines = cuts(&[FLAT, CROSSING]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 2);
        assert!(runs_between(&lines[0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]));
    }

    #[test]
    fn triangles_sharing_an_edge_are_not_compared() {
        // Rhino 8: a folded triangle on FLAT's edge from (0, 0, 0) to (4, 0, 0) gave no perforation, with the
        // corners welded and with them unwelded. Compared, the two would cut along that whole edge.
        let welded = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [1.0, 1.0, -1.0],
            ],
            &[vec![0, 1, 2], vec![1, 0, 3]],
        )
        .unwrap();
        assert!(welded.self_intersection_polylines(0.001).is_empty());
        let folded = [[4.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, -1.0]];
        assert!(cuts(&[FLAT, folded]).is_empty());
    }

    #[test]
    fn coplanar_triangles_give_no_perforation() {
        // Rhino 8: the overlap of coplanar triangles is an overlap polyline, not a perforation.
        let overlap = [[1.0, 1.0, 0.0], [5.0, 1.0, 0.0], [1.0, 5.0, 0.0]];
        assert!(cuts(&[FLAT, overlap]).is_empty());
    }

    #[test]
    fn triangles_sharing_one_corner_are_compared() {
        // Rhino 8: one perforation, from the shared corner (0, 0, 0) to (2, 2, 0).
        let mesh = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [2.0, 2.0, 1.0],
                [2.0, 2.0, -1.0],
            ],
            &[vec![0, 1, 2], vec![0, 3, 4]],
        )
        .unwrap();
        let lines = mesh.self_intersection_polylines(0.001);
        assert_eq!(lines.len(), 1);
        assert!(runs_between(&lines[0], [0.0, 0.0, 0.0], [2.0, 2.0, 0.0]));
    }

    #[test]
    fn touching_along_part_of_an_edge_gives_the_overlap() {
        // Rhino 8: the overlap (1, 0, 0) to (3, 0, 0) of a triangle's edge with FLAT's gave one perforation.
        let touch = [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0], [2.0, -2.0, -1.0]];
        let lines = cuts(&[FLAT, touch]);
        assert_eq!(lines.len(), 1);
        assert!(runs_between(&lines[0], [1.0, 0.0, 0.0], [3.0, 0.0, 0.0]));
    }

    #[test]
    fn touching_at_a_point_gives_nothing() {
        // Rhino 8: a triangle touching FLAT's corner (0, 0, 0) at one point gave nothing.
        let touch = [[0.0, 0.0, 0.0], [-2.0, 0.0, -1.0], [0.0, -2.0, -1.0]];
        assert!(cuts(&[FLAT, touch]).is_empty());
    }

    #[test]
    fn a_closed_cut_is_a_closed_polyline() {
        // Rhino 8: a tetrahedron through a sheet gave one closed polyline, its last point repeating its first.
        let mesh = Mesh::new(
            vec![
                [-10.0, -10.0, 0.0],
                [10.0, -10.0, 0.0],
                [0.0, 10.0, 0.0],
                [-2.0, -2.0, -1.0],
                [2.0, -2.0, -1.0],
                [0.0, 2.0, -1.0],
                [0.0, 0.0, 2.0],
            ],
            &[
                vec![0, 1, 2],
                vec![3, 4, 6],
                vec![4, 5, 6],
                vec![5, 3, 6],
                vec![3, 5, 4],
            ],
        )
        .unwrap();
        let lines = mesh.self_intersection_polylines(0.001);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.len(), 4);
        assert!(same(line[0], line[3]));
        let third = 4.0 / 3.0;
        for corner in [
            [-third, -third, 0.0],
            [third, -third, 0.0],
            [0.0, third, 0.0],
        ] {
            assert!(line.iter().any(|p| same(*p, corner)));
        }
    }

    #[test]
    fn a_sheet_cut_by_a_sheet_chains_across_triangles() {
        // Rhino 8: one polyline through (1, 0, 0), (1, 1, 0), (1, 1.4, 0) and (1, 4, 0).
        let mesh = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 4.0, 0.0],
                [0.0, 4.0, 0.0],
                [1.0, -1.0, -2.0],
                [1.0, 5.0, -2.0],
                [1.0, 5.0, 3.0],
                [1.0, -1.0, 3.0],
            ],
            &[vec![0, 1, 2], vec![0, 2, 3], vec![4, 5, 6], vec![4, 6, 7]],
        )
        .unwrap();
        let lines = mesh.self_intersection_polylines(0.001);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.len(), 4);
        assert!(runs_between(line, [1.0, 0.0, 0.0], [1.0, 4.0, 0.0]));
        for p in [[1.0, 1.0, 0.0], [1.0, 1.4, 0.0]] {
            assert!(line.iter().any(|q| same(*q, p)));
        }
    }

    #[test]
    fn segments_that_meet_end_to_end_chain() {
        let (a, b, c): (Point, Point, Point) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        assert_eq!(chain(vec![(a, b), (b, c)], 1e-9), vec![vec![a, b, c]]);
        assert_eq!(chain(vec![(b, c), (a, b)], 1e-9), vec![vec![a, b, c]]);
    }

    #[test]
    fn two_lines_join_whichever_comes_first() {
        // (c, d) starts one line and (a, b) another. (b, c) joins the first line at its start, so the
        // second line, later in the list, now ends where the first starts: the merge must handle that.
        let (a, b, c, d): (Point, Point, Point, Point) = (
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
        );
        assert_eq!(
            chain(vec![(c, d), (a, b), (b, c)], 1e-9),
            vec![vec![a, b, c, d]]
        );
    }
}
