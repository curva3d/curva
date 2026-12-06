//! Rhino 8's `MeshIntersect`, as measured on 6 and 7 December 2026 (#847): polylines where meshes
//! cross. Each pair of meshes is crossed, in the order given, and never a mesh with itself (Rhino
//! has `MeshSelfIntersect` for that). Faces are split into triangles as Curva draws them, quads
//! along their shorter diagonal, which is how Rhino split them. Each point of a polyline is where
//! an edge of one mesh's triangles goes through the other mesh, so points in a straight row stay,
//! as in Rhino, and where a third mesh crosses a polyline, the polyline has a point there too.
//!
//! Faces of two meshes that lie in one plane, within the tolerance, are left out, outlined, or made
//! into a mesh of where they overlap (`CoplanarFaces`, in `mesh_overlap.rs`). Points nearer each
//! other than the tolerance are one point (`mesh_intersect_join.rs`).
//!
//! Where Curva differs: Rhino's polylines start and run in no order found; Curva's closed ones
//! start at their point furthest along x, then y, then z, and go on to the lesser of its two
//! neighbours, and open ones run from their end further along, which is what most measurements
//! showed. Where three meshes meet, Rhino 8 sends two of its polylines round through a point on
//! neither mesh; Curva's stay on the meshes. Where two meshes lie exactly in one plane, Rhino 8
//! also gives the edges both have there, and with `CoplanarFaces=Mesh` it made no mesh at all.

use crate::box_tree::{Bounds, BoxTree};
use crate::mesh_intersect_join::{Points, chained, split_at_points, tidy};
use crate::mesh_overlap::{outline, overlap, overlap_mesh};
use crate::{Mesh, Point};
use curva_kernel::{cross, dot, sub};

/// How small a distance, against the largest coordinate, is still only rounding: the least
/// tolerance used, so that `Tolerance=Zero` still joins points that only rounding sets apart.
pub(crate) const ROUNDING: f64 = 1e-12;

/// What becomes of faces of two meshes that lie in one plane: Rhino's `CoplanarFaces`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoplanarFaces {
    /// Left out.
    Drop,
    /// Made into a mesh of where they overlap, as Rhino's help says (Rhino 8 made none).
    Mesh,
    /// Outlined: the border of where they overlap, as closed polylines. Rhino's first choice.
    #[default]
    Polylines,
}

/// What [`intersect_meshes`] finds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshIntersections {
    /// The polylines, each with whether it closes on itself, pair of meshes by pair: for each
    /// pair, the outlines of faces overlapping in one plane first, then where the meshes cross.
    pub curves: Vec<(Vec<Point>, bool)>,
    /// With [`CoplanarFaces::Mesh`], a mesh of where faces overlap in one plane, for each pair of
    /// meshes that has some, on the first mesh's faces.
    pub overlaps: Vec<Mesh>,
}

/// One triangle of a mesh, with its plane and its box.
pub(crate) struct Tri {
    /// Its corners, counter-clockwise seen from the side it faces.
    pub(crate) corners: [Point; 3],
    /// Its plane's normal, of length 1.
    pub(crate) normal: Point,
    /// How far its plane is from the origin, along the normal.
    offset: f64,
    /// Its box.
    pub(crate) bounds: Bounds,
}

impl Tri {
    /// The triangle with these corners, or nothing when it has no area to speak of.
    pub(crate) fn new(corners: [Point; 3]) -> Option<Self> {
        let [a, b, c] = corners;
        let normal = cross(sub(b, a), sub(c, a));
        let twice_area = dot(normal, normal).sqrt();
        let longest = [gap2(a, b), gap2(b, c), gap2(c, a)]
            .into_iter()
            .fold(0.0, f64::max);
        if twice_area <= longest * 1e-14 {
            return None;
        }
        let normal = normal.map(|v| v / twice_area);
        let middle = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
        Some(Self {
            corners,
            normal,
            offset: dot(normal, middle),
            bounds: bounds_of(&corners),
        })
    }

