//! Rhino 8's SplitDisjointMesh, as measured on 3 December 2026 (#847): faces are in one piece when
//! they share an edge whose ends are at the same two places, exactly (a gap of 1e-9 splits), so an
//! unwelded edge holds a mesh together, unlike in Explode. A shared corner alone does not, welded or
//! not, and nor does an edge lying on part of another. Pieces come in the order of their first
//! faces and keep normals, texture coordinates and colours.

use crate::Mesh;
use std::collections::HashMap;

/// The first face of the piece `face` is in, shortening the way there for next time.
fn find(root: &mut [usize], mut face: usize) -> usize {
    while root[face] != face {
        root[face] = root[root[face]];
        face = root[face];
    }
    face
}

impl Mesh {
    /// The parts of the mesh that share no edge, as Rhino's SplitDisjointMesh (see the module
    /// notes); the mesh itself when it is one part.
    // CUSTOM MESH OPERATION: split-disjoint-mesh
    #[must_use]
    pub fn disjoint_pieces(&self) -> Vec<Self> {
        // Points at one place have one number. Adding 0 makes -0 the same place as 0.
        let mut places: HashMap<[u64; 3], usize> = HashMap::new();
        let place: Vec<usize> = self
            .vertices()
            .iter()
            .map(|p| {
                let next = places.len();
                *places.entry(p.map(|x| (x + 0.0).to_bits())).or_insert(next)
            })
            .collect();
        let mut root: Vec<usize> = (0..self.face_count()).collect();
        let mut edges: HashMap<[usize; 2], usize> = HashMap::new();
        for (f, face) in self.faces().enumerate() {
            for (k, &v) in face.iter().enumerate() {
                let a = place[v as usize];
                let b = place[face[(k + 1) % face.len()] as usize];
                if a == b {
                    continue;
                }
                let other = *edges.entry([a.min(b), a.max(b)]).or_insert(f);
                let (x, y) = (find(&mut root, f), find(&mut root, other));
                root[x.max(y)] = x.min(y);
            }
        }
        let part: Vec<usize> = (0..root.len()).map(|f| find(&mut root, f)).collect();
        let firsts: Vec<usize> = (0..part.len()).filter(|&f| part[f] == f).collect();
        if firsts.len() <= 1 {
            return vec![self.clone()];
        }
        firsts
            .into_iter()
            .map(|first| {
                self.keeping_faces(|f| part[f] == first)
                    .0
                    .without_unused_vertices()
                    .0
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Frame, Mesh, Point};

    /// Unit squares with a lowest corner at each place, sharing no points.
    fn squares(at: &[[f64; 2]]) -> Mesh {
        let points: Vec<Point> = at
            .iter()
            .flat_map(|&[x, y]| {
                [
                    [x, y, 0.0],
                    [x + 1.0, y, 0.0],
                    [x + 1.0, y + 1.0, 0.0],
                    [x, y + 1.0, 0.0],
                ]
            })
            .collect();
        let faces: Vec<Vec<u32>> = (0..at.len() as u32)
            .map(|i| (4 * i..4 * i + 4).collect())
            .collect();
        Mesh::new(points, &faces).unwrap()
    }

    fn count(m: &Mesh) -> usize {
        m.disjoint_pieces().len()
    }

    #[test]
    fn pieces_apart_come_in_the_order_of_their_faces_as_in_rhino() {
        let pieces = squares(&[[5.0, 0.0], [0.0, 0.0], [9.0, 0.0]]).disjoint_pieces();
        let lowest: Vec<f64> = pieces.iter().map(|p| p.vertices()[0][0]).collect();
        assert_eq!(lowest, [5.0, 0.0, 9.0]);
        for piece in &pieces {
            assert_eq!((piece.vertex_count(), piece.face_count()), (4, 1));
        }
    }

    #[test]
    fn an_unwelded_edge_holds_a_mesh_together_and_a_gap_does_not_as_in_rhino() {
        assert_eq!(count(&squares(&[[0.0, 0.0], [1.0, 0.0]])), 1);
        for gap in [1e-9, 1e-5, 5e-4] {
            assert_eq!(count(&squares(&[[0.0, 0.0], [1.0 + gap, 0.0]])), 2);
        }
        let boxed = Mesh::mesh_box(&Frame::world(), [1.0; 3], [2; 3]);
        assert_eq!((boxed.pieces().len(), count(&boxed)), (6, 1));
        // Two squares apart that a later face joins.
        assert_eq!(count(&squares(&[[0.0, 0.0], [2.0, 0.0], [1.0, 0.0]])), 1);
    }

    #[test]
    fn a_shared_corner_or_part_of_an_edge_splits_as_in_rhino() {
        let corner = squares(&[[0.0, 0.0], [1.0, 1.0]]);
        assert_eq!(count(&corner), 2);
        let welded = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 1.0, 0.0],
                [2.0, 2.0, 0.0],
                [1.0, 2.0, 0.0],
            ],
            &[[0, 1, 2, 3], [2, 4, 5, 6]],
        )
        .unwrap();
        assert_eq!(count(&welded), 2);
        let half = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 0.5, 0.0],
                [1.0, 0.5, 0.0],
            ],
            &[[0, 1, 2, 3], [4, 5, 6, 7]],
        )
        .unwrap();
        assert_eq!(count(&half), 2);
    }

    #[test]
    fn three_faces_on_one_edge_are_one_piece_as_in_rhino() {
        let fan = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                [-1.0, 1.0, 0.0],
                [-1.0, -1.0, 0.0],
            ],
            &[[0, 1, 2], [0, 1, 3], [0, 1, 4]],
        )
        .unwrap();
        assert_eq!(count(&fan), 1);
    }

    #[test]
    fn texture_coordinates_stay_with_their_points() {
        let texture: Vec<[f64; 2]> = (0..8).map(|i| [f64::from(i) / 8.0, 0.0]).collect();
        let mesh = squares(&[[0.0, 0.0], [5.0, 0.0]])
            .with_texture(Attribute::PerVertex(texture.clone()))
            .unwrap();
        let pieces = mesh.disjoint_pieces();
        assert_eq!(pieces.len(), 2);
        for (piece, own) in pieces.iter().zip(texture.chunks(4)) {
            assert_eq!(piece.texture(), &Attribute::PerVertex(own.to_vec()));
        }
    }
}
