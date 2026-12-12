//! The faces ExtractDuplicateMeshFaces takes out: faces that have the same corners as another face,
//! where a corner is a weld place (so points at one position count as one corner). A face and its
//! copy on top of it are duplicates; the order of the corners does not matter.
//!
//! Rhino 8's option names, defaults and prompt wording are not measured headlessly, and whether
//! Rhino keeps one face of each duplicate group or takes them all is **to confirm on screen**.
//! This returns every face that has a duplicate; the command is not wired.

use crate::Mesh;
use std::collections::BTreeMap;

impl Mesh {
    /// The indices of the faces that have a duplicate, in order: every face of each group of two
    /// or more faces with the same set of corner places.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-duplicate-faces
    pub fn duplicate_faces(&self) -> Vec<usize> {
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
    fn a_face_and_its_copy_on_top_are_both_duplicates() {
        // Two triangles over the same three points, one wound the other way, and a third face
        // elsewhere that has no copy.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![2, 0, 1], vec![3, 4, 5]]).unwrap();
        assert_eq!(mesh.duplicate_faces(), vec![0, 1]);
    }

    #[test]
    fn a_mesh_without_copies_has_no_duplicates() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![1, 3, 2]]).unwrap();
        assert!(mesh.duplicate_faces().is_empty());
    }
}
