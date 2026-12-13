//! MeshSelfIntersect: the polylines where a mesh's faces cut through each other, as Rhino 8's
//! `MeshSelfIntersect` gives them. Measured in Rhino 8 on 13 and 14 December 2026, on small meshes:
//!
//! - **Crossing:** a face cutting through another gives one polyline, the segment of their cut.
//! - **One mesh only:** faces of two separate meshes that cross give nothing.
//! - **Sharing an edge:** never compared. **Sharing one corner:** compared, and a cut from the shared
//!   corner is reported (measured through RhinoCommon's `GetSelfIntersections` on 12 December).
//! - **Touching along part of an edge:** the overlap of the two edges. **Touching at a point:** nothing.
//! - **Near miss within the tolerance:** an edge of one triangle whose both ends lie within the tolerance of
//!   the other's plane gives the part of it over that triangle, as Rhino 8 did at Document (0.001) for a base
//!   edge 0.0003 above another triangle; the apex, 0.001 above, is left out. Nothing at Auto or Zero.
//! - **Quads:** split along their shorter diagonal, the tie to corners 0 and 2, as `Mesh::triangles`
//!   splits them and as Rhino does. **Ngons:** Rhino cuts each through the triangles it is made of;
//!   Curva has no such triangles and splits each by ear clipping, so the two can differ.
//! - **Coplanar faces:** `CoplanarFaces=Polylines` outlines where two of them overlap, as a closed
//!   polyline. `Drop` and `Mesh` give nothing, as Rhino 8 made no overlap mesh.
//! - **Chaining:** segments that meet end to end form one polyline. A closed cut is a closed polyline
//!   that does not repeat its first point. Rhino's start point and direction are not matched.
//!
//! The pairs of faces come from the box tree of `mesh_intersect` (`near_pairs`), not from every
//! pair, so the time does not grow with the square of the face count.

use crate::box_tree::Bounds;
use crate::mesh_intersect::{CoplanarFaces, ROUNDING, near_pairs, triangles_of};
use crate::{Mesh, Point};

impl Mesh {
    /// The polylines where the mesh's faces cut through each other, each with whether it closes on itself.
    /// With `CoplanarFaces::Polylines`, the outline of each overlap of two faces in one plane comes first.
    /// `tolerance` joins segment ends, decides coplanarity and decides when two corners are one point; it is
    /// raised to rounding, as `intersect_meshes` raises it.
    // CUSTOM MESH OPERATION: mesh-self-intersect
    #[must_use]
    pub fn self_intersections(
        &self,
        tolerance: f64,
        coplanar: CoplanarFaces,
    ) -> Vec<(Vec<Point>, bool)> {
        let largest = self
            .vertices()
            .iter()
            .flatten()
            .fold(1.0_f64, |m, c| m.max(c.abs()));
        let tolerance = tolerance.max(largest * ROUNDING);
        let faces: Vec<[Point; 3]> = triangles_of(self).iter().map(|t| t.corners).collect();
        let boxes: Vec<Bounds> = faces.iter().map(bounds).collect();
        let mut pairs = near_pairs(&boxes, &boxes, tolerance);
        pairs.sort_unstable();
        cut_pairs(&faces, &pairs, tolerance, coplanar)
    }
}

/// What the pairs of faces cut: the outlines of coplanar overlaps (with `Polylines`) first, then the
/// chained cuts. Only pairs `(i, j)` with `i < j` count, so each pair is tested once.
fn cut_pairs(
    faces: &[[Point; 3]],
    pairs: &[(usize, usize)],
    tolerance: f64,
    coplanar: CoplanarFaces,
) -> Vec<(Vec<Point>, bool)> {
    let mut segments = Vec::new();
    let mut outlines = Vec::new();
    for &(i, j) in pairs {
        if i >= j || shared_corners(&faces[i], &faces[j], tolerance) >= 2 {
            continue;
        }
        let (t, u) = (faces[i], faces[j]);
        if flat(t, u, tolerance) {
            if coplanar == CoplanarFaces::Polylines {
                outlines.extend(overlap(t, u, tolerance));
            }
        } else if let Some(cut) = crossing(t, u, tolerance) {
            segments.push(cut);
        } else {
            segments.extend(grazing(t, u, tolerance));
            segments.extend(grazing(u, t, tolerance));
        }
    }
    let mut found: Vec<(Vec<Point>, bool)> = outlines.into_iter().map(|o| (o, true)).collect();
    found.extend(
        chain(segments, tolerance)
            .into_iter()
            .map(|line| close(line, tolerance)),
    );
    found
}

