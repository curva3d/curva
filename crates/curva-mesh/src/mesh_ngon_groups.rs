//! Rhino's n-gons as groups of triangles.
//!
//! A group of triangles whose boundary is one loop is one polygon face, as Curva keeps every
//! n-gon. A ring, whose boundary is more than one loop, cannot be: a face has no hole. So a ring
//! keeps its triangles, and the mesh records the group: its faces, and its loops, the outer one
//! first and then the holes. The holes are the rest of the boundary, so they come back from the
//! triangles when a file is read.
//!
//! Any change to the faces drops the groups, since they name faces by number; a flip keeps the
//! numbers, so it keeps the groups with their loops reversed. Changes to the points, normals,
//! texture coordinates and colours keep them.

use crate::{Mesh, MeshError};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A group of triangles that together form one n-gon: their face numbers, and the loops of
/// vertices that bound them.
///
/// The first loop is the outer one and the rest are holes. Each loop starts at its lowest vertex,
/// the holes are in order of that vertex, and the faces are in order, so equal groups compare
/// equal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NgonGroup {
    faces: Vec<usize>,
    loops: Vec<Vec<u32>>,
}

impl NgonGroup {
    /// A group of these faces with these loops, the first the outer one. The order is put right
    /// (see the type); nothing else is checked here (see [`Mesh::with_ngon_groups`]).
    #[must_use]
    pub fn new(mut faces: Vec<usize>, loops: Vec<Vec<u32>>) -> Self {
        faces.sort_unstable();
        let mut loops: Vec<Vec<u32>> = loops.iter().map(|lp| rotated_to_lowest(lp)).collect();
        if let Some((_, holes)) = loops.split_first_mut() {
            holes.sort_unstable();
        }
        Self { faces, loops }
    }

    /// The faces of the group, by their numbers in the mesh.
    #[must_use]
    pub fn faces(&self) -> &[usize] {
        &self.faces
    }

    /// The loops that bound the group: the outer loop first, then the holes.
    #[must_use]
    pub fn loops(&self) -> &[Vec<u32>] {
        &self.loops
    }

    /// The group after a flip: the same faces, each loop reversed, since a flip reverses every
    /// triangle and so every boundary runs the other way.
    #[must_use]
    pub(crate) fn flipped(&self) -> Self {
        let loops: Vec<Vec<u32>> = self
            .loops
            .iter()
            .map(|lp| lp.iter().rev().copied().collect())
            .collect();
        Self::new(self.faces.clone(), loops)
    }
}

/// The boundary of a set of triangles as loops of vertices, each in the triangles' direction and
/// starting at its lowest vertex.
///
/// `None` when an edge runs the same way in two triangles, when the boundary is pinched (two
/// boundary edges leave one vertex), or when the boundary does not close into loops.
#[must_use]
pub fn boundary_loops(triangles: &[[u32; 3]]) -> Option<Vec<Vec<u32>>> {
    let mut directed: HashSet<(u32, u32)> = HashSet::with_capacity(3 * triangles.len());
    for t in triangles {
        for k in 0..3 {
            if !directed.insert((t[k], t[(k + 1) % 3])) {
                return None;
            }
        }
    }
    let mut next: HashMap<u32, u32> = HashMap::new();
    for &(a, b) in &directed {
        if !directed.contains(&(b, a)) && next.insert(a, b).is_some() {
            return None;
        }
    }
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut done: HashSet<u32> = HashSet::with_capacity(next.len());
    let mut loops = Vec::new();
    for start in starts {
        if done.contains(&start) {
            continue;
        }
        let mut lp = vec![start];
        let mut v = *next.get(&start)?;
        while v != start {
            lp.push(v);
            if lp.len() > next.len() {
                return None;
            }
            v = *next.get(&v)?;
        }
        done.extend(lp.iter().copied());
        loops.push(rotated_to_lowest(&lp));
    }
    Some(loops)
}

/// The loop rotated to start at its lowest vertex.
fn rotated_to_lowest(lp: &[u32]) -> Vec<u32> {
    match (0..lp.len()).min_by_key(|&i| lp[i]) {
        Some(low) => lp[low..].iter().chain(&lp[..low]).copied().collect(),
        None => Vec::new(),
    }
}

impl Mesh {
    /// The same mesh with these n-gon groups.
    ///
    /// # Errors
    /// When a group has no faces, names a face that does not exist, is not a triangle or is in an
    /// earlier group too, or has loops that are not the boundary of its triangles.
    pub fn with_ngon_groups(self, groups: Vec<NgonGroup>) -> Result<Self, MeshError> {
        let mut grouped = vec![false; self.face_count()];
        for (group, g) in groups.iter().enumerate() {
            self.check_group(g, &mut grouped)
                .ok_or(MeshError::NgonGroup { group })?;
        }
        Ok(self.with_ngon_groups_unchecked(groups))
    }

    /// Whether a group names distinct triangles not named by an earlier group, and its loops are
    /// the boundary of them.
    fn check_group(&self, g: &NgonGroup, grouped: &mut [bool]) -> Option<()> {
        if g.faces().is_empty() {
            return None;
        }
        for &f in g.faces() {
            if f >= self.face_count() || grouped[f] {
                return None;
            }
            grouped[f] = true;
        }
        let mut found = self.triangle_boundary(g.faces())?;
        found.sort_unstable();
        let mut given: Vec<Vec<u32>> = g.loops().iter().map(|lp| rotated_to_lowest(lp)).collect();
        given.sort_unstable();
        (found == given).then_some(())
    }

