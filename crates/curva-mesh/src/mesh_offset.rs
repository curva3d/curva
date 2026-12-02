//! Rhino 8's OffsetMesh, as measured on 1 December 2026 (notes in the scratch file
//! `847-offsetmesh.md`, figures on #847).
//!
//! Each vertex's normal is the mean of its faces' unit normals. Vertices at one place (an
//! unwelded edge) then share the mean of their unit normals. Every copy moves the distance along
//! that shared normal, so an unwelded 10 mm box keeps its 24 points and its corners move along
//! (1, 1, 1)/√3. With `AverageNormals`, every point moves along minus the mean of the vertex
//! normals, or along −Z when that mean is nothing (a closed box, a sphere), as Rhino does.
//!
//! `Solid` makes one mesh from two offsets: the lower one turned round, the higher one as it is,
//! and a quad for each open edge joining them, with its own four points. An open 10 × 10 plane in
//! 2 × 2 quads gives 50 points and 16 quads, closed, volume 100 at distance 1. A closed mesh gets
//! no walls: its two shells make the solid.

use crate::triangulate::newell_normal;
use crate::{Attribute, Mesh, MeshError, Point};
use std::collections::HashMap;

fn unit(v: Point) -> Point {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > f64::EPSILON {
        v.map(|c| c / length)
    } else {
        [0.0; 3]
    }
}

fn add(a: &mut Point, b: Point) {
    for i in 0..3 {
        a[i] += b[i];
    }
}

/// How OffsetMesh moves the points: each along its own normal, or all along one direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetDirection {
    /// Each point along its vertex normal (Rhino's default).
    VertexNormals,
    /// Every point along minus the mean of the vertex normals (Rhino's `AverageNormals`).
    Average,
}

impl Mesh {
    /// Each vertex's normal as Rhino computes it: the mean of the unit normals of the faces
    /// using it, made unit. Nothing for a vertex no face uses.
    fn plain_vertex_normals(&self) -> Vec<Point> {
        let mut sums = vec![[0.0; 3]; self.vertex_count()];
        for face in self.faces() {
            let points: Vec<Point> = face.iter().map(|&v| self.vertices()[v as usize]).collect();
            let normal = unit(newell_normal(&points));
            for &v in face {
                add(&mut sums[v as usize], normal);
            }
        }
        sums.into_iter().map(unit).collect()
    }

    /// The way each vertex moves when offset, as Rhino's OffsetMesh (see the module notes).
    #[must_use]
    pub fn offset_directions(&self, how: OffsetDirection) -> Vec<Point> {
        let normals = self.plain_vertex_normals();
        if how == OffsetDirection::Average {
            let mut sum = [0.0; 3];
            normals.iter().for_each(|n| add(&mut sum, *n));
            let mean = unit(sum);
            let way = if mean == [0.0; 3] {
                [0.0, 0.0, -1.0]
            } else {
                mean.map(|c| -c)
            };
            return vec![way; self.vertex_count()];
        }
        let places = self.places();
        let mut shared: HashMap<u32, Point> = HashMap::new();
        for (n, &place) in normals.iter().zip(&places) {
            add(shared.entry(place).or_insert([0.0; 3]), *n);
        }
        places.iter().map(|place| unit(shared[place])).collect()
    }

    /// The mesh moved `distance` along `directions` (one for each vertex), keeping its faces,
    /// texture coordinates and colours; normals are left to be worked out again.
    fn moved_along(&self, directions: &[Point], distance: f64) -> Self {
        let vertices = self
            .vertices()
            .iter()
            .zip(directions)
            .map(|(p, d)| std::array::from_fn(|i| p[i] + distance * d[i]))
            .collect();
        self.with_vertices(vertices, Attribute::None)
    }

    /// A copy `distance` off the mesh, as Rhino's OffsetMesh; a negative distance goes the other
    /// way.
    // CUSTOM MESH OPERATION: offset-mesh
    #[must_use]
    pub fn offset(&self, distance: f64, how: OffsetDirection) -> Self {
        self.moved_along(&self.offset_directions(how), distance)
    }

    /// One mesh between the offsets at `first` and `second`, as Rhino's OffsetMesh with `Solid`:
    /// the shells in that order, the lower one turned round, then a quad joining them along each
    /// open edge (see the module notes). Rhino gives the offset then the original (0) for one
    /// side, and −d then d for both sides.
    ///
    /// # Errors
    /// When the result cannot be numbered.
    // CUSTOM MESH OPERATION: offset-mesh-solid
    pub fn offset_solid(
        &self,
        first: f64,
        second: f64,
        how: OffsetDirection,
    ) -> Result<Self, MeshError> {
        let directions = self.offset_directions(how);
        let first_high = first > second;
        let shell = |d: f64, high: bool| {
            let moved = self.moved_along(&directions, d);
            if high { moved } else { moved.flipped() }
        };
        let a = shell(first, first_high);
        let b = shell(second, !first_high);
        let mut vertices = a.vertices().to_vec();
        vertices.extend_from_slice(b.vertices());
        let n = u32::try_from(self.vertex_count()).unwrap_or(u32::MAX);
        let mut faces: Vec<Vec<u32>> = a.faces().map(<[u32]>::to_vec).collect();
        faces.extend(
            b.faces()
                .map(|f| f.iter().map(|v| v + n).collect::<Vec<_>>()),
        );
        for [from, to] in self.open_edges_in_order() {
            let start = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
            let at = |shell: &Mesh, v: u32| shell.vertices()[v as usize];
            vertices.extend([at(&a, from), at(&a, to), at(&b, to), at(&b, from)]);
            let order: [u32; 4] = if first_high {
                [0, 3, 2, 1]
            } else {
                [0, 1, 2, 3]
            };
            faces.push(order.iter().map(|k| start + k).collect());
        }
        Self::new(vertices, &faces)
    }