    /// How far a point stands off the triangle's plane, along its normal.
    pub(crate) fn height(&self, p: Point) -> f64 {
        dot(self.normal, p) - self.offset
    }

    /// Whether a point in the triangle's plane lies inside it, or within `tolerance` of it.
    fn holds(&self, x: Point, tolerance: f64) -> bool {
        (0..3).all(|k| {
            let (p, q) = (self.corners[k], self.corners[(k + 1) % 3]);
            let edge = sub(q, p);
            dot(cross(self.normal, edge), sub(x, p)) >= -tolerance * dot(edge, edge).sqrt()
        })
    }
}

/// The square of the distance between two points.
fn gap2(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    dot(d, d)
}

/// The box of some points.
fn bounds_of(points: &[Point]) -> Bounds {
    let low = points
        .iter()
        .fold([f64::INFINITY; 3], |m, p| [0, 1, 2].map(|k| m[k].min(p[k])));
    let high = points.iter().fold([f64::NEG_INFINITY; 3], |m, p| {
        [0, 1, 2].map(|k| m[k].max(p[k]))
    });
    [low, high]
}

/// A mesh's faces as triangles, split as Curva draws them, without triangles of no area.
pub(crate) fn triangles_of(mesh: &Mesh) -> Vec<Tri> {
    let at = |v: u32| mesh.vertices()[v as usize];
    let triangles = mesh.triangles().triangles;
    triangles
        .iter()
        .filter_map(|t| Tri::new(t.map(at)))
        .collect()
}

/// The pairs of boxes, the first from `first` and the second from `second`, that come within
/// `tolerance` of each other, in order. A tree of the second boxes keeps this quick on meshes of
/// any size.
pub(crate) fn near_pairs(
    first: &[Bounds],
    second: &[Bounds],
    tolerance: f64,
) -> Vec<(usize, usize)> {
    let tree = BoxTree::new(second);
    let mut pairs = Vec::new();
    for (i, b) in first.iter().enumerate() {
        pairs.extend(tree.near(b, tolerance).into_iter().map(|j| (i, j)));
    }
    pairs
}

/// How two triangles meet.
pub(crate) enum Meeting {
    /// Not at all, or at one point only.
    Apart,
    /// Along a piece of line, between these two points.
    Along(Point, Point),
    /// In one plane, within the tolerance.
    Flat,
}

/// How triangles `a` and `b` meet. The piece they share runs between two of the points where an
/// edge of one goes through the other's plane, or a corner of one lies in it.
pub(crate) fn meeting(a: &Tri, b: &Tri, tolerance: f64) -> Meeting {
    let heights_a = a.corners.map(|p| b.height(p));
    let heights_b = b.corners.map(|p| a.height(p));
    let sides_a = heights_a.map(|h| side(h, tolerance));
    let sides_b = heights_b.map(|h| side(h, tolerance));
    if one_side(sides_a) || one_side(sides_b) {
        return Meeting::Apart;
    }
    if sides_a == [0; 3] || sides_b == [0; 3] {
        return Meeting::Flat;
    }
    let line = cross(a.normal, b.normal);
    let (Some((a0, a1)), Some((b0, b1))) = (
        span(a, heights_a, sides_a, line),
        span(b, heights_b, sides_b, line),
    ) else {
        return Meeting::Apart;
    };
    let along = |p: Point| dot(line, p);
    let start = if along(a0) >= along(b0) { a0 } else { b0 };
    let end = if along(a1) <= along(b1) { a1 } else { b1 };
    // `line` is as long as the sine of the angle between the planes.
    if along(end) - along(start) <= tolerance * dot(line, line).sqrt() {
        return Meeting::Apart;
    }
    Meeting::Along(start, end)
}

