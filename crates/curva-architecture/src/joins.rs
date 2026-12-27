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

/// How close an end must lie to a moved wall's path to follow it, and how short a path may get
/// before it is taken to have collapsed. Absolute, in the model's unit, so it holds for millimetres
/// and metres alike, where a join is made at the build's own tolerance.
const FOLLOW_TOL: f64 = 1e-6;

/// The length of a path in the model's unit.
fn length_of(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|w| {
            (0..3)
                .map(|k| (w[1][k] - w[0][k]).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .sum()
}

/// The paths the walls `moved` drag along when they are moved by `by`, and the walls left apart.
/// A wall with an end on a moved wall's path moves that end by `by`, so the join holds, and a
/// wall standing on a moved wall's middle (a T) moves its end with it. A wall whose path would
/// collapse to nothing as a result stays where it is: its id is in the second list, and its join
/// is lost. Walls that are moved themselves are not changed here.
pub fn following_walls(
    doc: &Document,
    moved: &[u64],
    by: Point,
) -> (Vec<(u64, Vec<Point>)>, Vec<u64>) {
    let all = walls(doc);
    let before: Vec<&Vec<Point>> = all
        .iter()
        .filter(|(id, _)| moved.contains(id))
        .map(|(_, path)| path)
        .collect();
    let mut follow = Vec::new();
    let mut apart = Vec::new();
    for (id, path) in all.iter().filter(|(id, _)| !moved.contains(id)) {
        let last = path.len() - 1;
        let touching: Vec<usize> = [0, last]
            .into_iter()
            .filter(|&i| before.iter().any(|old| on_path(path[i], old, FOLLOW_TOL)))
            .collect();
        if touching.is_empty() {
            continue;
        }
        let mut new = path.clone();
        for i in touching {
            new[i] = std::array::from_fn(|k| path[i][k] + by[k]);
        }
        if length_of(&new) <= FOLLOW_TOL {
            apart.push(*id);
        } else {
            follow.push((*id, new));
        }
    }
    (follow, apart)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall object with the path given, as the document keeps it.
    fn wall_object(doc: &mut Document, path: Vec<Point>) -> u64 {
        let mut object = curva_document::opo::OpoObject::new(WALL_TYPE);
        object.inputs.insert(PATH.to_owned(), path);
        doc.add_opo(object)
    }

    fn path_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id).unwrap().inputs[PATH].clone()
    }

    #[test]
    fn a_corner_end_follows_a_moved_wall_in_millimetres() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
        let (follow, apart) = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert!(apart.is_empty());
        assert_eq!(
            follow,
            vec![(b, vec![[5000.0, 1000.0, 0.0], [5000.0, 4000.0, 0.0]])]
        );
        assert_eq!(path_of(&doc, b)[0], [5000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_corner_end_follows_a_moved_wall_in_metres() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5.0, 0.0, 0.0], [5.0, 4.0, 0.0]]);
        let (follow, _) = following_walls(&doc, &[a], [0.0, 1.0, 0.0]);
        assert_eq!(follow, vec![(b, vec![[5.0, 1.0, 0.0], [5.0, 4.0, 0.0]])]);
    }

    #[test]
    fn a_t_stem_moves_its_end_with_the_wall_it_stands_on() {
        let mut doc = Document::default();
        let through = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let stem = wall_object(&mut doc, vec![[2000.0, 0.0, 0.0], [2000.0, -3000.0, 0.0]]);
        let (follow, apart) = following_walls(&doc, &[through], [0.0, 1000.0, 0.0]);
        assert!(apart.is_empty());
        assert_eq!(
            follow,
            vec![(stem, vec![[2000.0, 1000.0, 0.0], [2000.0, -3000.0, 0.0]])]
        );
    }

    #[test]
    fn a_neighbour_that_would_collapse_stays_put_and_is_left_apart() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        // Its other end is where the first wall's end goes when moved up by 1000.
        let short = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 1000.0, 0.0]]);
        let (follow, apart) = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert!(follow.is_empty());
        assert_eq!(apart, vec![short]);
        assert_eq!(path_of(&doc, short)[0], [5000.0, 0.0, 0.0]);
    }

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
