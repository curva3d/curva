//! Where cutters cut each triangle of a mesh, for `MeshSplit` (`mesh_split.rs`).
//!
//! A cutter's triangle crossing a mesh triangle cuts it where `MeshIntersect` finds them crossing,
//! from the end the line `cutter normal × mesh normal` starts at, the way Rhino 8 numbered the new
//! points. A cutter's faces lying in a mesh triangle's plane cut it along the outline of where they
//! overlap, and along the edges the two triangles both have there: so two sheets lying one on the
//! other cut each other along their shared diagonal (C1 in the 7 December measurements), while a
//! box standing on a sheet cuts it only round its foot (L) and a box touching a box's side only
//! round where they touch (K). Rhino 8 did this whichever `CoplanarFaces` was chosen.

use crate::Point;
use crate::box_tree::Bounds;
use crate::mesh_intersect::{Meeting, Tri, meeting, near_pairs};
use crate::mesh_intersect_join::{Points, split_at_points};
use crate::mesh_overlap::overlap;
use curva_kernel::gap;
use std::collections::{HashMap, HashSet};

/// Where a mesh's triangles are cut.
pub(crate) struct Cuts {
    /// Every point of a cut, those nearer each other than the tolerance taken as one.
    pub(crate) points: Points,
    /// For each triangle, the pieces of cut on it, by the numbers of their ends, each running the
    /// way it was found and cut where a point of another cut lies on it.
    pub(crate) parts: Vec<Vec<[u32; 2]>>,
    /// Every piece of cut, lesser number first.
    pub(crate) sides: HashSet<[u32; 2]>,
}

/// The two numbers, lesser first.
pub(crate) fn sorted([a, b]: [u32; 2]) -> [u32; 2] {
    if a <= b { [a, b] } else { [b, a] }
}

/// Where the cutters' triangles (each with the number of its cutter) cut the mesh's triangles
/// (`None` for those of no area).
pub(crate) fn find_cuts(
    triangles: &[Option<Tri>],
    blades: &[(Tri, usize)],
    cutter_count: usize,
    tolerance: f64,
) -> Cuts {
    let mut points = Points::new(tolerance);
    let mut found: Vec<Vec<[u32; 2]>> = vec![Vec::new(); triangles.len()];
    let mut cells: Vec<Vec<(usize, Vec<Point>)>> = vec![Vec::new(); cutter_count];
    let real: Vec<usize> = (0..triangles.len())
        .filter(|&i| triangles[i].is_some())
        .collect();
    let boxes: Vec<Bounds> = real
        .iter()
        .filter_map(|&i| triangles[i].as_ref().map(|t| t.bounds))
        .collect();
    let blade_boxes: Vec<Bounds> = blades.iter().map(|(t, _)| t.bounds).collect();
    for (k, j) in near_pairs(&boxes, &blade_boxes, tolerance) {
        let i = real[k];
        let Some(t) = &triangles[i] else { continue };
        let (blade, cutter) = &blades[j];
        match meeting(blade, t, tolerance) {
            Meeting::Along(p, q) => found[i].push([points.id(p), points.id(q)]),
            Meeting::Flat => {
                if let Some(cell) = overlap(t, blade, tolerance) {
                    found[i].extend(shared_edges(t, blade, tolerance, &mut points));
                    cells[*cutter].push((i, cell));
                }
            }
            Meeting::Apart => {}
        }
    }
    let rings: Vec<Vec<(usize, Vec<u32>)>> = cells
        .iter()
        .map(|cells| {
            cells
                .iter()
                .map(|(i, cell)| (*i, cell.iter().map(|&p| points.id(p)).collect()))
                .collect()
        })
        .collect();
    for rings in &rings {
        outline_into(rings, &points, &mut found);
    }
    let (parts, sides) = split_all(&found, &points);
    Cuts {
        points,
        parts,
        sides,
    }
}

/// The edges of `t` that `blade` has too, ends within the tolerance, as `t` runs round them.
fn shared_edges(t: &Tri, blade: &Tri, tolerance: f64, points: &mut Points) -> Vec<[u32; 2]> {
    let near = |a: Point, b: Point| gap(a, b) <= tolerance;
    let mut shared = Vec::new();
    for k in 0..3 {
        let (p, q) = (t.corners[k], t.corners[(k + 1) % 3]);
        let both = (0..3).any(|m| {
            let (r, s) = (blade.corners[m], blade.corners[(m + 1) % 3]);
            (near(p, r) && near(q, s)) || (near(p, s) && near(q, r))
        });
        if both {
            shared.push([points.id(p), points.id(q)]);
        }
    }
    shared
}

/// Adds to each triangle the sides of the outline of where one cutter's faces overlap the mesh in
/// one plane: the parts of the overlaps' sides, cut where a point lies on them, that an odd number
/// of overlaps have, each running round its overlap as the triangle does.
fn outline_into(rings: &[(usize, Vec<u32>)], points: &Points, found: &mut [Vec<[u32; 2]>]) {
    let mut sides = Vec::new();
    let mut owners = Vec::new();
    for (owner, ring) in rings {
        for (k, &a) in ring.iter().enumerate() {
            sides.push([a, ring[(k + 1) % ring.len()]]);
            owners.push(*owner);
        }
    }
    let parts = split_at_points(&sides, points);
    let mut count: HashMap<[u32; 2], usize> = HashMap::new();
    for (_, part) in &parts {
        if part[0] != part[1] {
            *count.entry(sorted(*part)).or_default() += 1;
        }
    }
    for (source, part) in parts {
        if part[0] != part[1] && count[&sorted(part)] % 2 == 1 {
            found[owners[source]].push(part);
        }
    }
}

/// Each triangle's pieces of cut, cut where any point lies on them, without pieces from a point to
/// itself or repeats; and every piece, lesser number first.
fn split_all(found: &[Vec<[u32; 2]>], points: &Points) -> (Vec<Vec<[u32; 2]>>, HashSet<[u32; 2]>) {
    let mut all = Vec::new();
    let mut owners = Vec::new();
    for (i, pieces) in found.iter().enumerate() {
        all.extend_from_slice(pieces);
        owners.extend(std::iter::repeat_n(i, pieces.len()));
    }
    let mut parts = vec![Vec::new(); found.len()];
    let mut seen: Vec<HashSet<[u32; 2]>> = vec![HashSet::new(); found.len()];
    let mut sides = HashSet::new();
    for (source, part) in split_at_points(&all, points) {
        if part[0] == part[1] {
            continue;
        }
        let i = owners[source];
        if seen[i].insert(sorted(part)) {
            parts[i].push(part);
        }
        sides.insert(sorted(part));
    }
    (parts, sides)
}