/// Which side of a plane a height puts a point: 0 within the tolerance.
fn side(height: f64, tolerance: f64) -> i8 {
    if height > tolerance {
        1
    } else if height < -tolerance {
        -1
    } else {
        0
    }
}

/// Whether all three corners lie off the plane on one side.
fn one_side(sides: [i8; 3]) -> bool {
    sides.iter().all(|&s| s > 0) || sides.iter().all(|&s| s < 0)
}

/// Where a triangle meets the other's plane, by its two ends in order along `line`: corners in
/// the plane and points where edges go through it. Nothing when it does not reach the plane.
fn span(t: &Tri, heights: [f64; 3], sides: [i8; 3], line: Point) -> Option<(Point, Point)> {
    let mut found = Vec::with_capacity(2);
    for (&corner, &s) in t.corners.iter().zip(&sides) {
        if s == 0 {
            found.push(corner);
        }
    }
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        if sides[i] * sides[j] < 0 {
            found.push(through(t.corners[i], t.corners[j], heights[i], heights[j]));
        }
    }
    let (&first, &last) = (found.first()?, found.last()?);
    Some(if dot(line, first) <= dot(line, last) {
        (first, last)
    } else {
        (last, first)
    })
}

/// Where the edge from `p` to `q`, standing `hp` and `hq` off a plane on its two sides, goes
/// through it. Worked out from the edge's lesser end, so every triangle with that edge gets the
/// very same point.
pub(crate) fn through(p: Point, q: Point, hp: f64, hq: f64) -> Point {
    let (p, q, hp, hq) = if lesser(q, p) {
        (q, p, hq, hp)
    } else {
        (p, q, hp, hq)
    };
    let t = hp / (hp - hq);
    [0, 1, 2].map(|k| p[k] + t * (q[k] - p[k]))
}

/// Whether `a` comes before `b` by x, then y, then z.
pub(crate) fn lesser(a: Point, b: Point) -> bool {
    a.iter()
        .zip(&b)
        .find(|(x, y)| x != y)
        .is_some_and(|(x, y)| x < y)
}

/// The pieces of polyline found, by the numbers of their ends, each with its pair of meshes and
/// whether it outlines faces overlapping in one plane.
#[derive(Default)]
struct Pieces {
    ends: Vec<[u32; 2]>,
    owners: Vec<(usize, bool)>,
    /// The two meshes of each pair, by their places in the list.
    pairs: Vec<[usize; 2]>,
}

impl Pieces {
    /// Crosses the meshes at `pair`, keeping the pieces where they cross; returns where their
    /// faces overlap in one plane, unless such faces are left out.
    fn cross(
        &mut self,
        triangles: &[Vec<Tri>],
        pair: [usize; 2],
        coplanar: CoplanarFaces,
        tolerance: f64,
        points: &mut Points,
    ) -> Vec<Vec<Point>> {
        let (first, second) = (&triangles[pair[0]], &triangles[pair[1]]);
        let boxes = |t: &[Tri]| t.iter().map(|t| t.bounds).collect::<Vec<_>>();
        let mut cells = Vec::new();
        for (i, j) in near_pairs(&boxes(first), &boxes(second), tolerance) {
            match meeting(&first[i], &second[j], tolerance) {
                Meeting::Along(p, q) => {
                    self.ends.push([points.id(p), points.id(q)]);
                    self.owners.push((self.pairs.len(), false));
                }
                Meeting::Flat if coplanar != CoplanarFaces::Drop => {
                    cells.extend(overlap(&first[i], &second[j], tolerance));
                }
                Meeting::Flat | Meeting::Apart => {}
            }
        }
        self.pairs.push(pair);
        cells
    }

    /// Keeps the sides of an outline, for the pair crossed last.
    fn outlining(&mut self, sides: Vec<[u32; 2]>) {
        let pair = self.pairs.len() - 1;
        self.owners.extend(sides.iter().map(|_| (pair, true)));
        self.ends.extend(sides);
    }

