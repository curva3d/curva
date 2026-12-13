//! MeshOutline's silhouette in a parallel view, as Rhino 8 draws it. Measured in Rhino 8 (12 and 14
//! Dec 2026): a closed 10-unit box seen from above (`-_Top`, a parallel view looking down) gives one
//! closed curve of length 40.0, flat on the view plane; the same box turned 30° about Z and then 20°
//! about X gives one closed curve of length 45.6483 (turned 20° about X and then 30° about Z: 45.6343).
//!
//! A face faces the viewer when its normal points against the view direction. The outline is the
//! set of edges with a facing face on one side and, on the other, a face that does not face the
//! viewer or no face at all (a naked edge). Those edges join into loops. A closed loop runs
//! counterclockwise as the viewer sees it, as Rhino's does; where it starts is not matched.
//!
//! Edges and corners join by where their points are, not by their numbers: a box's sides each
//! have their own points (as Rhino makes them), so the loop closes through the shared corners.
//! Perspective views are not handled here: the parallel outline along the view's direction is what
//! comes back, and the command says so, because Rhino's perspective outline is not matched.

use crate::{Mesh, Point};
use std::collections::{HashMap, HashSet};

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A face's normal (Newell's sum of the cross products of its consecutive corners), unnormalised.
/// Zero for a degenerate face.
fn face_normal(points: &[Point], face: &[u32]) -> Point {
    let mut n = [0.0; 3];
    for k in 0..face.len() {
        let a = points[face[k] as usize];
        let b = points[face[(k + 1) % face.len()] as usize];
        n = plus(n, cross(a, b));
    }
    n
}

fn plus(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// One piece of an outline: its points in order, and whether it closes into a loop.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineLoop {
    /// The points, in order, the first not repeated at the end.
    pub points: Vec<Point>,
    /// Whether the last point joins the first. A piece cut short by an open edge does not.
    pub closed: bool,
}

/// The points turned, if need be, so that a closed loop's normal, worked out as Newell does, points
/// toward the viewer, who looks along `direction`: then the loop runs counterclockwise for them.
fn turned_for_viewer(mut points: Vec<Point>, direction: Point) -> Vec<Point> {
    let n = points.len();
    let normal = (0..n).fold([0.0; 3], |sum, k| {
        plus(sum, cross(points[k], points[(k + 1) % n]))
    });
    if dot(normal, direction) > 0.0 {
        points.reverse();
    }
    points
}

