//! Which wall objects meet, so they are built together and OPO joins them at their corners and
//! T junctions (OPO decision 0026), though each is an object of its own.

use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;
use std::collections::{BTreeSet, HashMap};

/// A box, lowest and highest corners.
pub(crate) type Bounds = (Point, Point);

/// The side of a cell walls are found in, in millimetres. A wall of a few metres covers a few cells.
pub(crate) const CELL_MM: f64 = 4000.0;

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

/// Whether two walls meet: an end of one on the other, or the two cross in plan at one height.
fn meet(a: &[Point], b: &[Point], tol: f64) -> bool {
    ends(a).iter().any(|p| on_path(*p, b, tol))
        || ends(b).iter().any(|p| on_path(*p, a, tol))
        || a.windows(2)
            .any(|s| b.windows(2).any(|t| crosses(s[0], s[1], t[0], t[1], tol)))
}

/// Whether segment `a0`..`a1` crosses `b0`..`b1` in plan, where their heights at the crossing are
/// within `tol`. Parallel segments do not cross here: an end on the other covers them.
fn crosses(a0: Point, a1: Point, b0: Point, b1: Point, tol: f64) -> bool {
    let r = [a1[0] - a0[0], a1[1] - a0[1]];
    let s = [b1[0] - b0[0], b1[1] - b0[1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1e-12 {
        return false;
    }
    let w = [b0[0] - a0[0], b0[1] - a0[1]];
    let t = (w[0] * s[1] - w[1] * s[0]) / denom;
    let u = (w[0] * r[1] - w[1] * r[0]) / denom;
    if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) {
        return false;
    }
    let za = a0[2] + (a1[2] - a0[2]) * t;
    let zb = b0[2] + (b1[2] - b0[2]) * u;
    (za - zb).abs() <= tol
}

/// Whether a path comes within `tol` of a box, in all three directions.
fn near_box(path: &[Point], (lo, hi): Bounds, tol: f64) -> bool {
    let (mut low, mut high) = (path[0], path[0]);
    for p in path {
        low = [low[0].min(p[0]), low[1].min(p[1]), low[2].min(p[2])];
        high = [high[0].max(p[0]), high[1].max(p[1]), high[2].max(p[2])];
    }
    (0..3).all(|k| low[k] <= hi[k] + tol && high[k] >= lo[k] - tol)
}

/// A path's plan extent in x and y, grown by `tol`: a wall meeting it has an end inside.
fn extent(path: &[Point], tol: f64) -> ([f64; 2], [f64; 2]) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in path {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    ([lo[0] - tol, lo[1] - tol], [hi[0] + tol, hi[1] + tol])
}

/// The walls by the grid cells their plan extent covers, so the walls that may meet a wall are
/// found without comparing every pair of walls.
pub(crate) struct Grid<'a> {
    all: &'a [(u64, Vec<Point>)],
    index: HashMap<u64, usize>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    tol: f64,
    cell: f64,
}

impl<'a> Grid<'a> {
    /// The grid of `all`, in which walls meet within `tol` and cells are `cell` wide, both in the
    /// model's unit.
    pub(crate) fn new(all: &'a [(u64, Vec<Point>)], tol: f64, cell: f64) -> Self {
        let mut grid = Self {
            all,
            index: HashMap::new(),
            cells: HashMap::new(),
            tol,
            cell,
        };
        for (i, (id, path)) in all.iter().enumerate() {
            grid.index.insert(*id, i);
            let (lo, hi) = extent(path, tol);
            for x in grid.cell_of(lo[0])..=grid.cell_of(hi[0]) {
                for y in grid.cell_of(lo[1])..=grid.cell_of(hi[1]) {
                    grid.cells.entry((x, y)).or_default().push(i);
                }
            }
        }
        grid
    }

    #[allow(clippy::cast_possible_truncation)]
    fn cell_of(&self, v: f64) -> i64 {
        (v / self.cell).floor() as i64
    }

    /// The walls that meet wall `i`, by index.
    fn meeting(&self, i: usize) -> Vec<usize> {
        let (lo, hi) = extent(&self.all[i].1, self.tol);
        let mut near = BTreeSet::new();
        for x in self.cell_of(lo[0])..=self.cell_of(hi[0]) {
            for y in self.cell_of(lo[1])..=self.cell_of(hi[1]) {
                if let Some(list) = self.cells.get(&(x, y)) {
                    near.extend(list.iter().copied().filter(|&j| j != i));
                }
            }
        }
        near.into_iter()
            .filter(|&j| meet(&self.all[i].1, &self.all[j].1, self.tol))
            .collect()
    }

    /// The ids in `ids` and the walls that meet any of them now.
    fn with_neighbours(&self, ids: &BTreeSet<u64>) -> BTreeSet<u64> {
        let mut out = BTreeSet::new();
        for id in ids {
            if let Some(&i) = self.index.get(id) {
                out.insert(*id);
                out.extend(self.meeting(i).into_iter().map(|j| self.all[j].0));
            }
        }
        out
    }

    /// The walls a change of `seeds` can alter, to rebuild: the changed walls, the walls that meet
    /// them now, and every wall that comes near where a changed wall's copy stood before (`was`, the
    /// bounds of those copies), so a wall moved away from another, or crossed by it, is rebuilt.
    pub(crate) fn affected(&self, seeds: &BTreeSet<u64>, was: &[Bounds]) -> BTreeSet<u64> {
        let mut out = self.with_neighbours(seeds);
        out.extend(
            self.all
                .iter()
                .filter(|(_, path)| was.iter().any(|b| near_box(path, *b, self.tol)))
                .map(|(id, _)| *id),
        );
        out
    }

