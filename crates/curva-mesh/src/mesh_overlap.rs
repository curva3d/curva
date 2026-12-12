//! Faces of two meshes that lie in one plane, for `MeshIntersect` (`mesh_intersect.rs`): where
//! each pair of triangles overlaps, the outline of all those overlaps together
//! (`CoplanarFaces=Polylines`), and a mesh of them (`CoplanarFaces=Mesh`). The overlaps lie on the
//! first mesh's triangles, as Rhino's outlines lay on the first mesh when the meshes stood a
//! little apart.

use crate::mesh_intersect::{Tri, through};
use crate::mesh_intersect_join::{Points, split_at_points, tidy};
use crate::triangulate::newell_normal;
use crate::{Mesh, Point};
use curva_kernel::{cross, dot, gap, sub};
use std::collections::HashMap;

/// Where triangle `b`, laid flat on `a`'s plane, overlaps `a`: a polygon on `a`'s plane turning as
/// `a` does, or nothing when the overlap is no wider than the tolerance.
pub(crate) fn overlap(a: &Tri, b: &Tri, tolerance: f64) -> Option<Vec<Point>> {
    let mut polygon: Vec<Point> = b
        .corners
        .iter()
        .map(|&p| {
            let h = a.height(p);
            [0, 1, 2].map(|k| p[k] - a.normal[k] * h)
        })
        .collect();
    for k in 0..3 {
        let (p, q) = (a.corners[k], a.corners[(k + 1) % 3]);
        let inward = cross(a.normal, sub(q, p));
        polygon = clipped(&polygon, |x| dot(inward, sub(x, p)));
        if polygon.len() < 3 {
            return None;
        }
    }
    let turn = newell_normal(&polygon);
    if dot(turn, a.normal) < 0.0 {
        polygon.reverse();
    }
    let longest = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(&p, &q)| gap(p, q))
        .fold(0.0, f64::max);
    // Twice the area over the longest side is how wide the polygon is across that side.
    (dot(turn, turn).sqrt() > tolerance * longest).then_some(polygon)
}

/// The part of a convex polygon where `side` is not below zero.
fn clipped(polygon: &[Point], side: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (&p, &q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            kept.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            kept.push(through(p, q, sp, sq));
        }
    }
    kept
}

/// The sides of each polygon, by the numbers of their ends, each polygon's in turn.
fn sides_of(rings: &[Vec<u32>]) -> Vec<[u32; 2]> {
    let mut sides = Vec::new();
    for ring in rings {
        sides.extend(
            ring.iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(&a, &b)| [a, b]),
        );
    }
    sides
}

/// The outline of the overlaps together: the parts of their sides, cut where another overlap's
/// corner lies on them, that one overlap has and no other.
pub(crate) fn outline(cells: &[Vec<Point>], points: &mut Points) -> Vec<[u32; 2]> {
    let rings: Vec<Vec<u32>> = cells
        .iter()
        .map(|cell| cell.iter().map(|&p| points.id(p)).collect())
        .collect();
    let mut count: HashMap<[u32; 2], usize> = HashMap::new();
    for (_, mut part) in split_at_points(&sides_of(&rings), points) {
        part.sort_unstable();
        if part[0] != part[1] {
            *count.entry(part).or_default() += 1;
        }
    }
    tidy(
        count
            .into_iter()
            .filter(|&(_, n)| n % 2 == 1)
            .map(|(part, _)| part)
            .collect(),
    )
}

/// The overlaps as one mesh: corners within the tolerance joined, and each side given the
/// corners of other overlaps that lie on it, so neighbouring overlaps share their edges.
pub(crate) fn overlap_mesh(cells: &[Vec<Point>], tolerance: f64) -> Option<Mesh> {
    let mut points = Points::new(tolerance);
    let rings: Vec<Vec<u32>> = cells
        .iter()
        .map(|cell| cell.iter().map(|&p| points.id(p)).collect())
        .collect();
    let owners: Vec<usize> = rings
        .iter()
        .enumerate()
        .flat_map(|(r, ring)| std::iter::repeat_n(r, ring.len()))
        .collect();
    let mut faces: Vec<Vec<u32>> = vec![Vec::new(); rings.len()];
    for (side, [from, _]) in split_at_points(&sides_of(&rings), &points) {
        faces[owners[side]].push(from);
    }
    for face in &mut faces {
        face.dedup();
        while face.len() > 1 && face.first() == face.last() {
            face.pop();
        }
    }
    faces.retain(|f| f.len() >= 3 && (1..f.len()).all(|i| !f[..i].contains(&f[i])));
    if faces.is_empty() {
        return None;
    }
    let mesh = Mesh::new(points.at, &faces).ok()?;
    Some(mesh.without_unused_vertices().0.with_rebuilt_normals())
}
