//! Rooms from walls. The walls' outlines are laid over one another: where their edges cross or
//! meet, they are cut there, and the faces of the plan they make are traced. A face is free when no
//! wall holds it, and the room a point is in is the smallest free face holding the point. Walls
//! joined at their corners, or overlapping, give one room, so a room with four separate walls has
//! no single outline of its own and is found this way.

use crate::spaces::{area, holds};
use curva_kernel::Point;
use std::collections::{BTreeMap, BTreeSet};

type Xy = [f64; 2];

/// Points closer than this, in the model's units, are the same point.
const SNAP: f64 = 1e-6;

fn xy(p: Point) -> Xy {
    [p[0], p[1]]
}

fn key(p: Xy) -> (i64, i64) {
    ((p[0] / SNAP).round() as i64, (p[1] / SNAP).round() as i64)
}

/// The index of point `p`, made a new node when it is not one yet.
fn node(nodes: &mut BTreeMap<(i64, i64), usize>, positions: &mut Vec<Xy>, p: Xy) -> usize {
    *nodes.entry(key(p)).or_insert_with(|| {
        positions.push(p);
        positions.len() - 1
    })
}

/// Where the crossing of segments `ab` and `cd` is, if they cross.
fn crossing(a: Xy, b: Xy, c: Xy, d: Xy) -> Option<Xy> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1e-12 {
        return None;
    }
    let qp = [c[0] - a[0], c[1] - a[1]];
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u))
        .then(|| [a[0] + r[0] * t, a[1] + r[1] * t])
}

/// Where `p` lies on segment `ab`, as a share of its length, when it does.
fn on_segment(a: Xy, b: Xy, p: Xy) -> Option<f64> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    if len2 == 0.0 {
        return None;
    }
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let q = [a[0] + d[0] * t, a[1] + d[1] * t];
    let off2 = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
    (off2 <= SNAP * SNAP).then_some(t)
}

/// The direction of `p` seen from `o`.
fn angle(o: Xy, p: Xy) -> f64 {
    (p[1] - o[1]).atan2(p[0] - o[0])
}

