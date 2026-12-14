//! The faces ExtractDuplicateMeshFaces takes out. Faces are duplicates when they have the same
//! corners, where a corner is a weld place (points at one position count as one corner), and the
//! order of the corners does not matter.
//!
//! Measured in Rhino 8 (12 Dec 2026, headless): Rhino keeps one face of each duplicate group and
//! takes out the others. The copy it keeps is the last one in the mesh's face order, whatever
//! their orientation: two copies (reversed copy first, then the same-orientation copy) gave
//! "Extracted 1 face" with the first copy taken and the second kept; three copies gave
//! "Extracted 2 faces" with the first two taken and the third kept. A face with no copy stays.
//!
//! Option names and prompt wording are not measured headlessly (**to confirm on screen**). The
//! command is ExtractDuplicateMeshFaces (`commands/mesh/extract_duplicate_faces.rs`).

use crate::Mesh;
use std::collections::BTreeMap;

impl Mesh {
    /// The indices of the faces Rhino takes out as duplicates, in order: of each group of faces
    /// with the same corners, all but the last one in the mesh's face order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-duplicate-faces
    pub fn duplicate_copies_to_extract(&self) -> Vec<usize> {
        let place = self.places();
        let mut groups: BTreeMap<Vec<u32>, Vec<usize>> = BTreeMap::new();
        for (k, face) in self.faces().enumerate() {
            let mut corners: Vec<u32> = face.iter().map(|&v| place[v as usize]).collect();
            corners.sort_unstable();
            corners.dedup();
            groups.entry(corners).or_default().push(k);
        }
        let mut out: Vec<usize> = groups
            .into_values()
            .filter(|g| g.len() > 1)
            .flat_map(|g| g[..g.len() - 1].to_vec())
            .collect();
        out.sort_unstable();
        out
    }

    /// The indices of every face that has a copy, in order: with `SelectAllDuplicates=Yes` Rhino takes
    /// out each group whole (measured in Rhino 8: three alike gave three faces taken out, and the
    /// original kept five of its eight).
    #[must_use]
    pub fn duplicate_faces_to_extract(&self) -> Vec<usize> {
        let place = self.places();
        let mut groups: BTreeMap<Vec<u32>, Vec<usize>> = BTreeMap::new();
        for (k, face) in self.faces().enumerate() {
            let mut corners: Vec<u32> = face.iter().map(|&v| place[v as usize]).collect();
            corners.sort_unstable();
            corners.dedup();
            groups.entry(corners).or_default().push(k);
        }
        let mut out: Vec<usize> = groups
            .into_values()
            .filter(|g| g.len() > 1)
            .flatten()
            .collect();
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::Mesh;

    #[test]
    fn a_face_and_its_copy_leave_the_later_copy_in_the_mesh() {
        // Two triangles over the same three points (the second wound as the first, shifted),
        // and a third face elsewhere that has no copy. The first copy is taken, the second kept.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![2, 0, 1], vec![3, 4, 5]]).unwrap();
        assert_eq!(mesh.duplicate_copies_to_extract(), vec![0]);
    }

    #[test]
    fn three_copies_take_the_first_two() {
        // Measured in Rhino 8: three copies gave "Extracted 2 faces", the third kept.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mesh = Mesh::new(
            points,
            &[vec![0, 1, 2], vec![0, 2, 1], vec![0, 1, 2], vec![3, 4, 5]],
        )
        .unwrap();
        assert_eq!(mesh.duplicate_copies_to_extract(), vec![0, 1]);
    }

    #[test]
    fn with_all_duplicates_every_copy_of_a_group_is_taken() {
        // Three copies of the first face and one face with no copy: with SelectAllDuplicates=Yes all
        // three copies go (measured in Rhino 8), where the default leaves the last one.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mesh = Mesh::new(
            points,
            &[vec![0, 1, 2], vec![0, 2, 1], vec![0, 1, 2], vec![3, 4, 5]],
        )
        .unwrap();
        assert_eq!(mesh.duplicate_faces_to_extract(), vec![0, 1, 2]);
        assert_eq!(mesh.duplicate_copies_to_extract(), vec![0, 1]);
    }

    #[test]
    fn a_mesh_without_copies_takes_nothing() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![1, 3, 2]]).unwrap();
        assert!(mesh.duplicate_copies_to_extract().is_empty());
    }
}
