//! A mesh's points as Rhino keeps them.
//!
//! Rhino keeps a normal, a texture coordinate and a colour once per point, so where a vertex's
//! corners carry different values (a hard edge, a texture seam) Rhino keeps a point for each set
//! of values. Its points follow the mesh's vertex order, a vertex's copies in the order its corners
//! first meet them, and vertices no face uses stay. Curva's `.3dm` writer stores meshes this way,
//! so these are the points Rhino writes to other files too (DXF and DWG polyfaces, #1049).

use crate::Mesh;
use crate::mesh::index;
use std::collections::HashMap;

/// A mesh's points as Rhino keeps them (see the module notes).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RhinoPoints {
    /// For each of Rhino's points, the vertex it copies.
    pub vertices: Vec<u32>,
    /// For each corner (position in [`Mesh::corners`]), its point.
    pub corners: Vec<u32>,
}

/// A corner's vertex and values, as bits, so equal values compare equal.
type Key = (u32, [u64; 3], [u64; 2], [u32; 3]);

impl Mesh {
    /// The mesh's points as Rhino keeps them: one per vertex and set of corner values, in vertex
    /// order, unused vertices kept (see [`RhinoPoints`]).
    #[must_use]
    pub fn rhino_points(&self) -> RhinoPoints {
        let mut seen: HashMap<Key, usize> = HashMap::new();
        // Each point's vertex, in the order the corners first meet the points.
        let mut found: Vec<u32> = Vec::new();
        let mut corner_found = Vec::with_capacity(self.corners().len());
        for (c, &v) in self.corners().iter().enumerate() {
            let at = v as usize;
            let key = (
                v,
                self.normals()
                    .at(c, at)
                    .copied()
                    .unwrap_or_default()
                    .map(f64::to_bits),
                self.texture()
                    .at(c, at)
                    .copied()
                    .unwrap_or_default()
                    .map(f64::to_bits),
                self.colours()
                    .at(c, at)
                    .copied()
                    .unwrap_or_default()
                    .map(f32::to_bits),
            );
            let next = found.len();
            corner_found.push(*seen.entry(key).or_insert_with(|| {
                found.push(v);
                next
            }));
        }
        let mut used = vec![false; self.vertex_count()];
        for &v in self.corners() {
            used[v as usize] = true;
        }
        found.extend((0..self.vertex_count()).filter(|&v| !used[v]).map(index));
        // A stable sort by vertex keeps a vertex's copies in the order they were met.
        let mut order: Vec<usize> = (0..found.len()).collect();
        order.sort_by_key(|&k| found[k]);
        let mut number = vec![0u32; found.len()];
        for (i, &k) in order.iter().enumerate() {
            number[k] = index(i);
        }
        RhinoPoints {
            vertices: order.iter().map(|&k| found[k]).collect(),
            corners: corner_found.iter().map(|&k| number[k]).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Mesh};

    fn two_triangles() -> Mesh {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            [5.0, 5.0, 5.0],
        ];
        Mesh::new(points, &[[0, 1, 2], [0, 2, 3]]).unwrap()
    }

    #[test]
    fn a_mesh_without_values_keeps_its_vertices_and_the_ones_no_face_uses() {
        let points = two_triangles().rhino_points();
        assert_eq!(points.vertices, [0, 1, 2, 3, 4]);
        assert_eq!(points.corners, [0, 1, 2, 0, 2, 3]);
    }

    #[test]
    fn a_vertex_whose_corners_differ_is_a_point_for_each_in_vertex_order() {
        // A hard edge along 0-2: each face's corners have its own normal.
        let (a, b) = ([0.0, 0.0, 1.0], [0.6, -0.6, 0.5]);
        let mesh = two_triangles()
            .with_normals(Attribute::PerCorner(vec![a, a, a, b, b, b]))
            .unwrap();
        let points = mesh.rhino_points();
        // Vertex 0 twice (first face's, then second's), 1, 2 twice, 3, and the unused 4.
        assert_eq!(points.vertices, [0, 0, 1, 2, 2, 3, 4]);
        assert_eq!(points.corners, [0, 2, 3, 1, 4, 5]);
    }

    #[test]
    fn values_kept_per_vertex_never_split_a_vertex() {
        let mesh = two_triangles()
            .with_colours(Attribute::PerVertex(vec![[1.0, 0.0, 0.0]; 5]))
            .unwrap();
        assert_eq!(mesh.rhino_points().vertices, [0, 1, 2, 3, 4]);
    }
}