/// The least and the most of each coordinate of a triangle's corners.
fn bounds(t: &[Point; 3]) -> Bounds {
    let low = [0, 1, 2].map(|k| t.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
    let high = [0, 1, 2].map(|k| t.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
    [low, high]
}

/// A chained line with whether it closes. A closed one repeats its first point at its end, which is
/// dropped, as `Curve::polyline` takes a closed polyline.
fn close(mut line: Vec<Point>, tol: f64) -> (Vec<Point>, bool) {
    let closed = line.len() > 3 && near(line[0], line[line.len() - 1], tol);
    if closed {
        line.pop();
    }
    (line, closed)
}

/// How many corners of `t` are the same point as a corner of `u`.
fn shared_corners(t: &[Point; 3], u: &[Point; 3], tol: f64) -> usize {
    t.iter()
        .filter(|p| u.iter().any(|q| near(**p, *q, tol)))
        .count()
}

/// Whether two triangles lie in one plane within the tolerance: the corners of each lie within it of the
/// other's plane. A triangle that only grazes the other's plane is not flat with it.
fn flat(t: [Point; 3], u: [Point; 3], tol: f64) -> bool {
    let (nt, nu) = (normal(t), normal(u));
    let (ct, cu) = (dot(nt, t[0]), dot(nu, u[0]));
    u.iter().all(|p| (dot(nt, *p) - ct).abs() <= tol)
        && t.iter().all(|p| (dot(nu, *p) - cu).abs() <= tol)
}

/// The segment where two triangles cross, or `None` when they miss, touch at one point or lie in one plane.
fn crossing(t: [Point; 3], u: [Point; 3], tol: f64) -> Option<(Point, Point)> {
    if flat(t, u, tol) {
        return None;
    }
    let (nt, nu) = (normal(t), normal(u));
    let (ct, cu) = (dot(nt, t[0]), dot(nu, u[0]));
    let du = u.map(|p| dot(nt, p) - ct);
    let dt = t.map(|p| dot(nu, p) - cu);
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

/// The edges of `u` that lie within the tolerance of `t`'s plane, over `t`, as segments. An edge counts when
/// both its ends are less than the tolerance from the plane: its distance from the plane is linear along it.
fn grazing(t: [Point; 3], u: [Point; 3], tol: f64) -> Vec<(Point, Point)> {
    let n = normal(t);
    let c = dot(n, t[0]);
    [(u[0], u[1]), (u[1], u[2]), (u[2], u[0])]
        .into_iter()
        .filter(|&(a, b)| (dot(n, a) - c).abs() < tol && (dot(n, b) - c).abs() < tol)
        .filter_map(|(a, b)| over_face(t, a, b, tol))
        .collect()
}

/// The part of the segment `a`-`b` over the triangle `tri`, as its ends in order along it; `None` when it is
/// shorter than the tolerance or misses the triangle. Sides are taken as `overlap` takes them.
fn over_face(tri: [Point; 3], a: Point, b: Point, tol: f64) -> Option<(Point, Point)> {
    let n = normal(tri);
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for (p, q) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
        let edge = sub(q, p);
        let (sa, sb) = (
            dot(cross(edge, sub(a, p)), n),
            dot(cross(edge, sub(b, p)), n),
        );
        if sa < 0.0 && sb < 0.0 {
            return None;
        }
        // The side changes linearly along the segment, so it is not negative beyond the point where it crosses.
        if sa < 0.0 {
            lo = lo.max(sa / (sa - sb));
        } else if sb < 0.0 {
            hi = hi.min(sa / (sa - sb));
        }
    }
    let (first, last) = (lerp(a, b, lo), lerp(a, b, hi));
    (hi > lo && !near(first, last, tol)).then_some((first, last))
}

/// The outline of the overlap of two triangles lying in one plane, its points without a repeat of the
/// first; `None` when they overlap in no area.
fn overlap(t: [Point; 3], u: [Point; 3], tol: f64) -> Option<Vec<Point>> {
    let n = normal(t);
    let mut poly = u.to_vec();
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        // The triangle lies on the side of each of its edges where `n` turns the same way as its corners.
        let edge = sub(b, a);
        poly = clip(&poly, |p| dot(cross(edge, sub(p, a)), n));
        if poly.is_empty() {
            return None;
        }
    }
    poly.dedup_by(|p, q| near(*p, *q, tol));
    while poly.len() > 1 && near(poly[0], poly[poly.len() - 1], tol) {
        poly.pop();
    }
    if poly.len() < 3 {
        return None;
    }
    let perimeter: f64 = poly
        .iter()
        .zip(poly.iter().cycle().skip(1))
        .map(|(&p, &q)| distance2(p, q).sqrt())
        .sum();
    // A sliver narrower than the tolerance is no overlap.
    (area(&poly, n) > tol * perimeter / 2.0).then_some(poly)
}

/// The part of a convex polygon where `side` is not negative, as Sutherland and Hodgman clip.
fn clip(poly: &[Point], side: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (&p, &q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if sp * sq < 0.0 {
            out.push(lerp(p, q, sp / (sp - sq)));
        }
    }
    out
}

/// The area of a planar polygon, from the sum of its corners' cross products along `n`.
fn area(poly: &[Point], n: Point) -> f64 {
    let sum = poly
        .iter()
        .zip(poly.iter().cycle().skip(1))
        .fold([0.0; 3], |acc, (&p, &q)| {
            let c = cross(p, q);
            [acc[0] + c[0], acc[1] + c[1], acc[2] + c[2]]
        });
    (dot(sum, n) / 2.0).abs()
}

fn lerp(p: Point, q: Point, s: f64) -> Point {
    [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * s)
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
            add(lerp(p, q, s));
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

/// The unit normal of a triangle, counter-clockwise seen from the side it faces.
fn normal(t: [Point; 3]) -> Point {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let length = dot(n, n).sqrt();
    if length > 0.0 {
        n.map(|c| c / length)
    } else {
        n
    }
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
    use super::{chain, cut_pairs};
    use crate::box_tree::Bounds;
    use crate::mesh_intersect::{CoplanarFaces, near_pairs};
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

    /// The outlines and cuts of a mesh of the given triangles, as `(points, closed)`.
    fn found(tris: &[[Point; 3]], coplanar: CoplanarFaces) -> Vec<(Vec<Point>, bool)> {
        mesh_of(tris).self_intersections(0.001, coplanar)
    }

    /// The cuts of a mesh of the given triangles, without outlines.
    fn cuts(tris: &[[Point; 3]]) -> Vec<Vec<Point>> {
        found(tris, CoplanarFaces::Drop)
            .into_iter()
            .map(|(line, _)| line)
            .collect()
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
        // Rhino 8: one polyline, from (1, 0, 0) to (1, 1, 0).
        let lines = cuts(&[FLAT, CROSSING]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 2);
        assert!(runs_between(&lines[0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]));
    }

    #[test]
    fn triangles_sharing_an_edge_are_not_compared() {
        // Rhino 8: a folded triangle on FLAT's edge from (0, 0, 0) to (4, 0, 0) gave no cut, with the
        // corners welded and with them unwelded.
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
        assert!(
            welded
                .self_intersections(0.001, CoplanarFaces::Polylines)
                .is_empty()
        );
        let folded = [[4.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, -1.0]];
        assert!(cuts(&[FLAT, folded]).is_empty());
    }

    #[test]
    fn coplanar_overlap_is_outlined_only_with_polylines() {
        // FLAT and this triangle overlap in (1, 1, 0), (3, 1, 0), (1, 3, 0): one closed outline.
        let overlap = [[1.0, 1.0, 0.0], [5.0, 1.0, 0.0], [1.0, 5.0, 0.0]];
        assert!(found(&[FLAT, overlap], CoplanarFaces::Drop).is_empty());
        assert!(found(&[FLAT, overlap], CoplanarFaces::Mesh).is_empty());
        let outlines = found(&[FLAT, overlap], CoplanarFaces::Polylines);
        assert_eq!(outlines.len(), 1);
        let (line, closed) = &outlines[0];
        assert!(*closed);
        assert_eq!(line.len(), 3);
        for corner in [[1.0, 1.0, 0.0], [3.0, 1.0, 0.0], [1.0, 3.0, 0.0]] {
            assert!(line.iter().any(|p| same(*p, corner)));
        }
    }

    #[test]
    fn triangles_sharing_one_corner_are_compared() {
        // Rhino 8: one cut, from the shared corner (0, 0, 0) to (2, 2, 0).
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
        let lines = mesh.self_intersections(0.001, CoplanarFaces::Drop);
        assert_eq!(lines.len(), 1);
        assert!(runs_between(&lines[0].0, [0.0, 0.0, 0.0], [2.0, 2.0, 0.0]));
    }

    #[test]
    fn touching_along_part_of_an_edge_gives_the_overlap() {
        // Rhino 8: the overlap (1, 0, 0) to (3, 0, 0) of a triangle's edge with FLAT's gave one cut.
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
    fn a_near_miss_within_the_tolerance_gives_the_edge_over_the_other_face() {
        // Rhino 8, Document (0.001): a base edge 0.0003 above a triangle, over it. The apex, 0.001 above, is
        // left out, and Auto (1e-7) gives nothing.
        let flat = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]];
        let near = [[1.0, -1.0, 0.0003], [1.0, 3.0, 0.0003], [1.0, 1.0, 0.001]];
        let lines = cuts(&[flat, near]);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].len(), 2);
        assert!(runs_between(
            &lines[0],
            [1.0, 0.0, 0.0003],
            [1.0, 1.0, 0.0003]
        ));
        let auto = mesh_of(&[flat, near]).self_intersections(1e-7, CoplanarFaces::Drop);
        assert!(auto.is_empty(), "{auto:?}");
    }

    #[test]
    fn a_closed_cut_is_a_closed_polyline_without_a_repeat() {
        // Rhino 8: a tetrahedron through a sheet gave one closed polyline. Here its corners are the three
        // points, the first not repeated.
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
        let lines = mesh.self_intersections(0.001, CoplanarFaces::Drop);
        assert_eq!(lines.len(), 1);
        let (line, closed) = &lines[0];
        assert!(*closed);
        assert_eq!(line.len(), 3);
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
        let lines = mesh.self_intersections(0.001, CoplanarFaces::Drop);
        assert_eq!(lines.len(), 1);
        let (line, closed) = &lines[0];
        assert!(!*closed);
        assert_eq!(line.len(), 4);
        assert!(runs_between(line, [1.0, 0.0, 0.0], [1.0, 4.0, 0.0]));
        for p in [[1.0, 1.0, 0.0], [1.0, 1.4, 0.0]] {
            assert!(line.iter().any(|q| same(*q, p)));
        }
    }

    #[test]
    fn a_quad_splits_along_its_shorter_diagonal() {
        // Rhino 8 (measured): the quad (0, 0, 0), (2, 0, 0), (2, 2, 1), (0, 2, 0) splits along its shorter
        // diagonal, from (2, 0, 0) to (0, 2, 0), so the cut with the triangle below passes (1, 1, 0).
        let mesh = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 2.0, 1.0],
                [0.0, 2.0, 0.0],
                [1.0, -1.0, -1.0],
                [1.0, 3.0, -1.0],
                [1.0, 1.0, 1.0],
            ],
            &[vec![0, 1, 2, 3], vec![4, 5, 6]],
        )
        .unwrap();
        let lines = mesh.self_intersections(0.001, CoplanarFaces::Drop);
        assert_eq!(lines.len(), 1);
        let line = &lines[0].0;
        assert!(line.iter().any(|p| same(*p, [1.0, 1.0, 0.0])), "{line:?}");
    }

    #[test]
    fn an_ngon_is_cut_in_its_own_triangles() {
        // A pentagon with a triangle through it: one polyline, lying in the plane x = 1.
        let mut points = vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, 1.0, 1.0],
            [2.0, 2.0, 0.0],
            [0.0, 2.0, -1.0],
        ];
        points.extend([[1.0, -1.0, -1.0], [1.0, 3.0, -1.0], [1.0, 1.0, 1.0]]);
        let mesh = Mesh::new(points, &[vec![0, 1, 2, 3, 4], vec![5, 6, 7]]).unwrap();
        let lines = mesh.self_intersections(0.001, CoplanarFaces::Drop);
        assert_eq!(lines.len(), 1);
        let (line, closed) = &lines[0];
        assert!(!*closed && line.len() >= 2);
        assert!(line.iter().all(|p| (p[0] - 1.0).abs() < 1e-9), "{line:?}");
    }

    #[test]
    fn the_box_tree_finds_the_cuts_that_every_pair_does() {
        // 300 small triangles in a 10-unit box, from a fixed sequence: the pairs the box tree gives
        // and every pair give the same outlines and cuts, in the same order.
        let mut seed = 7_u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        let mut faces: Vec<[Point; 3]> = Vec::new();
        for _ in 0..300 {
            let c = [next() * 10.0, next() * 10.0, next() * 10.0];
            let mut t = [[0.0; 3]; 3];
            for corner in &mut t {
                for (x, base) in corner.iter_mut().zip(c) {
                    *x = base + (next() - 0.5) * 2.0;
                }
            }
            faces.push(t);
        }
        let boxes: Vec<Bounds> = faces.iter().map(super::bounds).collect();
        let mut tree = near_pairs(&boxes, &boxes, 0.001);
        tree.sort_unstable();
        let all: Vec<(usize, usize)> = (0..faces.len())
            .flat_map(|i| (i + 1..faces.len()).map(move |j| (i, j)))
            .collect();
        for coplanar in [CoplanarFaces::Drop, CoplanarFaces::Polylines] {
            assert_eq!(
                cut_pairs(&faces, &tree, 0.001, coplanar),
                cut_pairs(&faces, &all, 0.001, coplanar)
            );
        }
        assert!(!cut_pairs(&faces, &all, 0.001, CoplanarFaces::Drop).is_empty());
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