impl Mesh {
    /// The outline of the mesh seen along `direction` (the way the viewer looks), in a parallel
    /// view: its loops, each with its points in order. A closed loop runs counterclockwise as the
    /// viewer sees it; a piece cut short by an open edge (a mesh with a hole) comes back as it runs.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-outline
    pub fn outline_parallel(&self, direction: Point) -> Vec<OutlineLoop> {
        let points = self.vertices();
        let place = self.places();
        let at = |v: u32| points[v as usize];
        // Per edge (by weld place): how many faces face the viewer, and how many do not.
        let mut sides: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
        for face in self.faces() {
            let front = dot(face_normal(points, face), direction) < 0.0;
            for k in 0..face.len() {
                let (a, b) = (face[k], face[(k + 1) % face.len()]);
                let (pa, pb) = (place[a as usize], place[b as usize]);
                if pa == pb {
                    continue;
                }
                let counts = sides.entry(key(pa, pb)).or_insert((0, 0));
                if front {
                    counts.0 += 1;
                } else {
                    counts.1 += 1;
                }
            }
        }
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&(a, b), &(front, back)) in &sides {
            let outline = front > 0 && (back > 0 || front + back == 1);
            if outline {
                next.entry(a).or_default().push(b);
                next.entry(b).or_default().push(a);
            }
        }
        // Walks begin at the ends of open pieces first, so that an open piece is walked whole, not
        // split where it passes a vertex entered from its middle.
        let mut starts: Vec<u32> = next.keys().copied().collect();
        starts.sort_by_key(|v| (next[v].len() != 1, *v));
        for list in next.values_mut() {
            list.sort_unstable();
        }
        let mut used: HashSet<(u32, u32)> = HashSet::new();
        let mut loops = Vec::new();
        for &start in &starts {
            while let Some(&first) = next[&start]
                .iter()
                .find(|&&w| !used.contains(&key(start, w)))
            {
                used.insert(key(start, first));
                let mut walk = vec![start];
                let (mut prev, mut cur) = (start, first);
                while cur != start {
                    walk.push(cur);
                    let Some(&to) = next[&cur]
                        .iter()
                        .find(|&&w| w != prev && !used.contains(&key(cur, w)))
                    else {
                        break;
                    };
                    used.insert(key(cur, to));
                    (prev, cur) = (cur, to);
                }
                let closed = cur == start;
                let points: Vec<Point> = walk.into_iter().map(at).collect();
                let points = if closed {
                    turned_for_viewer(points, direction)
                } else {
                    points
                };
                loops.push(OutlineLoop { points, closed });
            }
        }
        loops
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh, Point};

    /// Length of a loop as seen along `direction`: each segment with its part along the view
    /// direction removed, summed around the loop.
    fn projected_length(loop_points: &[Point], direction: Point) -> f64 {
        let len = (direction.iter().map(|x| x * x).sum::<f64>()).sqrt();
        let d: Point = direction.map(|x| x / len);
        let n = loop_points.len();
        (0..n)
            .map(|k| {
                let (a, b) = (loop_points[k], loop_points[(k + 1) % n]);
                let v: Point = std::array::from_fn(|i| b[i] - a[i]);
                let along: f64 = (0..3).map(|i| v[i] * d[i]).sum();
                let flat: Point = std::array::from_fn(|i| v[i] - along * d[i]);
                flat.iter().map(|x| x * x).sum::<f64>().sqrt()
            })
            .sum()
    }

    /// The 10-unit box, turned 30° about Z and then 20° about X (as measured in Rhino 8), with its
    /// faces as they were.
    fn turned_box() -> Mesh {
        let base = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        let (sx, cx) = 20f64.to_radians().sin_cos();
        let (sz, cz) = 30f64.to_radians().sin_cos();
        // Rhino's Transform product applies the Z turn first, then X.
        let turn = |p: Point| {
            let (x, y, z) = (p[0], p[1], p[2]);
            let (x, y) = (cz * x - sz * y, sz * x + cz * y);
            (x, cx * y - sx * z, sx * y + cx * z)
        };
        let points: Vec<Point> = base
            .vertices()
            .iter()
            .map(|&p| {
                let (x, y, z) = turn(p);
                [x, y, z]
            })
            .collect();
        let faces: Vec<Vec<u32>> = base.faces().map(|f| f.to_vec()).collect();
        Mesh::new(points, &faces).unwrap()
    }

    /// The normal of a loop by Newell's sum: it points toward the side the loop runs
    /// counterclockwise about.
    fn newell(points: &[Point]) -> Point {
        let n = points.len();
        (0..n).fold([0.0; 3], |sum, k| {
            let (a, b) = (points[k], points[(k + 1) % n]);
            let c = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]]
        })
    }

    #[test]
    fn a_closed_box_seen_from_above_outlines_its_top_square() {
        // Measured in Rhino 8: one closed curve, length 40.0, flat at z = 0 in the Top view.
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        let loops = boxed.outline_parallel([0.0, 0.0, -1.0]);
        assert_eq!(loops.len(), 1);
        assert!(loops[0].closed);
        let outline = &loops[0].points;
        assert_eq!(outline.len(), 4);
        let length = projected_length(outline, [0.0, 0.0, -1.0]);
        assert!((length - 40.0).abs() < 1e-9, "{length}");
    }

    #[test]
    fn a_turned_box_seen_from_above_outlines_as_rhino_does() {
        // Measured in Rhino 8: one closed curve, length 45.6483, bbox (-5.0, -3.42, 0) to
        // (8.66, 12.836, 0) in the Top view.
        let turned = turned_box();
        let loops = turned.outline_parallel([0.0, 0.0, -1.0]);
        assert_eq!(loops.len(), 1);
        let length = projected_length(&loops[0].points, [0.0, 0.0, -1.0]);
        assert!((length - 45.6483).abs() < 1e-3, "{length}");
    }

    #[test]
    fn a_box_seen_from_below_outlines_its_bottom_square_too() {
        // From below the bottom face faces the viewer; the same square, the same length.
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        let loops = boxed.outline_parallel([0.0, 0.0, 1.0]);
        assert_eq!(loops.len(), 1);
        let length = projected_length(&loops[0].points, [0.0, 0.0, 1.0]);
        assert!((length - 40.0).abs() < 1e-9, "{length}");
    }

    #[test]
    fn a_loop_runs_counterclockwise_as_the_viewer_sees_it() {
        // Measured in Rhino 8: counterclockwise from +Z in the Top view; from below, the same loop
        // reversed in world order, so counterclockwise for the viewer there too.
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        for direction in [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0]] {
            let loops = boxed.outline_parallel(direction);
            let toward_viewer = [-direction[0], -direction[1], -direction[2]];
            assert!(dot3(newell(&loops[0].points), toward_viewer) > 0.0);
        }
    }

    fn dot3(a: Point, b: Point) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
}