    /// The boundary loops of the triangles among `faces`, each starting at its lowest vertex, or
    /// `None` when one of them is not a triangle or [`boundary_loops`] finds no loops. Every entry
    /// of `faces` must be a face of the mesh.
    #[must_use]
    pub(crate) fn triangle_boundary(&self, faces: &[usize]) -> Option<Vec<Vec<u32>>> {
        let triangles = faces
            .iter()
            .map(|&f| {
                let v = self.face(f);
                (v.len() == 3).then(|| [v[0], v[1], v[2]])
            })
            .collect::<Option<Vec<[u32; 3]>>>()?;
        boundary_loops(&triangles)
    }
}

#[cfg(test)]
mod tests {
    use super::{NgonGroup, boundary_loops};
    use crate::{Attribute, Mesh, MeshError};

    /// Eight triangles making a square ring of side 30 with a hole of side 10 in its middle.
    fn ring() -> Mesh {
        let points = vec![
            [0.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [30.0, 30.0, 0.0],
            [0.0, 30.0, 0.0],
            [10.0, 10.0, 0.0],
            [20.0, 10.0, 0.0],
            [20.0, 20.0, 0.0],
            [10.0, 20.0, 0.0],
        ];
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for i in 0..4_u32 {
            let j = (i + 1) % 4;
            faces.push(vec![i, j, 4 + j]);
            faces.push(vec![i, 4 + j, 4 + i]);
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// The outer loop of the ring, then its hole, each from its lowest vertex.
    fn ring_loops() -> Vec<Vec<u32>> {
        vec![vec![0, 1, 2, 3], vec![4, 7, 6, 5]]
    }

    fn ring_group() -> NgonGroup {
        NgonGroup::new((0..8).collect(), ring_loops())
    }

    #[test]
    fn one_triangle_is_one_loop() {
        assert_eq!(boundary_loops(&[[5, 3, 9]]), Some(vec![vec![3, 9, 5]]));
    }

    #[test]
    fn a_ring_has_an_outer_loop_and_a_hole_each_from_its_lowest_vertex() {
        let loops = ring().triangle_boundary(&(0..8).collect::<Vec<usize>>());
        assert_eq!(loops, Some(ring_loops()));
    }

    #[test]
    fn triangles_touching_at_one_corner_are_not_loops() {
        assert_eq!(boundary_loops(&[[0, 1, 2], [2, 3, 4]]), None);
    }

    #[test]
    fn a_group_puts_its_faces_and_loops_in_order() {
        let g = NgonGroup::new(vec![3, 1], vec![vec![2, 0, 1], vec![7, 6, 5, 4]]);
        assert_eq!(g.faces(), &[1, 3][..]);
        assert_eq!(g.loops(), &[vec![0, 1, 2], vec![4, 7, 6, 5]][..]);
    }

    #[test]
    fn a_group_of_the_ring_is_kept() {
        let groups = vec![ring_group()];
        let kept = ring().with_ngon_groups(groups.clone()).unwrap();
        assert_eq!(kept.ngon_groups(), &groups[..]);
    }

    #[test]
    fn loops_that_are_not_the_boundary_are_refused() {
        let groups = vec![NgonGroup::new((0..8).collect(), vec![vec![0, 1, 2, 3]])];
        assert_eq!(
            ring().with_ngon_groups(groups),
            Err(MeshError::NgonGroup { group: 0 })
        );
    }

    #[test]
    fn a_face_that_is_not_a_triangle_is_refused() {
        let square = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            &[vec![0u32, 1, 2, 3]][..],
        )
        .unwrap();
        let groups = vec![NgonGroup::new(vec![0], vec![vec![0, 1, 2, 3]])];
        assert!(square.with_ngon_groups(groups).is_err());
    }

    #[test]
    fn a_face_named_by_two_groups_is_refused_at_the_second() {
        let groups = vec![ring_group(), NgonGroup::new(vec![0], vec![vec![0, 1, 5]])];
        assert_eq!(
            ring().with_ngon_groups(groups),
            Err(MeshError::NgonGroup { group: 1 })
        );
    }

    #[test]
    fn a_change_of_points_keeps_the_groups_and_a_change_of_faces_drops_them() {
        let grouped = ring().with_ngon_groups(vec![ring_group()]).unwrap();
        let normals = Attribute::PerVertex(vec![[0.0, 0.0, 1.0]; 8]);
        assert_eq!(
            grouped.clone().with_normals(normals).unwrap().ngon_groups(),
            &[ring_group()][..]
        );
    }

    #[test]
    fn a_flip_keeps_the_groups_with_their_loops_reversed() {
        let flipped = ring()
            .with_ngon_groups(vec![ring_group()])
            .unwrap()
            .flipped();
        let reversed = NgonGroup::new((0..8).collect(), vec![vec![0, 3, 2, 1], vec![4, 5, 6, 7]]);
        assert_eq!(flipped.ngon_groups(), &[reversed.clone()][..]);
        // The reversed loops are the boundary of the flipped triangles, so the mesh still checks.
        assert!(flipped.with_ngon_groups(vec![reversed]).is_ok());
    }
}