/// The area of a cycle of nodes, positive when it runs counter-clockwise.
fn signed_area(cycle: &[usize], positions: &[Xy]) -> f64 {
    let n = cycle.len();
    (0..n)
        .map(|i| {
            let p = positions[cycle[i]];
            let q = positions[cycle[(i + 1) % n]];
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        / 2.0
}

/// The smallest free room of the plan that holds `at`, from closed flat outlines of walls (each as
/// ordered points in one plane). `None` when `at` is in no free face: in a wall, or outside all of
/// them.
#[must_use]
pub fn free_face(outlines: &[Vec<Point>], at: Point) -> Option<Vec<Point>> {
    let z = at[2];
    let mut edges: Vec<(Xy, Xy)> = Vec::new();
    for outline in outlines.iter().filter(|o| o.len() >= 3) {
        for (p, q) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            edges.push((xy(*p), xy(*q)));
        }
    }
    // Every end, and every crossing, is a place where the plan's edges meet.
    let mut meets: Vec<Xy> = edges.iter().flat_map(|(a, b)| [*a, *b]).collect();
    for i in 0..edges.len() {
        for j in i + 1..edges.len() {
            if let Some(x) = crossing(edges[i].0, edges[i].1, edges[j].0, edges[j].1) {
                meets.push(x);
            }
        }
    }
    // Cut each edge at every meeting point on it, and link its pieces.
    let mut nodes = BTreeMap::new();
    let mut positions: Vec<Xy> = Vec::new();
    let mut links: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (a, b) in &edges {
        let mut along: Vec<(f64, Xy)> = vec![(0.0, *a), (1.0, *b)];
        for m in &meets {
            if let Some(t) = on_segment(*a, *b, *m) {
                along.push((t, *m));
            }
        }
        along.sort_by(|x, y| x.0.total_cmp(&y.0));
        for pair in along.windows(2) {
            let u = node(&mut nodes, &mut positions, pair[0].1);
            let v = node(&mut nodes, &mut positions, pair[1].1);
            if u != v {
                links.insert((u.min(v), u.max(v)));
            }
        }
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); positions.len()];
    for (u, v) in &links {
        adj[*u].push(*v);
        adj[*v].push(*u);
    }
    for (u, list) in adj.iter_mut().enumerate() {
        let o = positions[u];
        list.sort_by(|a, b| angle(o, positions[*a]).total_cmp(&angle(o, positions[*b])));
    }
    // Trace every face: from each edge, turn at each node to the next edge clockwise.
    let mut used: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    for u in 0..positions.len() {
        for &v in &adj[u] {
            if used.contains(&(u, v)) {
                continue;
            }
            let mut cycle = Vec::new();
            let (mut a, mut b) = (u, v);
            loop {
                used.insert((a, b));
                cycle.push(a);
                let list = &adj[b];
                let Some(k) = list.iter().position(|&x| x == a) else {
                    break;
                };
                let next = list[(k + list.len() - 1) % list.len()];
                a = b;
                b = next;
                if (a, b) == (u, v) || used.contains(&(a, b)) {
                    break;
                }
            }
            // Bounded faces run counter-clockwise; the outside of the plan does not.
            if signed_area(&cycle, &positions) > 0.0 {
                faces.push(cycle);
            }
        }
    }
    let mut best: Option<(f64, Vec<Point>)> = None;
    for cycle in faces {
        let pts: Vec<Point> = cycle
            .iter()
            .map(|&i| [positions[i][0], positions[i][1], z])
            .collect();
        // A point just inside the face, beside its first edge.
        let (p, q) = (pts[0], pts[1]);
        let len = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
        if len == 0.0 {
            continue;
        }
        let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        let inside = [
            mid[0] - (q[1] - p[1]) / len * len * 1e-3,
            mid[1] + (q[0] - p[0]) / len * len * 1e-3,
            z,
        ];
        if outlines.iter().any(|wall| holds(wall, inside)) {
            continue;
        }
        if !holds(&pts, at) {
            continue;
        }
        let a = area(&pts);
        let better = match &best {
            None => true,
            Some((smallest, _)) => a < *smallest,
        };
        if better {
            best = Some((a, pts));
        }
    }
    best.map(|(_, pts)| pts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
    }

    /// Four walls of 2 thick around a 10 by 10 plan, each overlapping its neighbours at the corners.
    fn ring() -> Vec<Vec<Point>> {
        vec![
            rect(0.0, 0.0, 10.0, 2.0),
            rect(0.0, 8.0, 10.0, 10.0),
            rect(0.0, 0.0, 2.0, 10.0),
            rect(8.0, 0.0, 10.0, 10.0),
        ]
    }

    #[test]
    fn a_room_with_four_separate_walls_is_the_face_they_enclose() {
        let room = free_face(&ring(), [5.0, 5.0, 0.0]).expect("a room");
        assert!((area(&room) - 36.0).abs() < 1e-6, "{}", area(&room));
    }

    #[test]
    fn a_partition_splits_the_room_in_two() {
        let mut walls = ring();
        walls.push(rect(4.9, 0.0, 5.1, 10.0));
        let left = free_face(&walls, [3.0, 5.0, 0.0]).expect("a room");
        assert!((area(&left) - 17.4).abs() < 1e-6, "{}", area(&left));
    }

    #[test]
    fn a_door_closes_the_gap_between_two_rooms() {
        // A partition with a door-sized gap between y 4 and y 6: the two rooms run into one.
        let mut walls = ring();
        walls.push(rect(4.9, 0.0, 5.1, 4.0));
        walls.push(rect(4.9, 6.0, 5.1, 10.0));
        let open = free_face(&walls, [3.0, 5.0, 0.0]).expect("a room");
        // The interior is 36, less the two stubs of partition (0.2 by 2 each): 35.2.
        assert!((area(&open) - 35.2).abs() < 1e-6, "leaks: {}", area(&open));
        // The door, as a closed leaf across the gap, keeps the rooms apart.
        walls.push(rect(4.9, 4.0, 5.1, 6.0));
        let closed = free_face(&walls, [3.0, 5.0, 0.0]).expect("a room");
        assert!((area(&closed) - 17.4).abs() < 1e-6, "{}", area(&closed));
    }

    #[test]
    fn a_point_in_a_wall_or_outside_gets_no_room() {
        assert!(free_face(&ring(), [1.0, 5.0, 0.0]).is_none());
        assert!(free_face(&ring(), [20.0, 20.0, 0.0]).is_none());
    }
}
