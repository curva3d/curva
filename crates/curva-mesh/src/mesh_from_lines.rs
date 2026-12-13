//! MeshFromLines: a face for each closed loop of three or four lines. Measured in Rhino 8 (12 Dec
//! 2026, headless): a closed triangle of lines gave one triangle; a closed square, and a
//! non-planar closed four-line loop, each gave one quad; a closed pentagon, hexagon and octagon gave
//! nothing ("Lines did not form any polygon."); an open chain of three segments gave nothing; a
//! triangle loop and a square loop selected together gave one mesh with two faces and seven
//! vertices (the loops do not share corners).
//!
//! So a loop makes a face when every point on it is joined to exactly two lines and it closes after
//! three or four of them; anything else is left out. Points are joined by where they are.
//!
//! The command is MeshFromLines (`commands/mesh/from_lines.rs` in `curva-commands`). Its prompt and
//! options are measured, and so are MaxSidesPerFace=3 (the triangle makes a face, a square makes none)
//! and DeleteInput=Yes (every chosen line goes once a face is made, and none goes when nothing is made).

use crate::{Mesh, MeshError, Point};
use std::collections::HashMap;

fn key(p: Point) -> [u64; 3] {
    // Exact coordinates: a point is joined to another only where they are the same.
    p.map(|x| (x + 0.0).to_bits())
}

impl Mesh {
    /// The mesh of the closed loops of at most `max_sides` (3 or 4) lines among `segments`, one face
    /// per loop. `Ok(None)` when no loop qualifies (Rhino's "Lines did not form any polygon."). A
    /// point is shared by lines at the same place; a loop's points must each be joined to exactly two
    /// lines.
    // CUSTOM MESH OPERATION: mesh-from-lines
    pub fn from_line_loops(
        segments: &[(Point, Point)],
        max_sides: usize,
    ) -> Result<Option<Mesh>, MeshError> {
        let mut ids: HashMap<[u64; 3], u32> = HashMap::new();
        let mut points: Vec<Point> = Vec::new();
        let mut id_of = |p: Point, points: &mut Vec<Point>| -> u32 {
            *ids.entry(key(p)).or_insert_with(|| {
                points.push(p);
                (points.len() - 1) as u32
            })
        };
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for &(a, b) in segments {
            let (ia, ib) = (id_of(a, &mut points), id_of(b, &mut points));
            if ia != ib {
                edges.push((ia, ib));
            }
        }
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        for &(a, b) in &edges {
            next.entry(a).or_default().push(b);
            next.entry(b).or_default().push(a);
        }
        let joined_twice = |v: u32| next.get(&v).is_some_and(|n| n.len() == 2);
        let mut used: Vec<(u32, u32)> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        let mut starts: Vec<u32> = next.keys().copied().collect();
        starts.sort_unstable();
        for start in starts {
            if !joined_twice(start) {
                continue;
            }
            // Walk the loop from `start` along the neighbour that is not yet used.
            let mut walk = vec![start];
            let mut prev = start;
            let mut cur = next[&start][0];
            let mut closed = false;
            while walk.len() <= max_sides {
                if !joined_twice(cur) {
                    break;
                }
                if cur == start {
                    closed = true;
                    break;
                }
                walk.push(cur);
                let n = &next[&cur];
                let to = if n[0] == prev { n[1] } else { n[0] };
                prev = cur;
                cur = to;
            }
            if closed && (3..=max_sides).contains(&walk.len()) {
                let edge_key = |a: u32, b: u32| (a.min(b), a.max(b));
                let k = walk.len();
                if (0..k).all(|i| !used.contains(&edge_key(walk[i], walk[(i + 1) % k]))) {
                    for i in 0..k {
                        used.push(edge_key(walk[i], walk[(i + 1) % k]));
                    }
                    faces.push(walk);
                }
            }
        }
        if faces.is_empty() {
            return Ok(None);
        }
        keep_used_points(&points, &faces).map(Some)
    }
}

/// The mesh of `faces` over `points`, keeping only the points the faces use, renumbered in the order
/// they first appear.
fn keep_used_points(points: &[Point], faces: &[Vec<u32>]) -> Result<Mesh, MeshError> {
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut out_points: Vec<Point> = Vec::new();
    let mut out_faces: Vec<Vec<u32>> = Vec::new();
    for face in faces {
        let corners: Vec<u32> = face
            .iter()
            .map(|&v| {
                *remap.entry(v).or_insert_with(|| {
                    out_points.push(points[v as usize]);
                    (out_points.len() - 1) as u32
                })
            })
            .collect();
        out_faces.push(corners);
    }
    Mesh::new(out_points, &out_faces[..])
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    fn loop_segments(points: &[Point]) -> Vec<(Point, Point)> {
        let n = points.len();
        (0..n).map(|i| (points[i], points[(i + 1) % n])).collect()
    }

    #[test]
    fn a_closed_triangle_and_a_closed_square_each_make_a_face() {
        let triangle = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let square = [
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [30.0, 10.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mut segments = loop_segments(&triangle);
        segments.extend(loop_segments(&square));
        // Measured in Rhino 8: one mesh, two faces, seven vertices.
        let mesh = Mesh::from_line_loops(&segments, 4).unwrap().unwrap();
        assert_eq!(mesh.face_count(), 2);
        assert_eq!(mesh.vertices().len(), 7);
    }

    #[test]
    fn a_non_planar_closed_quad_makes_a_quad() {
        let skew = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 5.0],
            [0.0, 10.0, 0.0],
        ];
        let mesh = Mesh::from_line_loops(&loop_segments(&skew), 4)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.faces().next().unwrap().len(), 4);
    }

    #[test]
    fn a_loop_of_five_or_more_sides_and_an_open_chain_make_nothing() {
        // Measured in Rhino 8: a pentagon, hexagon and octagon each gave "Lines did not form any
        // polygon."; an open chain of three segments gave nothing.
        let pentagon: Vec<Point> = (0..5)
            .map(|k| {
                let a = 2.0 * std::f64::consts::PI * k as f64 / 5.0;
                [10.0 * a.cos(), 10.0 * a.sin(), 0.0]
            })
            .collect();
        assert!(
            Mesh::from_line_loops(&loop_segments(&pentagon), 4)
                .unwrap()
                .is_none()
        );
        let square = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let open = &loop_segments(&square)[..3];
        assert!(Mesh::from_line_loops(open, 4).unwrap().is_none());
    }

    #[test]
    fn with_three_sides_at_most_a_triangle_makes_a_face_and_a_square_none() {
        // MaxSidesPerFace=3 is not measured in Rhino 8; this is the reading of the option's name.
        let triangle = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let square = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        assert!(
            Mesh::from_line_loops(&loop_segments(&triangle), 3)
                .unwrap()
                .is_some()
        );
        assert!(
            Mesh::from_line_loops(&loop_segments(&square), 3)
                .unwrap()
                .is_none()
        );
    }
}
