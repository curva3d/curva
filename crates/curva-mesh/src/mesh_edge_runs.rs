//! The runs of edges Rhino 8's DupMeshHoleBoundary and DupMeshEdge copy, as measured on
//! 5 December 2026 (#847).
//!
//! Edges join by where their points are, as in Rhino. An edge is naked when one face uses it,
//! and unwelded when the faces on it do not share its points.
//! - **DupMeshHoleBoundary:** the whole open border through a naked edge, the outer one too, as
//!   one closed run.
//! - **DupMeshEdge:** the run of naked and unwelded edges through an edge, broken where it turns
//!   by the break angle or more (Rhino breaks at a right angle at 90 and not at a 45° bend), and
//!   where three such edges meet.
//!
//! Both run from the picked edge's lower-numbered point to its higher one, which is the direction
//! Rhino took in every case measured.

use crate::{Mesh, Point};
use std::collections::HashMap;

/// For each edge by place, the point numbers its faces use.
type EdgeUses = HashMap<(u32, u32), Vec<(u32, u32)>>;

/// The mesh's edges by place: each edge's ends as the lowest-numbered point at their places, and
/// for each one the point numbers its faces use.
fn edge_points(mesh: &Mesh) -> (Vec<u32>, EdgeUses) {
    let place = mesh.places();
    let mut edges = EdgeUses::new();
    for face in mesh.faces() {
        for (k, &a) in face.iter().enumerate() {
            let b = face[(k + 1) % face.len()];
            let (pa, pb) = (place[a as usize], place[b as usize]);
            if pa != pb {
                let key = (pa.min(pb), pa.max(pb));
                edges.entry(key).or_default().push((a.min(b), a.max(b)));
            }
        }
    }
    (place, edges)
}

/// The runs to follow: for each place, the places joined to it by a chosen edge.
fn neighbours(edges: impl Iterator<Item = (u32, u32)>) -> HashMap<u32, Vec<u32>> {
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for (a, b) in edges {
        next.entry(a).or_default().push(b);
        next.entry(b).or_default().push(a);
    }
    for list in next.values_mut() {
        list.sort_unstable();
    }
    next
}

fn angle(a: Point, b: Point, c: Point) -> f64 {
    let u: Point = std::array::from_fn(|i| b[i] - a[i]);
    let v: Point = std::array::from_fn(|i| c[i] - b[i]);
    let dot: f64 = (0..3).map(|i| u[i] * v[i]).sum();
    let length = |w: Point| w.iter().map(|x| x * x).sum::<f64>().sqrt();
    (dot / (length(u) * length(v))).clamp(-1.0, 1.0).acos()
}

/// The run on from `from` through `at`, place by place, while `go_on` allows it; stops back at
/// `start` when the run closes.
fn follow(
    next: &HashMap<u32, Vec<u32>>,
    (start, mut from, mut at): (u32, u32, u32),
    go_on: impl Fn(u32, u32, u32) -> bool,
) -> (Vec<u32>, bool) {
    let mut run = Vec::new();
    loop {
        if at == start {
            return (run, true);
        }
        let ways: Vec<u32> = next[&at].iter().copied().filter(|&w| w != from).collect();
        match ways[..] {
            [to] if go_on(from, at, to) => {
                run.push(at);
                (from, at) = (at, to);
            }
            _ => {
                run.push(at);
                return (run, false);
            }
        }
        if run.len() > next.len() {
            return (run, false);
        }
    }
}

impl Mesh {
    /// The open border through the naked edge between points `a` and `b`, as Rhino's
    /// DupMeshHoleBoundary: its points in order from the lower-numbered of the two, the first not
    /// repeated at the end. `None` when that edge is not naked or its border does not close.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-edge-runs
    pub fn hole_boundary(&self, a: u32, b: u32) -> Option<Vec<Point>> {
        let (place, edges) = edge_points(self);
        let (a, b) = (
            *place.get(a.min(b) as usize)?,
            *place.get(a.max(b) as usize)?,
        );
        let naked = |uses: &Vec<(u32, u32)>| uses.len() == 1;
        if !edges.get(&(a.min(b), a.max(b))).is_some_and(naked) {
            return None;
        }
        let next = neighbours(edges.iter().filter(|(_, u)| naked(u)).map(|(&k, _)| k));
        let (run, closed) = follow(&next, (a, a, b), |_, _, _| true);
        closed.then(|| {
            std::iter::once(a)
                .chain(run)
                .map(|v| self.vertices()[v as usize])
                .collect()
        })
    }