    /// Where a piece goes through a mesh other than its own two, between its ends: Rhino puts a
    /// point there on the polylines of all three pairs.
    fn through_third_meshes(
        &self,
        triangles: &[Vec<Tri>],
        points: &Points,
        tolerance: f64,
    ) -> Vec<Point> {
        let ends = |k: usize| self.ends[k].map(|id| points.at[id as usize]);
        let mut found = Vec::new();
        for (third, tris) in triangles.iter().enumerate() {
            let others: Vec<usize> = (0..self.ends.len())
                .filter(|&k| !self.pairs[self.owners[k].0].contains(&third))
                .collect();
            let pieces: Vec<Bounds> = others.iter().map(|&k| bounds_of(&ends(k))).collect();
            let faces: Vec<Bounds> = tris.iter().map(|t| t.bounds).collect();
            for (i, j) in near_pairs(&pieces, &faces, tolerance) {
                let [p, q] = ends(others[i]);
                let t = &tris[j];
                let (hp, hq) = (t.height(p), t.height(q));
                if side(hp, tolerance) * side(hq, tolerance) < 0 {
                    let x = through(p, q, hp, hq);
                    if t.holds(x, tolerance) {
                        found.push(x);
                    }
                }
            }
        }
        found
    }

    /// The pieces cut where any point found lies on them, and joined into polylines pair by
    /// pair: outlines first, then crossings, a crossing along an outline drawn once, in it.
    fn joined(&self, points: &Points) -> Vec<(Vec<Point>, bool)> {
        let mut outlines = vec![Vec::new(); self.pairs.len()];
        let mut crossings = vec![Vec::new(); self.pairs.len()];
        for (source, part) in split_at_points(&self.ends, points) {
            match self.owners[source] {
                (pair, true) => outlines[pair].push(part),
                (pair, false) => crossings[pair].push(part),
            }
        }
        let mut curves = Vec::new();
        for (outline, crossing) in outlines.into_iter().zip(crossings) {
            let outline = tidy(outline);
            let mut crossing = tidy(crossing);
            crossing.retain(|part| outline.binary_search(part).is_err());
            curves.extend(chained(&outline, points));
            curves.extend(chained(&crossing, points));
        }
        curves
    }
}

// CUSTOM MESH OPERATION: mesh-intersect
/// Rhino's `MeshIntersect`: the polylines where the meshes cross, each pair of meshes in the order
/// given, and with [`CoplanarFaces::Mesh`] meshes of where faces overlap in one plane. Faces within
/// `tolerance` of one plane count as lying in it, and points nearer than it are one point.
#[must_use]
pub fn intersect_meshes(
    meshes: &[Mesh],
    tolerance: f64,
    coplanar: CoplanarFaces,
) -> MeshIntersections {
    let largest = meshes
        .iter()
        .flat_map(Mesh::vertices)
        .flatten()
        .fold(1.0_f64, |m, c| m.max(c.abs()));
    let tolerance = tolerance.max(largest * ROUNDING);
    let triangles: Vec<Vec<Tri>> = meshes.iter().map(triangles_of).collect();
    let mut points = Points::new(tolerance);
    let mut pieces = Pieces::default();
    let mut overlaps = Vec::new();
    for a in 0..triangles.len() {
        for b in a + 1..triangles.len() {
            let cells = pieces.cross(&triangles, [a, b], coplanar, tolerance, &mut points);
            match coplanar {
                CoplanarFaces::Polylines => pieces.outlining(outline(&cells, &mut points)),
                CoplanarFaces::Mesh => overlaps.extend(overlap_mesh(&cells, tolerance)),
                CoplanarFaces::Drop => {}
            }
        }
    }
    for x in pieces.through_third_meshes(&triangles, &points, tolerance) {
        points.id(x);
    }
    MeshIntersections {
        curves: pieces.joined(&points),
        overlaps,
    }
}

#[cfg(test)]
#[path = "mesh_intersect_tests.rs"]
mod tests;
