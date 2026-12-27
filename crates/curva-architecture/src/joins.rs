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

/// Whether `p` lies on the segment `a`-`b` within `tol`: in plan, and at the segment's height.
fn on_segment(p: Point, a: Point, b: Point, tol: f64) -> bool {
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
}

/// Whether `p` lies on `path` within `tol`: in plan, at the path's height.
fn on_path(p: Point, path: &[Point], tol: f64) -> bool {
    path.windows(2).any(|w| on_segment(p, w[0], w[1], tol))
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

/// How near, in millimetres, two walls must come to meet, and how near a follower's corner must lie
/// to the corner its moved wall takes. This one join tolerance serves both the meeting check and
/// the follow check. It is turned into the model's unit by dividing by the unit's millimetres, so
/// it is a millimetre in a millimetre model and in a metre model alike.
pub(crate) const TOUCHING: f64 = 1.0;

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

/// What moving some walls does to the walls joined to them.
#[derive(Debug, Default, PartialEq)]
pub struct Followers {
    /// Joined walls that follow, with their new paths.
    pub walls: Vec<(u64, Vec<Point>)>,
    /// Joined walls that stay where they are, and are counted: locked, parallel to the moved wall
    /// or with no meeting point within reason, or one that would collapse.
    pub apart: Vec<u64>,
    /// Moved walls whose end takes a corner with a following wall, with their new paths.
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

/// Where the line through `o` and `e` crosses the line through `a` and `b`, in plan. None when
/// they are parallel.
fn crossing(o: [f64; 2], e: [f64; 2], a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let d1 = [e[0] - o[0], e[1] - o[1]];
    let d2 = [b[0] - a[0], b[1] - a[1]];
    let cross = d1[0] * d2[1] - d1[1] * d2[0];
    let scale = plan_distance(o, e) * plan_distance(a, b);
    if scale <= 0.0 || cross.abs() <= 1e-9 * scale {
        return None;
    }
    let w = [a[0] - o[0], a[1] - o[1]];
    let t = (w[0] * d2[1] - w[1] * d2[0]) / cross;
    Some([o[0] + t * d1[0], o[1] + t * d1[1]])
}

/// The moved wall, and the segment of its old path, that point `p` meets within `tol`, if any. A
/// wall at another height is not met: the same plan position on another storey is not a corner.
fn met(p: Point, old: &[(u64, Vec<Point>)], tol: f64) -> Option<(u64, usize)> {
    old.iter().find_map(|(id, path)| {
        path.windows(2)
            .position(|w| on_segment(p, w[0], w[1], tol))
            .map(|seg| (*id, seg))
    })
}

/// `p` moved by `by`.
fn shifted(p: Point, by: Point) -> Point {
    std::array::from_fn(|k| p[k] + by[k])
}

/// A corner a joined wall's end takes: the moved wall, the index of its end, and the point.
type Corner = (u64, usize, Point);

/// The old path of the moved wall `m`.
fn moved_path(old: &[(u64, Vec<Point>)], m: u64) -> Vec<Point> {
    old.iter()
        .find(|(mid, _)| *mid == m)
        .map(|(_, p)| p.clone())
        .unwrap_or_default()
}

/// Whether `p` meets a middle vertex of a moved path within `tol`: a bend of the wall, not one of
/// its ends.
fn at_middle_vertex(p: Point, mpath: &[Point], tol: f64) -> bool {
    mpath.len() > 2
        && mpath[1..mpath.len() - 1]
            .iter()
            .any(|v| plan_distance(plan(*v), plan(p)) <= tol)
}

/// The end of a moved path that point `p` sits on, when `p` meets its segment `seg` at an end
/// within `tol`: 0 for the first point, the last index for the last. None mid-segment.
fn moved_end(p: Point, mpath: &[Point], seg: usize, tol: f64) -> Option<usize> {
    if seg == 0 && plan_distance(plan(mpath[0]), plan(p)) <= tol {
        Some(0)
    } else if seg + 2 == mpath.len() && plan_distance(plan(mpath[seg + 1]), plan(p)) <= tol {
        Some(mpath.len() - 1)
    } else {
        None
    }
}

/// The corner end `i` of a joined wall `path` takes on the moved segment `seg` of `mpath`, moved
/// by `by`: where its own line crosses the moved wall's new line, keeping its height. None when
/// the lines are parallel, or the corner lies further than twice the wall's length from its end.
fn corner(path: &[Point], i: usize, mpath: &[Point], seg: usize, by: Point) -> Option<Point> {
    let last = path.len() - 1;
    let a = shifted(mpath[seg], by);
    let b = shifted(mpath[seg + 1], by);
    let adj = if i == 0 { path[1] } else { path[last - 1] };
    let q = crossing(plan(adj), plan(path[i]), plan(a), plan(b))?;
    (plan_distance(q, plan(path[i])) <= 2.0 * length_of(path)).then_some([q[0], q[1], a[2]])
}

/// What becomes of one joined wall when the moved walls move.
enum Fate {
    /// Its ends meet no moved wall that counts: it is left alone and not counted.
    Untouched,
    /// It is counted, and stays where it is.
    Apart,
    /// It follows, with its new path and the corners it takes at the moved walls' ends.
    Follows(Vec<Point>, Vec<Corner>),
}

/// The fate of a joined wall with `path`, given the moved walls' old paths, whether the wall is
/// locked, the corners already taken at moved walls' ends, the move `by`, and the join tolerance.
/// A wall whose only contact is a moved wall's middle vertex keeps its place and is counted for
/// nothing.
fn fate(
    path: &[Point],
    locked: bool,
    old: &[(u64, Vec<Point>)],
    corners: &[Corner],
    by: Point,
    tol: f64,
) -> Fate {
    let last = path.len() - 1;
    let mut new = path.to_vec();
    let mut ends: Vec<Corner> = Vec::new();
    let mut changed = false;
    for i in [0, last] {
        let Some((m, seg)) = met(path[i], old, tol) else {
            continue;
        };
        let mpath = moved_path(old, m);
        if at_middle_vertex(path[i], &mpath, tol) {
            continue;
        }
        if locked {
            return Fate::Apart;
        }
        let Some(q) = corner(path, i, &mpath, seg, by) else {
            return Fate::Apart;
        };
        new[i] = q;
        changed = true;
        if let Some(end) = moved_end(path[i], &mpath, seg, tol) {
            let clash = corners.iter().chain(&ends).any(|(cm, ce, cq)| {
                *cm == m && *ce == end && plan_distance(plan(*cq), plan(q)) > tol
            });
            if clash {
                return Fate::Apart;
            }
            ends.push((m, end, q));
        }
    }
    if !changed {
        Fate::Untouched
    } else if length_of(&new) <= tol {
        Fate::Apart
    } else {
        Fate::Follows(new, ends)
    }
}

/// The walls the `moved` ones drag along when they are moved by `by`, and the walls left apart.
///
/// The rule is the corner rule: a joined wall keeps its direction. Its end that meets a moved
/// wall is set where its own line crosses the moved wall's new line, lengthened or shortened
/// along its own line. A moved wall whose own end meets such a wall takes the same corner on its
/// line, so the two keep their angle. A wall standing on the middle of a moved wall (a T) keeps
/// its direction and ends on the moved wall's new line.
///
/// Walls left apart are counted, and stay where they are: locked ones; ones whose line is
/// parallel to the moved wall's, or whose corner lies further than twice their length from their
/// old end; ones that would collapse; and ones whose corner with another follower differs. A wall
/// that is moved itself is never a follower. A wall met by two moved walls is taken with the
/// first one it meets.
///
/// Meeting and following both use the join tolerance (`TOUCHING`, turned into the model's unit).
///
/// Decision, not a change: a moved wall's middle vertices (the bends of a polyline, not its ends)
/// are left as they are. They are shifted by `by` with the rest of the path and are never re-set
/// to corners, so a joined wall meeting one keeps its place (see `fate`).
pub fn following_walls(doc: &Document, moved: &[u64], by: Point) -> Followers {
    let tol = TOUCHING / doc.state().unit.millimetres();
    let all = walls(doc);
    let old: Vec<(u64, Vec<Point>)> = all
        .iter()
        .filter(|(id, _)| moved.contains(id))
        .cloned()
        .collect();
    let mut out = Followers::default();
    let mut corners: Vec<Corner> = Vec::new();
    for (id, path) in all.iter().filter(|(id, _)| !moved.contains(id)) {
        let locked = doc.state().object(*id).is_some_and(|o| o.locked);
        match fate(path, locked, &old, &corners, by, tol) {
            Fate::Untouched => {}
            Fate::Apart => out.apart.push(*id),
            Fate::Follows(new, ends) => {
                out.walls.push((*id, new));
                corners.extend(ends);
            }
        }
    }
    for (m, path) in &old {
        let mut shifted_path: Vec<Point> = path.iter().map(|p| shifted(*p, by)).collect();
        let mut taken = false;
        for (cm, end, q) in &corners {
            if cm == m {
                let index = if *end == 0 { 0 } else { shifted_path.len() - 1 };
                shifted_path[index] = *q;
                taken = true;
            }
        }
        if taken {
            out.ends.push((*m, shifted_path));
        }
    }
    out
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
    fn ends_half_a_millimetre_apart_still_follow_in_metres() {
        // In a metre model the join tolerance is 1 mm, 0.001 m. The end of `b` lies 0.0005 m
        // (0.5 mm) off the end of `a`, so it still meets `a`. With `a` moved 1 m along y, `b`'s
        // corner is where its line x = 5.0005 crosses y = 1: `b` runs from (5.0005, 1) to
        // (5.0005, 4), and `a`'s own end takes that corner, so `a` runs from (0, 1) to (5.0005, 1).
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5.0005, 0.0, 0.0], [5.0005, 4.0, 0.0]]);
        let f = following_walls(&doc, &[a], [0.0, 1.0, 0.0]);
        assert!(f.apart.is_empty());
        assert_eq!(f.walls.len(), 1);
        assert_eq!(f.walls[0].0, b);
        assert_near(&f.walls[0].1, &[[5.0005, 1.0, 0.0], [5.0005, 4.0, 0.0]]);
        assert_eq!(f.ends.len(), 1);
        assert_near(&f.ends[0].1, &[[0.0, 1.0, 0.0], [5.0005, 1.0, 0.0]]);
    }

    #[test]
    fn a_t_stem_moves_its_end_with_the_wall_it_stands_on() {
        let mut doc = Document::default();
        let through = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let stem = wall_object(&mut doc, vec![[2000.0, 0.0, 0.0], [2000.0, -3000.0, 0.0]]);
        let f = following_walls(&doc, &[through], [0.0, 1000.0, 0.0]);
        assert!(f.apart.is_empty());
        assert!(
            f.ends.is_empty(),
            "a T is met mid-wall, so the moved wall keeps its ends"
        );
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
        assert!(f.ends.is_empty());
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
    fn a_neighbour_joined_to_a_middle_vertex_keeps_its_place_and_is_not_counted() {
        let mut doc = Document::default();
        // `a` bends at (5000, 0): that vertex is its middle, not an end.
        let a = wall_object(
            &mut doc,
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
        );
        let _joined = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]]);
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        // Nothing follows, nothing is apart, and the moved wall's ends meet nothing.
        assert_eq!(f, Followers::default());
    }

    #[test]
    fn a_neighbour_parallel_to_the_moved_wall_stays_apart_and_is_counted() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let same_line = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]]);
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert!(f.walls.is_empty());
        assert_eq!(f.apart, vec![same_line]);
    }

    #[test]
    fn a_locked_neighbour_stays_put_and_is_counted() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let b = wall_object(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
        doc.lock(&[b]);
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert!(f.walls.is_empty());
        assert!(
            f.ends.is_empty(),
            "the moved wall keeps its end on a locked wall's line"
        );
        assert_eq!(f.apart, vec![b]);
        assert_eq!(path_of(&doc, b)[0], [5000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_wall_on_another_storey_is_not_followed() {
        let mut doc = Document::default();
        let a = wall_object(&mut doc, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let upstairs = [[5000.0, 0.0, 3000.0], [5000.0, 4000.0, 3000.0]];
        let above = wall_object(&mut doc, upstairs.to_vec());
        let f = following_walls(&doc, &[a], [0.0, 1000.0, 0.0]);
        assert_eq!(f, Followers::default());
        assert_eq!(path_of(&doc, above), upstairs.to_vec());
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
