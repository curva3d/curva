//! The mesh part ExtractMeshPart takes out: the faces connected to the picked face, across the
//! edges that join them, stopping at naked edges and unwelded ones. So a part is a piece of
//! mesh bounded by unwelded or naked edges (Rhino's docs: "the faces from the selected face out to
//! naked or unwelded edges").
//!
//! Two faces join across an edge when both faces name it by the same point numbers, which is the
//! welded case used in `mesh_extract_edges.rs`. Edges used by more than two faces also stop the
//! part.
//!
//! Rhino 8's option names, defaults and prompt wording are not measured headlessly (the face
//! pick cannot be driven from a script), so they are **to confirm on screen**. This is the rule
//! only; the command is not wired.

use crate::Mesh;
use std::collections::BTreeMap;

impl Mesh {
    /// The faces of the part that holds face `seed`, in increasing order (the seed included).
    /// Returns an empty list when `seed` is out of range.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-part
    pub fn part_faces(&self, seed: usize) -> Vec<usize> {
        let faces: Vec<&[u32]> = self.faces().collect();
        if seed >= faces.len() {
            return Vec::new();
        }
        // Each edge by the point numbers its faces name it by: the faces that use it.
        let mut users: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
        for (k, face) in faces.iter().enumerate() {
            for i in 0..face.len() {
                let (a, b) = (face[i], face[(i + 1) % face.len()]);
                users.entry((a.min(b), a.max(b))).or_default().push(k);
            }
        }
        // Faces join across an edge only when exactly two faces name it by the same pair of
        // point numbers: a welded edge. Unwelded edges split into two keys, one user each.
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); faces.len()];
        for who in users.values() {
            if let [f, g] = who[..] {
                if f != g {
                    next[f].push(g);
                    next[g].push(f);
                }
            }
        }
        let mut seen = vec![false; faces.len()];
        let mut stack = vec![seed];
        seen[seed] = true;
        while let Some(k) = stack.pop() {
            for &j in &next[k] {
                if !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        seen.iter()
            .enumerate()
            .filter(|&(_, &s)| s)
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    #[test]
    fn an_unwelded_box_part_is_the_single_face() {
        // Every side of this box has its own points, so every edge is unwelded.
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        assert_eq!(boxed.part_faces(0), vec![0]);
        assert_eq!(boxed.part_faces(3), vec![3]);
    }

    #[test]
    fn a_welded_strip_is_one_part_and_an_unwelded_strip_is_two() {
        // Two quads sharing the fold's two points (welded) join into one part.
        let welded = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
                [10.0, 20.0, 5.0],
                [0.0, 20.0, 5.0],
            ],
            &[vec![0, 1, 2, 3], vec![3, 2, 4, 5]],
        )
        .unwrap();
        assert_eq!(welded.part_faces(0), vec![0, 1]);
        assert_eq!(welded.part_faces(1), vec![0, 1]);

        // The same strip with the fold unwelded (each face has its own copy of the fold).
        let unwelded = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
                [10.0, 20.0, 5.0],
                [0.0, 20.0, 5.0],
            ],
            &[vec![0, 1, 2, 3], vec![4, 6, 7, 5]],
        )
        .unwrap();
        assert_eq!(unwelded.part_faces(0), vec![0]);
        assert_eq!(unwelded.part_faces(1), vec![1]);
    }

    #[test]
    fn a_seed_out_of_range_gives_no_part() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        assert!(boxed.part_faces(99).is_empty());
    }
}
