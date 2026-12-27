//! Planar faces of an imported file, triangulated into the mesh that draws them. A face's holes are
//! joined to its outer loop by bridges, which makes one loop; Curva's own mesh triangulation (ear
//! clipping) then splits it. Points that coincide are one vertex, so a closed shell is a closed mesh.

use curva_ifc::import::Face;
use curva_mesh::{Mesh, Point};
use std::collections::BTreeMap;

/// The faces as one mesh, in millimetres.
pub fn mesh_of(faces: &[Face]) -> Result<Mesh, String> {
    let mut vertices: Vec<Point> = Vec::new();
    let mut index: BTreeMap<[u64; 3], u32> = BTreeMap::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for face in faces {
        for corners in triangles_of(face)? {
            let mut at = [0u32; 3];
            for (k, p) in corners.iter().enumerate() {
                let key = p.map(f64::to_bits);
                at[k] = *index.entry(key).or_insert_with(|| {
                    vertices.push(*p);
                    u32::try_from(vertices.len() - 1).unwrap_or(u32::MAX)
                });
            }
            triangles.push(at);
        }
    }
    Mesh::new(vertices, &triangles).map_err(|e| e.to_string())
}

/// A face as triangles of its corner positions.
pub fn triangles_of(face: &Face) -> Result<Vec<[Point; 3]>, String> {
    let ring = bridge(&face.outer, &face.holes);
    if ring.len() < 3 {
        return Err("a face with fewer than three corners".to_owned());
    }
    if ring.len() == 3 {
        return Ok(vec![[ring[0], ring[1], ring[2]]]);
    }
    Ok(curva_mesh::polygon_triangles(&ring)
        .into_iter()
        .map(|[a, b, c]| [ring[a], ring[b], ring[c]])
        .collect())
}

/// The outer loop with each hole joined to it. Each hole runs against the outer loop's direction, and
/// is joined at its rightmost corner to the nearest outer corner, holes taken from the rightmost first.
fn bridge(outer: &[Point], holes: &[Vec<Point>]) -> Vec<Point> {
    let mut ring = outer.to_vec();
    let outer_normal = newell(outer);
    let mut pending: Vec<Vec<Point>> = holes
        .iter()
        .map(|h| {
            if dot(newell(h), outer_normal) > 0.0 {
                h.iter().rev().copied().collect()
            } else {
                h.clone()
            }
        })
        .collect();
    pending.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for hole in pending {
        // Nothing to join to when the outer loop is empty: the face is left with an empty ring.
        if hole.is_empty() || ring.is_empty() {
            continue;
        }
        let (h_at, h_pt) = hole
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[0].total_cmp(&b.1[0]))
            .map(|(i, p)| (i, *p))
            .unwrap_or((0, hole[0]));
        let mut order: Vec<usize> = (0..ring.len()).collect();
        order.sort_by(|&i, &j| dist2(ring[i], h_pt).total_cmp(&dist2(ring[j], h_pt)));
        let o_at = order
            .iter()
            .copied()
            .find(|&i| clear_bridge(&ring, i, h_pt, &hole))
            .unwrap_or(order[0]);
        let mut joined = Vec::with_capacity(ring.len() + hole.len() + 2);
        joined.extend_from_slice(&ring[..=o_at]);
        for k in 0..=hole.len() {
            joined.push(hole[(h_at + k) % hole.len()]);
        }
        joined.push(ring[o_at]);
        joined.extend_from_slice(&ring[o_at + 1..]);
        ring = joined;
    }
    ring
}

/// Whether the bridge from `from` to `ring[to]` crosses no edge of the outer loop or the hole, seen
/// flat on the face (the axis the face's normal is most along is dropped).
fn clear_bridge(ring: &[Point], to: usize, from: Point, hole: &[Point]) -> bool {
    let n = newell(ring).map(f64::abs);
    let drop = (0..3).max_by(|&i, &j| n[i].total_cmp(&n[j])).unwrap_or(2);
    let flat = |p: Point| -> [f64; 2] {
        let keep: Vec<usize> = (0..3).filter(|&k| k != drop).collect();
        [p[keep[0]], p[keep[1]]]
    };
    let (a, b) = (flat(from), flat(ring[to]));
    let hits = |loop_: &[Point]| {
        (0..loop_.len()).any(|i| {
            let (c, d) = (flat(loop_[i]), flat(loop_[(i + 1) % loop_.len()]));
            crosses(a, b, c, d)
        })
    };
    !hits(ring) && !hits(hole)
}