    /// The walls a build of `targets` needs to join them as they will be: the targets and the walls
    /// that meet them.
    pub(crate) fn context(&self, targets: &BTreeSet<u64>) -> Vec<u64> {
        self.with_neighbours(targets).into_iter().collect()
    }

    /// The grid cell, as (x, y), a wall starts in; the origin cell for a wall not in the grid.
    pub(crate) fn place(&self, id: u64) -> (i64, i64) {
        self.index.get(&id).map_or((0, 0), |&i| {
            let start = self.all[i].1[0];
            (self.cell_of(start[0]), self.cell_of(start[1]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(id: u64, a: [f64; 2], b: [f64; 2]) -> (u64, Vec<Point>) {
        (id, vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]])
    }

    fn ids(list: &[u64]) -> BTreeSet<u64> {
        list.iter().copied().collect()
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
        let grid = Grid::new(&all, 1.0, CELL_MM);
        assert_eq!(grid.context(&ids(&[2])), vec![1, 2]);
        assert_eq!(grid.context(&ids(&[1])), vec![1, 2, 3]);
        assert_eq!(grid.context(&ids(&[4])), vec![4]);
    }

    #[test]
    fn a_wall_moved_away_takes_its_old_neighbour_along() {
        let all = [
            wall(1, [0.0, 0.0], [5000.0, 0.0]),
            // 2 used to stand from (5000, 0) up; it was moved far off.
            wall(2, [9000.0, 9000.0], [9000.0, 13000.0]),
        ];
        let was = [([4885.0, -115.0, 0.0], [5115.0, 4000.0, 2700.0])];
        let grid = Grid::new(&all, 1.0, CELL_MM);
        assert_eq!(grid.affected(&ids(&[2]), &was), ids(&[1, 2]));
        assert_eq!(grid.affected(&ids(&[2]), &[]), ids(&[2]));
    }

    #[test]
    fn walls_at_other_heights_do_not_meet() {
        let mut upstairs = wall(2, [5000.0, 0.0], [5000.0, 4000.0]);
        for p in &mut upstairs.1 {
            p[2] = 3000.0;
        }
        let all = [wall(1, [0.0, 0.0], [5000.0, 0.0]), upstairs];
        let grid = Grid::new(&all, 1.0, CELL_MM);
        assert_eq!(grid.context(&ids(&[1])), vec![1]);
    }

    #[test]
    fn walls_crossing_in_the_middle_meet_at_one_height_only() {
        let across = wall(2, [2500.0, -1000.0], [2500.0, 1000.0]);
        let all = [wall(1, [0.0, 0.0], [5000.0, 0.0]), across.clone()];
        let grid = Grid::new(&all, 1.0, CELL_MM);
        assert_eq!(grid.context(&ids(&[1])), vec![1, 2]);
        let mut upstairs = across;
        for p in &mut upstairs.1 {
            p[2] = 3000.0;
        }
        let all = [wall(1, [0.0, 0.0], [5000.0, 0.0]), upstairs];
        let grid = Grid::new(&all, 1.0, CELL_MM);
        assert_eq!(grid.context(&ids(&[1])), vec![1]);
    }

    #[test]
    fn a_wall_that_crossed_another_before_it_moved_finds_it() {
        let all = [
            wall(1, [0.0, 0.0], [5000.0, 0.0]),
            // 2 used to cross 1 at x = 2500; it was moved to x = 9000.
            wall(2, [9000.0, -3000.0], [9000.0, 3000.0]),
        ];
        let was = [([2400.0, -1000.0, 0.0], [2600.0, 1000.0, 2700.0])];
        let grid = Grid::new(&all, 1.0, CELL_MM);
        assert_eq!(grid.affected(&ids(&[2]), &was), ids(&[1, 2]));
    }

    #[test]
    fn the_grid_finds_the_walls_that_comparing_every_pair_finds() {
        let mut state: u64 = 3;
        let mut next = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let mut all: Vec<(u64, Vec<Point>)> = Vec::new();
        for id in 0..150_u64 {
            // Half the walls start where the last one ends, so many of them meet.
            let start = match all.last() {
                Some((_, path)) if next(2) == 0 => path[1],
                _ => [
                    next(20) as f64 * 1000.0,
                    next(20) as f64 * 1000.0,
                    next(2) as f64 * 3000.0,
                ],
            };
            let end = [next(20) as f64 * 1000.0, next(20) as f64 * 1000.0, start[2]];
            all.push((id, vec![start, end]));
        }
        // Cells of 2 m, so a wall crosses several.
        let grid = Grid::new(&all, 1.0, 2000.0);
        for (i, (id, path)) in all.iter().enumerate() {
            let brute: BTreeSet<u64> = all
                .iter()
                .enumerate()
                .filter(|(j, (_, other))| *j != i && meet(path, other, 1.0))
                .map(|(_, (other_id, _))| *other_id)
                .collect();
            let found: BTreeSet<u64> = grid
                .context(&ids(&[*id]))
                .into_iter()
                .filter(|other| other != id)
                .collect();
            assert_eq!(found, brute, "wall {id}");
        }
    }
}
