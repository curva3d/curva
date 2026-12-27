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

/// A wall that moves: its path before, and as it stands once moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Mover {
    /// The wall that moves.
    pub id: u64,
    /// Its path before the move.
    pub old: Vec<Point>,
    /// Its path after the move.
    pub new: Vec<Point>,
}

/// What a move or a corner drag does to the walls joined to the moved ones.
#[derive(Debug, Default, PartialEq)]
pub struct Followers {
    /// Joined walls that follow, with their new paths.
    pub walls: Vec<(u64, Vec<Point>)>,
    /// Joined walls that stay where they are, and are counted: locked, met mid-wall by a line that
    /// cannot be followed, with no meeting point within reason, or one that would collapse.
    pub apart: Vec<u64>,
    /// The moved walls with their final paths: each end that takes a corner with a following wall
    /// is set there. Every moved wall is listed, whether or not its ends changed.
    pub ends: Vec<(u64, Vec<Point>)>,
}

/// The plan (x, y) of a point.
fn plan(p: Point) -> [f64; 2] {
    [p[0], p[1]]
}

/// The distance between two plan points.
fn plan_distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The distance from plan point `p` to the segment `a`-`b`.
fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 <= 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    };
    plan_distance(p, [a[0] + t * d[0], a[1] + t * d[1]])
}

/// Where the line through `o` and `e` crosses the line through `a` and `b`, in plan. None when
/// they are parallel, to within a millionth of the lines' lengths' product.
fn crossing(o: [f64; 2], e: [f64; 2], a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let d1 = [e[0] - o[0], e[1] - o[1]];
    let d2 = [b[0] - a[0], b[1] - a[1]];
    let cross = d1[0] * d2[1] - d1[1] * d2[0];
    let scale = plan_distance(o, e) * plan_distance(a, b);
    if scale <= 0.0 || cross.abs() <= 1e-6 * scale {
        return None;
    }
    let w = [a[0] - o[0], a[1] - o[1]];
    let t = (w[0] * d2[1] - w[1] * d2[0]) / cross;
    Some([o[0] + t * d1[0], o[1] + t * d1[1]])
}

/// The moved wall, and the segment of its old path, that plan point `p` meets, if any.
fn met(p: Point, old: &[(u64, Vec<Point>)]) -> Option<(u64, usize)> {
    old.iter().find_map(|(id, path)| {
        path.windows(2)
            .position(|w| distance_to_segment(plan(p), plan(w[0]), plan(w[1])) <= FOLLOW_TOL)
            .map(|seg| (*id, seg))
    })
}

/// Whether plan point `p` lies on the line through `o` and `e`, to within the follow tolerance.
fn on_line(p: Point, o: Point, e: Point) -> bool {
    let len = plan_distance(plan(o), plan(e));
    if len <= 0.0 {
        return false;
    }
    let d = [e[0] - o[0], e[1] - o[1]];
    let cross = (p[0] - o[0]) * d[1] - (p[1] - o[1]) * d[0];
    (cross / len).abs() <= FOLLOW_TOL
}

/// The end of a moved wall's old path that `p` is at, when segment `seg` starts or ends there.
fn end_of(old: &[Point], seg: usize, p: Point) -> Option<usize> {
    if seg == 0 && plan_distance(plan(old[0]), plan(p)) <= FOLLOW_TOL {
        return Some(0);
    }
    if seg + 2 == old.len() && plan_distance(plan(old[seg + 1]), plan(p)) <= FOLLOW_TOL {
        return Some(old.len() - 1);
    }
    None
}

/// `p` moved by `by`.
fn shifted(p: Point, by: Point) -> Point {
    std::array::from_fn(|k| p[k] + by[k])
}

