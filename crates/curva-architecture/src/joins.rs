//! Which wall objects meet, so they are built together and OPO joins them at their corners and
//! T junctions (OPO decision 0026), though each is an object of its own.

use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;
use std::collections::BTreeSet;

/// A box, lowest and highest corners.
pub(crate) type Bounds = (Point, Point);

/// Every wall object with a path of at least two points, by id.
pub(crate) fn walls(doc: &Document) -> Vec<(u64, Vec<Point>)> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| {
            let wall = doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE)?;
            let path = wall.inputs.get(PATH).filter(|p| p.len() >= 2)?;
            Some((o.id, path.clone()))
        })
        .collect()
}

/// A path's two ends.
fn ends(path: &[Point]) -> [Point; 2] {
    [path[0], path[path.len() - 1]]
}

/// Whether `p` lies on `path` within `tol`: in plan, at the path's height.
fn on_path(p: Point, path: &[Point], tol: f64) -> bool {
    path.windows(2).any(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let length_squared = d[0] * d[0] + d[1] * d[1];
        let to = [p[0] - a[0], p[1] - a[1]];
        let t = if length_squared > 0.0 {
            ((to[0] * d[0] + to[1] * d[1]) / length_squared).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let gap = (to[0] - d[0] * t).hypot(to[1] - d[1] * t);
        gap <= tol && (p[2] - (a[2] + (b[2] - a[2]) * t)).abs() <= tol
    })
}

/// Whether two walls meet: an end of one on the other.
fn meet(a: &[Point], b: &[Point], tol: f64) -> bool {
    ends(a).iter().any(|p| on_path(*p, b, tol)) || ends(b).iter().any(|p| on_path(*p, a, tol))
}

/// The walls that wall `id` meets itself, by id.
pub(crate) fn joined(doc: &Document, id: u64, tol: f64) -> Vec<u64> {
    let path = |id: u64| {
        let wall = doc.opo_object(id).filter(|w| w.opo_type == WALL_TYPE)?;
        wall.inputs.get(PATH).filter(|p| p.len() >= 2)
    };
    let Some(own) = path(id) else {
        return Vec::new();
    };
    let others = doc.state().objects.iter().map(|o| o.id);
    others
        .filter(|other| *other != id)
        .filter(|other| path(*other).is_some_and(|theirs| meet(own, theirs, tol)))
        .collect()
}

fn inside(p: Point, (lo, hi): Bounds, tol: f64) -> bool {
    (0..3).all(|k| p[k] >= lo[k] - tol && p[k] <= hi[k] + tol)
}

/// The walls to build together, in groups that meet: each group holding one of `seeds`, or a wall
/// with an end where a seed's copy stood before (`was`), so a wall moved away from another lets go
/// of its corner. Groups are whole: building part of one would undo the joins of the rest.
pub(crate) fn groups(
    all: &[(u64, Vec<Point>)],
    seeds: &BTreeSet<u64>,
    was: &[Bounds],
    tol: f64,
) -> Vec<Vec<u64>> {
    let mut group: Vec<usize> = (0..all.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            if meet(&all[i].1, &all[j].1, tol) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a.max(b)] = a.min(b);
            }
        }
    }
    let wanted: BTreeSet<usize> = (0..all.len())
        .filter(|&i| {
            seeds.contains(&all[i].0)
                || ends(&all[i].1)
                    .iter()
                    .any(|p| was.iter().any(|b| inside(*p, *b, tol)))
        })
        .map(|i| root(&mut group, i))
        .collect();
    wanted
        .into_iter()
        .map(|r| {
            (0..all.len())
                .filter(|&i| root(&mut group, i) == r)
                .map(|i| all[i].0)
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(id: u64, a: [f64; 2], b: [f64; 2]) -> (u64, Vec<Point>) {
        (id, vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]])
    }

    #[test]
    fn walls_meeting_at_corners_and_tees_go_together() {
        let all = [
            wall(1, [0.0, 0.0], [5000.0, 0.0]),
            // A corner at the end of 1.
            wall(2, [5000.0, 0.0], [5000.0, 4000.0]),
            // A T onto the middle of 1.
            wall(3, [2000.0, 0.0], [2000.0, -3000.0]),
            // On its own.
            wall(4, [0.0, 9000.0], [3000.0, 9000.0]),
        ];
        let seeds = BTreeSet::from([2]);
        assert_eq!(groups(&all, &seeds, &[], 1.0), vec![vec![1, 2, 3]]);
        let seeds = BTreeSet::from([4, 3]);
        assert_eq!(groups(&all, &seeds, &[], 1.0), vec![vec![1, 2, 3], vec![4]]);
    }

    #[test]
    fn a_wall_moved_away_takes_its_old_neighbour_along() {
        let all = [
            wall(1, [0.0, 0.0], [5000.0, 0.0]),
            // 2 used to stand from (5000, 0) up; it was moved far off.
            wall(2, [9000.0, 9000.0], [9000.0, 13000.0]),
        ];
        let was = [([4885.0, -115.0, 0.0], [5115.0, 4000.0, 2700.0])];
        let seeds = BTreeSet::from([2]);
        assert_eq!(groups(&all, &seeds, &was, 1.0), vec![vec![1], vec![2]]);
    }

    #[test]
    fn walls_at_other_heights_do_not_meet() {
        let mut upstairs = wall(2, [5000.0, 0.0], [5000.0, 4000.0]);
        for p in &mut upstairs.1 {
            p[2] = 3000.0;
        }
        let all = [wall(1, [0.0, 0.0], [5000.0, 0.0]), upstairs];
        let seeds = BTreeSet::from([1]);
        assert_eq!(groups(&all, &seeds, &[], 1.0), vec![vec![1]]);
    }
}