    /// Each edge used by one face only, counting vertices at one place as one, given the way its
    /// face runs, in face order.
    fn open_edges_in_order(&self) -> Vec<[u32; 2]> {
        let places = self.places();
        let key = |a: u32, b: u32| {
            let (p, q) = (places[a as usize], places[b as usize]);
            (p.min(q), p.max(q))
        };
        let mut uses: HashMap<(u32, u32), usize> = HashMap::new();
        for face in self.faces() {
            for k in 0..face.len() {
                *uses
                    .entry(key(face[k], face[(k + 1) % face.len()]))
                    .or_default() += 1;
            }
        }
        let mut edges = Vec::new();
        for face in self.faces() {
            for k in 0..face.len() {
                let (from, to) = (face[k], face[(k + 1) % face.len()]);
                if uses[&key(from, to)] == 1 {
                    edges.push([from, to]);
                }
            }
        }
        edges
    }
}

#[cfg(test)]
mod tests {
    use super::OffsetDirection::{Average, VertexNormals};
    use crate::{Frame, Mesh};

    fn plane(divisions: u32) -> Mesh {
        Mesh::mesh_plane(&Frame::world(), [10.0, 10.0], [divisions, divisions])
    }

    fn unwelded_box() -> Mesh {
        Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1])
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6)
    }

    #[test]
    fn an_unwelded_boxs_corners_move_along_the_shared_normal_as_in_rhino() {
        let moved = unwelded_box().offset(1.0, VertexNormals);
        assert_eq!(moved.vertex_count(), 24);
        let c = 1.0 / 3f64.sqrt();
        assert!(moved.vertices().iter().any(|p| near(*p, [-c, -c, -c])));
        assert!(moved.is_closed());
        // Rhino 8: 1387.9498.
        let volume = moved.volume().unwrap();
        assert!((volume - 1387.9498).abs() < 1e-3, "{volume}");
        let inward = unwelded_box().offset(-1.0, VertexNormals).volume().unwrap();
        assert!((inward - 692.0502).abs() < 1e-3, "{inward}");
    }

    #[test]
    fn copies_at_one_place_average_their_own_normals_as_in_rhino() {
        // A -z and a -y triangle sharing a point, and a -x triangle with its own copy of it.
        let mesh = Mesh::new(
            vec![
                [0.0; 3],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0; 3],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            &[[0, 2, 1], [0, 1, 3], [4, 6, 5]],
        )
        .unwrap();
        let moved = mesh.offset(1.0, VertexNormals);
        // Rhino 8 gives (-0.7071, -0.5, -0.5) for both copies.
        let rhino = [-std::f64::consts::FRAC_1_SQRT_2, -0.5, -0.5];
        assert!(
            near(moved.vertices()[0], rhino),
            "{:?}",
            moved.vertices()[0]
        );
        assert!(near(moved.vertices()[4], rhino));
    }

    #[test]
    fn a_vertex_normal_is_the_plain_mean_of_its_faces_as_in_rhino() {
        // Two triangles on z = 0 and one on y = 0 meet at the origin: Rhino 8 moves it along
        // (0, -1, -2)/√5, not by angle.
        let mesh = Mesh::new(
            vec![
                [0.0; 3],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [-1.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            &[[0, 2, 1], [0, 3, 2], [0, 1, 4]],
        )
        .unwrap();
        let moved = mesh.offset(1.0, VertexNormals);
        assert!(near(moved.vertices()[0], [0.0, -0.447_213_6, -0.894_427_2]));
    }

    #[test]
    fn average_normals_moves_against_the_mean_as_in_rhino() {
        let moved = plane(1).offset(1.0, Average);
        assert!(moved.vertices().iter().all(|p| (p[2] + 1.0).abs() < 1e-9));
        // No mean on a closed box: Rhino moves it down.
        let moved = unwelded_box().offset(1.0, Average);
        assert!(moved.vertices().iter().all(|p| p[2] < 10.0 - 0.5));
    }

    #[test]
    fn solid_on_an_open_plane_is_rhinos_closed_slab() {
        let solid = plane(2).offset_solid(1.0, 0.0, VertexNormals).unwrap();
        assert_eq!((solid.vertex_count(), solid.face_count()), (50, 16));
        assert!(solid.is_closed());
        assert!((solid.volume().unwrap() - 100.0).abs() < 1e-9);
        let both = plane(2).offset_solid(-1.0, 1.0, VertexNormals).unwrap();
        assert_eq!((both.vertex_count(), both.face_count()), (50, 16));
        assert!((both.volume().unwrap() - 200.0).abs() < 1e-9);
        let inward = plane(2).offset_solid(-1.0, 0.0, VertexNormals).unwrap();
        assert!((inward.volume().unwrap() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn solid_on_a_closed_box_is_two_shells_as_in_rhino() {
        let solid = unwelded_box()
            .offset_solid(1.0, 0.0, VertexNormals)
            .unwrap();
        assert_eq!((solid.vertex_count(), solid.face_count()), (48, 12));
        assert!(solid.is_closed());
        // Rhino 8: 387.9498.
        assert!((solid.volume().unwrap() - 387.9498).abs() < 1e-3);
    }
}