/// The one corner rule, used by a move and by a corner drag, so the two cannot drift apart. The
/// moved walls are given with their paths before and after; the other walls are given with their
/// paths and whether they are locked.
///
/// A joined end of a neighbour is set where the neighbour's own line, through its adjacent point
/// and its end, crosses the moved wall's new line: the neighbour is lengthened or shortened along
/// its own line, so it keeps its direction. When the two lines are parallel, the neighbour's end
/// follows the moved wall's corner point if that point lies on the neighbour's own line (the wall
/// moved along its length); beside the line, the neighbour stays apart, since following would turn
/// it. A moved wall's own end that meets such a neighbour
/// is set on its new line at the same corner, so the join holds. A neighbour met mid-wall (a T)
/// keeps its direction and ends on the moved wall's new line.
///
/// A neighbour stays where it is, and is counted, when it is locked, when the corner lies further
/// than twice its length from its old end, when it would collapse, when it is met mid-wall by a
/// line that cannot be followed, or when its corner clashes with another's at the same moved end.
/// A neighbour met at two moved walls is taken with the first one it meets.
pub fn corner_rule(movers: &[Mover], neighbours: &[(u64, Vec<Point>, bool)]) -> Followers {
    let old: Vec<(u64, Vec<Point>)> = movers.iter().map(|m| (m.id, m.old.clone())).collect();
    let mut out = Followers::default();
    // Corners of the moved walls' ends: (moved wall, end index, point).
    let mut corners: Vec<(u64, usize, Point)> = Vec::new();
    for (id, path, locked) in neighbours {
        let last = path.len() - 1;
        let touching: Vec<usize> = [0, last]
            .into_iter()
            .filter(|&i| met(path[i], &old).is_some())
            .collect();
        if touching.is_empty() {
            continue;
        }
        let mut new = path.clone();
        let mut taken: Vec<(u64, usize, Point)> = Vec::new();
        let mut stays = *locked;
        for i in touching {
            if stays {
                break;
            }
            let Some((m, seg)) = met(path[i], &old) else {
                continue;
            };
            let Some(mover) = movers.iter().find(|x| x.id == m) else {
                continue;
            };
            let a = mover.new[seg];
            let b = mover.new[seg + 1];
            let contact = end_of(&mover.old, seg, path[i]);
            let adj = if i == 0 { path[1] } else { path[last - 1] };
            let corner: Point = match crossing(plan(adj), plan(path[i]), plan(a), plan(b)) {
                Some(q) => {
                    if plan_distance(q, plan(path[i])) > 2.0 * length_of(path) {
                        stays = true;
                        break;
                    }
                    [q[0], q[1], a[2]]
                }
                None => match contact {
                    Some(e) if on_line(mover.new[e], adj, path[i]) => mover.new[e],
                    _ => {
                        stays = true;
                        break;
                    }
                },
            };
            new[i] = corner;
            if let Some(e) = contact {
                let clash = corners.iter().chain(taken.iter()).any(|(cm, ce, cq)| {
                    *cm == m && *ce == e && plan_distance(plan(*cq), plan(corner)) > FOLLOW_TOL
                });
                if clash {
                    stays = true;
                    break;
                }
                taken.push((m, e, corner));
            }
        }
        if stays || length_of(&new) <= FOLLOW_TOL {
            out.apart.push(*id);
        } else {
            out.walls.push((*id, new));
            corners.extend(taken);
        }
    }
    for mover in movers {
        let mut path = mover.new.clone();
        for (cm, end, q) in &corners {
            if *cm == mover.id {
                let index = if *end == 0 { 0 } else { path.len() - 1 };
                path[index] = *q;
            }
        }
        out.ends.push((mover.id, path));
    }
    out
}

/// The walls other than `skip`, with their paths and whether they are locked.
fn neighbours_of(doc: &Document, skip: &[u64]) -> Vec<(u64, Vec<Point>, bool)> {
    walls(doc)
        .into_iter()
        .filter(|(id, _)| !skip.contains(id))
        .map(|(id, path)| {
            let locked = doc.state().object(id).is_some_and(|o| o.locked);
            (id, path, locked)
        })
        .collect()
}

/// The effect of moving the walls `moved` by `by`, with the corner rule applied to the walls
/// joined to them.
pub fn following_walls(doc: &Document, moved: &[u64], by: Point) -> Followers {
    let movers: Vec<Mover> = walls(doc)
        .into_iter()
        .filter(|(id, _)| moved.contains(id))
        .map(|(id, old)| Mover {
            id,
            new: old.iter().map(|p| shifted(*p, by)).collect(),
            old,
        })
        .collect();
    let skip: Vec<u64> = movers.iter().map(|m| m.id).collect();
    corner_rule(&movers, &neighbours_of(doc, &skip))
}