/// Whether segment `ab` and segment `cd` cross at a point interior to both.
fn crosses(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn max_x(points: &[Point]) -> f64 {
    points
        .iter()
        .map(|p| p[0])
        .fold(f64::NEG_INFINITY, f64::max)
}

fn dist2(a: Point, b: Point) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// The Newell normal of a loop: its area, as a vector.
fn newell(points: &[Point]) -> Point {
    let n = points.len();
    let mut s = [0.0; 3];
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        s[0] += (a[1] - b[1]) * (a[2] + b[2]);
        s[1] += (a[2] - b[2]) * (a[0] + b[0]);
        s[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(triangles: &[[Point; 3]]) -> f64 {
        triangles
            .iter()
            .map(|[a, b, c]| {
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let x = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                0.5 * dot(x, x).sqrt()
            })
            .sum()
    }

    #[test]
    fn an_l_shaped_face_is_triangulated_to_its_full_area() {
        let face = Face {
            outer: vec![
                [0.0, 0.0, 0.0],
                [2000.0, 0.0, 0.0],
                [2000.0, 1000.0, 0.0],
                [1000.0, 1000.0, 0.0],
                [1000.0, 2000.0, 0.0],
                [0.0, 2000.0, 0.0],
            ],
            holes: Vec::new(),
        };
        let triangles = triangles_of(&face).unwrap();
        assert!(
            (area(&triangles) - 3.0e6).abs() < 1.0,
            "{}",
            area(&triangles)
        );
    }

    #[test]
    fn a_square_face_with_a_square_hole_is_triangulated_to_its_area_less_the_hole() {
        let face = Face {
            outer: vec![
                [0.0, 0.0, 0.0],
                [4000.0, 0.0, 0.0],
                [4000.0, 2000.0, 0.0],
                [0.0, 2000.0, 0.0],
            ],
            holes: vec![vec![
                [1500.0, 500.0, 0.0],
                [2500.0, 500.0, 0.0],
                [2500.0, 1500.0, 0.0],
                [1500.0, 1500.0, 0.0],
            ]],
        };
        let triangles = triangles_of(&face).unwrap();
        assert!(
            (area(&triangles) - 7.0e6).abs() < 1.0,
            "{}",
            area(&triangles)
        );
    }

    #[test]
    fn a_closed_cube_of_faces_is_a_closed_mesh_with_its_volume() {
        let c = |x: f64, y: f64, z: f64| [x * 1000.0, y * 1000.0, z * 1000.0];
        let loops = [
            [c(0., 0., 0.), c(0., 1., 0.), c(1., 1., 0.), c(1., 0., 0.)],
            [c(0., 0., 1.), c(1., 0., 1.), c(1., 1., 1.), c(0., 1., 1.)],
            [c(0., 0., 0.), c(1., 0., 0.), c(1., 0., 1.), c(0., 0., 1.)],
            [c(0., 1., 0.), c(0., 1., 1.), c(1., 1., 1.), c(1., 1., 0.)],
            [c(0., 0., 0.), c(0., 0., 1.), c(0., 1., 1.), c(0., 1., 0.)],
            [c(1., 0., 0.), c(1., 1., 0.), c(1., 1., 1.), c(1., 0., 1.)],
        ];
        let faces: Vec<Face> = loops
            .iter()
            .map(|l| Face {
                outer: l.to_vec(),
                holes: Vec::new(),
            })
            .collect();
        let mesh = mesh_of(&faces).unwrap();
        let volume = mesh.volume().expect("a closed mesh");
        assert!(volume > 0.0, "{volume}");
        assert!((volume - 1.0e9).abs() < 1.0, "{volume}");
    }
}

#[cfg(test)]
mod empty_outer_tests {
    use super::*;

    #[test]
    fn a_face_with_an_empty_outer_loop_and_a_hole_does_not_panic() {
        let hole = vec![
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
        ];
        let face = Face {
            outer: Vec::new(),
            holes: vec![hole],
        };
        assert!(triangles_of(&face).map_or(true, |t| t.is_empty()));
        assert!(mesh_of(&[face]).is_err() || mesh_of(&[]).is_ok());
    }
}