    /// The run of naked and unwelded edges through the edge between points `a` and `b`, as
    /// Rhino's DupMeshEdge: broken where it turns by `break_angle` (radians) or more, or where
    /// three such edges meet. Its points from one end to the other, and whether it closes (the
    /// first point then not repeated). `None` when that edge is welded inside the mesh.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-edge-runs
    pub fn edge_run(&self, a: u32, b: u32, break_angle: f64) -> Option<(Vec<Point>, bool)> {
        let (place, edges) = edge_points(self);
        let (a, b) = (
            *place.get(a.min(b) as usize)?,
            *place.get(a.max(b) as usize)?,
        );
        let open = |uses: &Vec<(u32, u32)>| uses.len() != 2 || uses[0] != uses[1];
        if !edges.get(&(a.min(b), a.max(b))).is_some_and(open) {
            return None;
        }
        let next = neighbours(edges.iter().filter(|(_, u)| open(u)).map(|(&k, _)| k));
        let p = |v: u32| self.vertices()[v as usize];
        let straight =
            |from: u32, at: u32, to: u32| angle(p(from), p(at), p(to)) < break_angle - 1e-9;
        let (ahead, closed) = follow(&next, (a, a, b), straight);
        if closed && straight(ahead[ahead.len() - 1], a, b) {
            let points = std::iter::once(a).chain(ahead).map(p).collect();
            return Some((points, true));
        }
        let (behind, _) = follow(&next, (b, b, a), |f, at, t| straight(f, at, t) && at != b);
        let mut run: Vec<u32> = behind.into_iter().rev().collect();
        run.extend(ahead);
        run.dedup();
        Some((run.into_iter().map(p).collect(), false))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// A 3 × 3 grid of unit quads at `x` along, without its middle face when `holed`.
    fn grid(holed: bool) -> Mesh {
        let points: Vec<Point> = (0..16)
            .map(|k| [f64::from(k % 4), f64::from(k / 4), 0.0])
            .collect();
        let mut faces = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                if holed && (i, j) == (1, 1) {
                    continue;
                }
                let a = j * 4 + i;
                faces.push(vec![a, a + 1, a + 5, a + 4]);
            }
        }
        Mesh::new(points, &faces).unwrap()
    }

    fn flat(points: &[Point]) -> Vec<[f64; 2]> {
        points.iter().map(|p| [p[0], p[1]]).collect()
    }

    #[test]
    fn a_hole_and_the_outer_border_are_rhinos() {
        let m = grid(true);
        let hole = m.hole_boundary(6, 5).unwrap();
        assert_eq!(
            flat(&hole),
            [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
        );
        let outer = m.hole_boundary(0, 1).unwrap();
        assert_eq!(outer.len(), 12);
        assert_eq!(
            flat(&outer[..5]),
            [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0], [3.0, 1.0]]
        );
        assert_eq!(outer[11], [0.0, 1.0, 0.0]);
        assert!(m.hole_boundary(1, 5).is_none(), "an edge inside");
    }

    #[test]
    fn an_edge_run_stops_at_a_right_angle_and_goes_on_at_45_degrees() {
        let m = grid(false);
        let (run, closed) = m.edge_run(0, 1, std::f64::consts::FRAC_PI_2).unwrap();
        assert!(!closed);
        assert_eq!(flat(&run), [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]]);
        let (all, closed) = m.edge_run(1, 2, std::f64::consts::PI).unwrap();
        assert!(closed);
        assert_eq!(all.len(), 12);
        assert!(m.edge_run(1, 5, 1.0).is_none(), "a welded edge inside");
        // Rhino's strip bent up by 45° keeps going.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0 + s, 0.0, s],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0 + s, 1.0, s],
        ];
        let faces = [[0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6]];
        let bent = Mesh::new(points, &faces).unwrap();
        let (run, _) = bent.edge_run(0, 1, std::f64::consts::FRAC_PI_2).unwrap();
        assert_eq!(run.len(), 4);
        assert_eq!(run[3], [2.0 + s, 0.0, s]);
    }

    #[test]
    fn an_unwelded_seam_is_an_edge_run() {
        // Two quads side by side with their own points along x = 1.
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        let m = Mesh::new(points, &[[0, 1, 2, 3], [4, 5, 6, 7]]).unwrap();
        let (run, closed) = m.edge_run(1, 2, std::f64::consts::FRAC_PI_2).unwrap();
        assert!(!closed);
        assert_eq!(flat(&run), [[1.0, 0.0], [1.0, 1.0]]);
    }
}