/// The effect of dragging the corner at `from` to `to`: every wall ending there goes to `to`, as
/// the corner drag always did, and the corner rule applies to the walls joined to them. A locked
/// wall at the corner stays and is counted. Empty when no wall ends at `from`.
pub fn corner_drag(doc: &Document, from: Point, to: Point) -> Followers {
    let mut movers = Vec::new();
    for (id, old) in walls(doc) {
        // A locked wall at the corner stays, and is counted by the rule as a neighbour.
        if doc.state().object(id).is_some_and(|o| o.locked) {
            continue;
        }
        let last = old.len() - 1;
        let index = if plan_distance(plan(old[0]), plan(from)) <= FOLLOW_TOL {
            0
        } else if plan_distance(plan(old[last]), plan(from)) <= FOLLOW_TOL {
            last
        } else {
            continue;
        };
        let mut new = old.clone();
        new[index] = to;
        movers.push(Mover { id, old, new });
    }
    if movers.is_empty() {
        return Followers::default();
    }
    let skip: Vec<u64> = movers.iter().map(|m| m.id).collect();
    corner_rule(&movers, &neighbours_of(doc, &skip))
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
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert!(f.apart.is_empty());
        assert_eq!(
            f.walls,
            vec![(b, vec![[5000.0, 1000.0, 0.0], [5000.0, 4000.0, 0.0]])]
        );
        // The moved wall takes the same corner at its own end.
        assert_eq!(
            f.ends,
            vec![(a, vec![[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]])]
        );
        assert_eq!(path_of(&doc, b)[0], [5000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_corner_end_follows_a_moved_wall_in_metres() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5.0, 0.0, 0.0], [5.0, 4.0, 0.0]]);
        let f = following_walls(&doc, &[a], [0.0, 1.0, 0.0]);
        assert_eq!(f.walls, vec![(b, vec![[5.0, 1.0, 0.0], [5.0, 4.0, 0.0]])]);
    }

    #[test]
    fn a_t_stem_moves_its_end_with_the_wall_it_stands_on() {
        let mut doc = Document::default();
        let through = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let stem = wall_object(&mut doc, vec![[2000.0, 0.0, 0.0], [2000.0, -3000.0, 0.0]]);
        let f = following_walls(&doc, &[through], [0.0, 1000.0, 0.0]);
        assert!(f.apart.is_empty());
        // Met mid-wall, so the moved wall keeps its ends: it is only translated.
        assert_near(&f.ends[0].1, &[[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]]);
        assert_eq!(f.walls.len(), 1);
        assert_eq!(f.walls[0].0, stem);
        // The stem keeps its direction: it still runs straight down from the moved wall.
        assert_near(
            &f.walls[0].1,
            &[[2000.0, 1000.0, 0.0], [2000.0, -3000.0, 0.0]],
        );
    }

    #[test]
    fn a_neighbour_that_would_collapse_stays_put_and_is_left_apart() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        // Its other end is where the first wall's end goes when moved up by 1000.
        let short = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 1000.0, 0.0]]);
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert!(f.walls.is_empty());
        assert_near(&f.ends[0].1, &[[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]]);
        assert_eq!(f.apart, vec![short]);
        assert_eq!(path_of(&doc, short)[0], [5000.0, 0.0, 0.0]);
    }

    /// Checks that each point of `actual` is within a micron of the one in `expected`.
    fn assert_near(actual: &[Point], expected: &[Point]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} != {expected:?}");
        for (x, y) in actual.iter().zip(expected) {
            for k in 0..3 {
                assert!((x[k] - y[k]).abs() < 1e-6, "{actual:?} != {expected:?}");
            }
        }
    }

    /// Every wall as it stands after the move: the followers' and moved walls' new paths, and the
    /// rest as they were.
    fn applied(doc: &Document, f: &Followers) -> Vec<(u64, Vec<Point>)> {
        walls(doc)
            .into_iter()
            .map(|(id, path)| {
                let new = f
                    .walls
                    .iter()
                    .chain(f.ends.iter())
                    .find(|(x, _)| *x == id)
                    .map_or(path, |(_, p)| p.clone());
                (id, new)
            })
            .collect()
    }

    /// Four walls around a rectangle of `w` by `h`: bottom, right, top and left, in that order.
    fn rectangle(doc: &mut Document, w: f64, h: f64) -> [u64; 4] {
        [
            wall_object(doc, vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0]]),
            wall_object(doc, vec![[w, 0.0, 0.0], [w, h, 0.0]]),
            wall_object(doc, vec![[w, h, 0.0], [0.0, h, 0.0]]),
            wall_object(doc, vec![[0.0, h, 0.0], [0.0, 0.0, 0.0]]),
        ]
    }

    #[test]
    fn a_rectangle_with_one_side_moved_stays_a_rectangle_in_millimetres() {
        let mut doc = Document::default();
        let [bottom, right, _top, left] = rectangle(&mut doc, 8000.0, 6000.0);
        let f = following_walls(&doc, &[bottom], [300.0, 500.0, 0.0]);
        assert!(f.apart.is_empty());
        // The moved side is only lifted: both its ends slide along their own sides' lines.
        let moved = applied(&doc, &f);
        let get = |id: u64| moved.iter().find(|(x, _)| *x == id).unwrap().1.clone();
        assert_near(&get(bottom), &[[0.0, 500.0, 0.0], [8000.0, 500.0, 0.0]]);
        assert_near(&get(left), &[[0.0, 6000.0, 0.0], [0.0, 500.0, 0.0]]);
        assert_near(&get(right), &[[8000.0, 500.0, 0.0], [8000.0, 6000.0, 0.0]]);
    }

    #[test]
    fn a_rectangle_with_one_side_moved_stays_a_rectangle_in_metres() {
        let mut doc = Document::default();
        let [bottom, right, _top, left] = rectangle(&mut doc, 8.0, 6.0);
        let f = following_walls(&doc, &[bottom], [0.3, 0.5, 0.0]);
        assert!(f.apart.is_empty());
        let moved = applied(&doc, &f);
        let get = |id: u64| moved.iter().find(|(x, _)| *x == id).unwrap().1.clone();
        assert_near(&get(bottom), &[[0.0, 0.5, 0.0], [8.0, 0.5, 0.0]]);
        assert_near(&get(left), &[[0.0, 6.0, 0.0], [0.0, 0.5, 0.0]]);
        assert_near(&get(right), &[[8.0, 0.5, 0.0], [8.0, 6.0, 0.0]]);
    }

    #[test]
    fn a_neighbour_parallel_beside_the_moved_wall_stays_apart_and_is_counted() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let same_line = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]]);
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        // The corner point (5000, 1000) is beside the neighbour's line, so following would turn it.
        assert!(f.walls.is_empty());
        assert_eq!(f.apart, vec![same_line]);
    }

    #[test]
    fn a_neighbour_parallel_along_its_length_follows_the_corner_point() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]]);
        // Moved along its own length, so the corner point is on b's line and b follows it.
        let f = following_walls(&doc, &[a], [1000.0, 0.0, 0.0]);
        assert!(f.apart.is_empty());
        assert_near(&f.walls[0].1, &[[6000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]]);
        assert_eq!(f.walls[0].0, b);
    }

    #[test]
    fn a_shared_corner_drag_moves_every_wall_ending_there_to_the_cursor() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
        let f = corner_drag(&doc, [5000.0, 0.0, 0.0], [5500.0, 500.0, 0.0]);
        assert!(f.apart.is_empty());
        assert!(f.walls.is_empty());
        assert_eq!(
            f.ends,
            vec![
                (a, vec![[0.0, 0.0, 0.0], [5500.0, 500.0, 0.0]]),
                (b, vec![[5500.0, 500.0, 0.0], [5000.0, 4000.0, 0.0]]),
            ]
        );
    }

    #[test]
    fn a_t_stem_on_a_dragged_wall_meets_its_new_line_where_they_cross() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let stem = wall_object(&mut doc, vec![[2000.0, 0.0, 0.0], [2000.0, -3000.0, 0.0]]);
        let f = corner_drag(&doc, [5000.0, 0.0, 0.0], [5500.0, 500.0, 0.0]);
        // The dragged wall now runs from (0, 0) to (5500, 500); the stem's line is x = 2000, so
        // they meet at y = 500 * 2000 / 5500, and the stem keeps its direction.
        let meet = 500.0 * 2000.0 / 5500.0;
        assert!(f.apart.is_empty());
        assert_eq!(f.ends[0].0, a);
        assert_near(
            &f.walls[0].1,
            &[[2000.0, meet, 0.0], [2000.0, -3000.0, 0.0]],
        );
        assert_eq!(f.walls[0].0, stem);
    }

    #[test]
    fn a_locked_neighbour_of_a_dragged_corner_stays_and_the_walls_still_move() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
        doc.lock(&[b]);
        let f = corner_drag(&doc, [5000.0, 0.0, 0.0], [5500.0, 500.0, 0.0]);
        assert!(f.walls.is_empty());
        assert_eq!(f.apart, vec![b]);
        assert_eq!(
            f.ends,
            vec![(a, vec![[0.0, 0.0, 0.0], [5500.0, 500.0, 0.0]])]
        );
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
