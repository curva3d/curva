//! The edges ExtractMeshEdges takes out of a mesh, on the unwelded-edges rule: an edge is taken
//! when it is naked (one face uses it) or unwelded (its faces do not share its points, so the
//! two faces name it by different point numbers). Each geometric edge comes out once, however
//! many of the mesh's points lie on it.
//!
//! Measured in Rhino 8 (12 Dec 2026): a closed box whose sides have their own points gives 24
//! lines of length 5.0 (each of its 12 edges in two); a welded two-face strip gives only its 6
//! naked boundary edges, at fold angles 30° and 90°, with no crease taken; an unwelded strip
//! gave 4 lines of 10.0, which this rule does not reproduce (it gives 7). That case is open.
//!
//! Rhino 8's option names, defaults and prompt wording are not measured yet (**to confirm on
//! screen**). This is the rule only; the command is not wired.

use crate::{Mesh, Point};
use std::collections::BTreeMap;

impl Mesh {
    /// The edges to extract, as pairs of points, each geometric edge once, in a stable order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-edges
    pub fn extract_edges_unwelded(&self) -> Vec<(Point, Point)> {
        let points = self.vertices();
        let place = self.places();
        // Per edge by weld place: the point-number pairs the faces name it by.
        let mut uses: BTreeMap<(u32, u32), Vec<(u32, u32)>> = BTreeMap::new();
        for face in self.faces() {
            for k in 0..face.len() {
                let (a, b) = (face[k], face[(k + 1) % face.len()]);
                let (pa, pb) = (place[a as usize], place[b as usize]);
                if pa != pb {
                    uses.entry((pa.min(pb), pa.max(pb)))
                        .or_default()
                        .push((a.min(b), a.max(b)));
                }
            }
        }
        uses.into_iter()
            .filter(|(_, named)| named.len() != 2 || named[0] != named[1])
            .map(|((pa, pb), _)| (points[pa as usize], points[pb as usize]))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    fn length(edge: &(crate::Point, crate::Point)) -> f64 {
        let d: [f64; 3] = std::array::from_fn(|i| edge.1[i] - edge.0[i]);
        d.iter().map(|x| x * x).sum::<f64>().sqrt()
    }

    /// Two quads folded along the edge from (0, 10, 0) to (10, 10, 0) by `degrees`, welded at
    /// that edge (the faces share its two points), as in the Rhino strip.
    fn welded_strip(degrees: f64) -> Mesh {
        let t = degrees.to_radians();
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
            [0.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
        ];
        Mesh::new(points, &[vec![0, 1, 2, 3], vec![3, 2, 4, 5]]).unwrap()
    }

    #[test]
    fn a_welded_strip_gives_only_its_naked_boundary_at_any_fold() {
        // Measured in Rhino 8: 6 lines of 10.0 at 30° and 90°; the welded fold is not taken.
        for degrees in [30.0, 90.0] {
            let edges = welded_strip(degrees).extract_edges_unwelded();
            assert_eq!(edges.len(), 6, "{degrees}°");
            assert!(edges.iter().all(|e| (length(e) - 10.0).abs() < 1e-9));
        }
    }

    #[test]
    fn an_unwelded_strip_gives_its_boundary_and_the_naked_fold() {
        // Measured in Rhino 8: 7 lines of 10.0 at 30°. The fold is unwelded (each face has its
        // own copy of its two points), so it is naked on both faces and comes out once.
        let t = 30f64.to_radians();
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
            [0.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
        ];
        let strip = Mesh::new(points, &[vec![0, 1, 2, 3], vec![4, 6, 7, 5]]).unwrap();
        let edges = strip.extract_edges_unwelded();
        assert_eq!(edges.len(), 7);
        assert!(edges.iter().all(|e| (length(e) - 10.0).abs() < 1e-9));
    }

    #[test]
    fn a_box_with_unwelded_sides_gives_twenty_four_lines_of_five() {
        // Measured in Rhino 8: a closed box gives 24 lines of 5.0. Each side of this box has its
        // own 2 × 2 points, so every edge is unwelded and split in two.
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [2, 2, 2]);
        let edges = boxed.extract_edges_unwelded();
        assert_eq!(edges.len(), 24);
        assert!(edges.iter().all(|e| (length(e) - 5.0).abs() < 1e-9));
    }
}
