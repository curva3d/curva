//! The faces ExtractMeshFacesByArea picks: those whose area lies within a range, both ends
//! included, as Rhino 8 takes them (a face of exactly either end is taken). Each face's area is
//! the sum of its fan triangles' areas; rectangles were measured in Rhino 8, n-gons were not.
//!
//! The command is ExtractMeshFacesByArea in curva-commands (`commands/mesh/extract_by_area.rs`),
//! which chooses the meshes and sets the limits; its options and what Rhino 8 measured are in
//! `docs/commands/rhino-reference.md`.

use crate::{Mesh, Point};

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Mesh {
    /// Each face's area, in the order of the faces.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-area
    pub fn face_areas(&self) -> Vec<f64> {
        let points = self.vertices();
        self.faces()
            .map(|face| {
                let p = |k: usize| points[face[k] as usize];
                (1..face.len().saturating_sub(1))
                    .map(|k| {
                        let (a, b, c) = (p(0), p(k), p(k + 1));
                        let u: Point = std::array::from_fn(|i| b[i] - a[i]);
                        let v: Point = std::array::from_fn(|i| c[i] - a[i]);
                        let n = cross(u, v);
                        0.5 * n.iter().map(|x| x * x).sum::<f64>().sqrt()
                    })
                    .sum()
            })
            .collect()
    }

    /// The indices of the faces whose area is at least `min` and at most `max`, in order. Both
    /// ends are included, as Rhino 8 takes them.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-area
    pub fn faces_with_area_between(&self, min: f64, max: f64) -> Vec<usize> {
        self.face_areas()
            .into_iter()
            .enumerate()
            .filter(|&(_, area)| area >= min && area <= max)
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    #[test]
    fn each_face_area_is_its_fan_triangles_summed() {
        let areas = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]).face_areas();
        assert_eq!(areas.len(), 6);
        for area in areas {
            assert!((area - 100.0).abs() < 1e-9, "{area}");
        }
    }

    #[test]
    fn faces_by_area_keep_only_the_faces_in_the_range() {
        // A 2 × 1 × 1 box in one face per side: the two ends are 1 × 1 (area 1), the four long
        // sides 2 × 1 (area 2).
        let boxed = Mesh::mesh_box(&Frame::world(), [2.0, 1.0, 1.0], [1, 1, 1]);
        let small = boxed.faces_with_area_between(0.0, 1.5);
        let large = boxed.faces_with_area_between(1.5, 10.0);
        assert_eq!(small.len(), 2);
        assert_eq!(large.len(), 4);
        assert_eq!(small.len() + large.len(), boxed.face_count());
        for k in &small {
            assert!(boxed.face_areas()[*k] <= 1.5);
        }
        for k in &large {
            assert!(boxed.face_areas()[*k] >= 1.5);
        }
    }

    #[test]
    fn a_face_exactly_at_either_end_of_the_range_is_taken() {
        // The same 2 × 1 × 1 box: the two ends have area 1, the four sides area 2.
        let boxed = Mesh::mesh_box(&Frame::world(), [2.0, 1.0, 1.0], [1, 1, 1]);
        assert_eq!(boxed.faces_with_area_between(1.0, 1.0).len(), 2);
        assert_eq!(boxed.faces_with_area_between(2.0, 2.0).len(), 4);
        assert_eq!(boxed.faces_with_area_between(1.0, 2.0).len(), 6);
    }

    #[test]
    fn a_range_outside_every_area_selects_nothing() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        assert!(boxed.faces_with_area_between(200.0, 300.0).is_empty());
        assert_eq!(boxed.faces_with_area_between(0.0, 1000.0).len(), 6);
    }
}
