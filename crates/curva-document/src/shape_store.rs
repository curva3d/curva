//! The kept shape results of plans, sections and cameras (spec `live-plans.md` §4, #1453 step 4): one
//! result for each viewpoint and object, out of date when the object, or an object that may cover it
//! or be covered by it, changes. Only the bookkeeping lives here. The caller computes each result,
//! and nothing is drawn.

use std::collections::HashMap;

/// The corners of a box in a viewpoint's picture plane, as `[low, high]`, each `[x, y]`.
pub type Box2 = [[f64; 2]; 2];

/// Where an object lies as seen from a viewpoint: its box in the picture plane, and the range of its
/// depth along the view, nearest to farthest. A plan has no depth that matters, so its depth is
/// unbounded and every object in its box may be in front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// The box in the viewpoint's picture plane.
    pub bx: Box2,
    /// The nearest and farthest depth along the view.
    pub depth: [f64; 2],
}

impl Footprint {
    /// The footprint of a plan's box, which nothing is hidden by depth in.
    #[must_use]
    pub fn plan(bx: Box2) -> Self {
        Self {
            bx,
            depth: [f64::NEG_INFINITY, f64::INFINITY],
        }
    }
}

/// Where a shape is seen from. Results are kept by viewpoint, not by view, so two sheets showing one
/// plan at two scales share the shape work (the coordinator's split of step 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Viewpoint {
    /// A plan cut at a height, and the level it shows: the highest level at or below the cut, or
    /// none when the model has no levels. The height is kept as its bits, so that it hashes. The
    /// same stair is kept once for each level shown.
    Plan {
        /// The cut height, as its bits.
        cut: u64,
        /// The level shown, if the model has levels.
        level: Option<u64>,
    },
    /// A section along a section line, by that line's object id.
    Section(u64),
    /// A camera, by a number the caller gives it.
    Camera(u64),
}

impl Viewpoint {
    /// The plan cut at `cut`, showing no level.
    #[must_use]
    pub fn plan(cut: f64) -> Self {
        Self::plan_on(cut, None)
    }

    /// The plan cut at `cut`, showing `level`.
    #[must_use]
    pub fn plan_on(cut: f64, level: Option<u64>) -> Self {
        Self::Plan {
            cut: cut.to_bits(),
            level,
        }
    }

    /// The level a plan shows, if this is a plan of one.
    #[must_use]
    pub fn shown_level(&self) -> Option<u64> {
        match self {
            Self::Plan { level, .. } => *level,
            _ => None,
        }
    }

    /// The cut height of a plan, in model units, if this is a plan.
    #[must_use]
    pub fn cut(&self) -> Option<f64> {
        match self {
            Self::Plan { cut, .. } => Some(f64::from_bits(*cut)),
            _ => None,
        }
    }
}

/// The objects of one viewpoint, in a grid of cells `cell` wide in the picture plane. The cell is
/// chosen by the caller from the model's unit and typical object size, so a millimetre model and a
/// metre model both get useful cells.
struct Grid {
    cell: f64,
    boxes: HashMap<u64, Footprint>,
    cells: HashMap<(i64, i64), Vec<u64>>,
}

impl Grid {
    fn new(cell: f64) -> Self {
        Self {
            cell,
            boxes: HashMap::new(),
            cells: HashMap::new(),
        }
    }

    fn cell_of(&self, v: f64) -> i64 {
        (v / self.cell).floor() as i64
    }

    fn covered(&self, bx: Box2) -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        for cx in self.cell_of(bx[0][0])..=self.cell_of(bx[1][0]) {
            for cy in self.cell_of(bx[0][1])..=self.cell_of(bx[1][1]) {
                out.push((cx, cy));
            }
        }
        out
    }

    fn insert(&mut self, object: u64, fp: Footprint) {
        for key in self.covered(fp.bx) {
            self.cells.entry(key).or_default().push(object);
        }
        self.boxes.insert(object, fp);
    }

    fn remove(&mut self, object: u64) {
        let Some(fp) = self.boxes.remove(&object) else {
            return;
        };
        for key in self.covered(fp.bx) {
            if let Some(list) = self.cells.get_mut(&key) {
                list.retain(|&other| other != object);
                if list.is_empty() {
                    self.cells.remove(&key);
                }
            }
        }
    }

    /// The objects whose boxes share a cell with `bx`: every object that overlaps it, and possibly
    /// some that do not.
    fn near(&self, bx: Box2) -> Vec<u64> {
        let mut found = Vec::new();
        for key in self.covered(bx) {
            if let Some(list) = self.cells.get(&key) {
                found.extend(list.iter().copied());
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// A kept result, with the revision of each object it depends on when it was made.
struct Entry<T> {
    deps: Vec<(u64, Option<u64>)>,
    value: T,
}

/// The kept results of every viewpoint, for the objects of one model.
///
/// Each object has a revision that changes when the object changes, is hidden or shown, or is
/// deleted, and when any object near its old or new place changes. A result records the revisions
/// of the objects that may cover its object, and of the object itself, and is out of date when any
/// of them has changed.
pub struct ShapeKeeper<T> {
    cell: f64,
    next: u64,
    revisions: HashMap<u64, u64>,
    footprints: HashMap<u64, Vec<(Viewpoint, Footprint)>>,
    grids: HashMap<Viewpoint, Grid>,
    store: HashMap<(Viewpoint, u64), Entry<T>>,
}

impl<T> ShapeKeeper<T> {
    /// A keeper whose grids have cells `cell` wide, in the model's units.
    ///
    /// # Panics
    ///
    /// When `cell` is not a positive number.
    #[must_use]
    pub fn new(cell: f64) -> Self {
        assert!(cell > 0.0, "a grid cell must be positive");
        Self {
            cell,
            next: 0,
            revisions: HashMap::new(),
            footprints: HashMap::new(),
            grids: HashMap::new(),
            store: HashMap::new(),
        }
    }

    /// Records a change to `object`, now at `now` in each viewpoint it is shown from; an empty list
    /// means it is hidden or deleted. Every object near its old place or its new one, in any of the
    /// viewpoints, is changed too, since it may cover `object` or be covered by it.
    pub fn changed(&mut self, object: u64, now: &[(Viewpoint, Footprint)]) {
        let mut touched = vec![object];
        if let Some(old) = self.footprints.remove(&object) {
            for (view, fp) in old {
                if let Some(grid) = self.grids.get_mut(&view) {
                    touched.extend(grid.near(fp.bx));
                    grid.remove(object);
                }
            }
        }
        let cell = self.cell;
        for &(view, fp) in now {
            let grid = self.grids.entry(view).or_insert_with(|| Grid::new(cell));
            touched.extend(grid.near(fp.bx));
            grid.insert(object, fp);
        }
        if !now.is_empty() {
            self.footprints.insert(object, now.to_vec());
        }
        for other in touched {
            self.bump(other);
        }
    }

    /// Sets where `object` lies in `view` alone, or removes it there with `None`, leaving its other
    /// views as they are. Its neighbours in `view`, before and after, are changed too.
    pub fn set(&mut self, view: Viewpoint, object: u64, now: Option<Footprint>) {
        let cell = self.cell;
        if let Some(grid) = self.grids.get_mut(&view) {
            grid.remove(object);
        }
        // The objects the new box meets. Their own results were made without this object, so they are
        // remade; their content is unchanged, so the results of objects that depend on them stay.
        let mut joined = Vec::new();
        if let Some(fp) = now {
            let grid = self.grids.entry(view).or_insert_with(|| Grid::new(cell));
            joined = grid
                .near(fp.bx)
                .into_iter()
                .filter(|other| {
                    grid.boxes
                        .get(other)
                        .is_some_and(|their| overlaps(their.bx, fp.bx))
                })
                .collect();
            grid.insert(object, fp);
        }
        let empty = {
            let entries = self.footprints.entry(object).or_default();
            entries.retain(|(v, _)| *v != view);
            if let Some(fp) = now {
                entries.push((view, fp));
            }
            entries.is_empty()
        };
        if empty {
            self.footprints.remove(&object);
        }
        // Results that depend on this object see its revision change, whether it left or moved.
        self.bump(object);
        for other in joined {
            if other != object {
                self.store.remove(&(view, other));
            }
        }
    }

    /// Keeps `value` as the result of `object` from `view`. It depends on `object` and on the objects
    /// in front of it that share its box in `view`. Nothing is kept for an object not shown there.
    pub fn put(&mut self, view: Viewpoint, object: u64, value: T) {
        let Some(fp) = self.footprint_of(view, object) else {
            return;
        };
        let Some(grid) = self.grids.get(&view) else {
            return;
        };
        let mut ids: Vec<u64> = grid
            .near(fp.bx)
            .into_iter()
            .filter(|other| {
                *other == object
                    || grid.boxes.get(other).is_some_and(|their| {
                        overlaps(their.bx, fp.bx) && their.depth[0] <= fp.depth[1]
                    })
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let deps = ids
            .into_iter()
            .map(|other| (other, self.revisions.get(&other).copied()))
            .collect();
        self.store.insert((view, object), Entry { deps, value });
    }

    /// How many results are kept, up to date or not.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.store.len()
    }

    /// Drops everything kept for objects that `live` does not name, so a deleted object leaves the
    /// keeper and it does not grow with the file's history.
    pub fn keep_only(&mut self, live: &dyn Fn(u64) -> bool) {
        self.footprints.retain(|object, _| live(*object));
        self.revisions.retain(|object, _| live(*object));
        self.store.retain(|(_, object), _| live(*object));
        // The grids too: a gone object's box stays in its grid otherwise, so the grids would grow with
        // the file's history. A grid with no boxes left is dropped.
        for grid in self.grids.values_mut() {
            let gone: Vec<u64> = grid
                .boxes
                .keys()
                .copied()
                .filter(|object| !live(*object))
                .collect();
            for object in gone {
                grid.remove(object);
            }
        }
        self.grids.retain(|_, grid| !grid.boxes.is_empty());
    }

    /// The bytes the kept results hold, estimated: each entry's own struct, its dependencies, and
    /// `size` of its value, which the caller measures.
    #[must_use]
    pub fn held_bytes(&self, size: impl Fn(&T) -> usize) -> usize {
        let dependency = std::mem::size_of::<(u64, Option<u64>)>();
        self.store
            .values()
            .map(|entry| {
                std::mem::size_of::<Entry<T>>() + entry.deps.len() * dependency + size(&entry.value)
            })
            .sum()
    }

    /// The last result kept for `object` from `view`, up to date or not, so the caller can tell what
    /// it was made from. `None` when nothing was kept, or the object is not shown there.
    #[must_use]
    pub fn kept(&self, view: Viewpoint, object: u64) -> Option<&T> {
        self.footprint_of(view, object)?;
        self.store.get(&(view, object)).map(|entry| &entry.value)
    }

    /// The kept result of `object` from `view`, if it is still up to date.
    #[must_use]
    pub fn get(&self, view: Viewpoint, object: u64) -> Option<&T> {
        self.footprint_of(view, object)?;
        let entry = self.store.get(&(view, object))?;
        entry
            .deps
            .iter()
            .all(|&(other, seen)| self.revisions.get(&other).copied() == seen)
            .then_some(&entry.value)
    }

    /// Where `object` lies as `view` sees it, if it is shown there.
    #[must_use]
    pub fn footprint_of(&self, view: Viewpoint, object: u64) -> Option<Footprint> {
        self.footprints
            .get(&object)?
            .iter()
            .find(|(v, _)| *v == view)
            .map(|&(_, fp)| fp)
    }

    /// The objects that may cover `object` or be covered by it in `view`, `object` included: every
    /// object whose box in `view` touches its own. Empty when it is not shown there.
    #[must_use]
    pub fn neighbours(&self, view: Viewpoint, object: u64) -> Vec<u64> {
        let Some(fp) = self.footprint_of(view, object) else {
            return Vec::new();
        };
        match self.grids.get(&view) {
            Some(grid) => grid
                .near(fp.bx)
                .into_iter()
                .filter(|other| {
                    grid.boxes
                        .get(other)
                        .is_some_and(|their| overlaps(their.bx, fp.bx))
                })
                .collect(),
            None => vec![object],
        }
    }

    /// Every object the keeper holds a footprint for, in no particular order.
    #[must_use]
    pub fn shown(&self) -> Vec<u64> {
        self.footprints.keys().copied().collect()
    }

    fn bump(&mut self, object: u64) {
        self.next += 1;
        self.revisions.insert(object, self.next);
    }
}

/// Whether two boxes overlap, touching included. A result depends only on the objects whose boxes
/// overlap its own: the grid's cells only narrow the search.
fn overlaps(a: Box2, b: Box2) -> bool {
    (0..2).all(|i| a[0][i] <= b[1][i] && b[0][i] <= a[1][i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::hidden::{Options, View, hidden_lines_in_scene};
    use curva_kernel::{Body, Curve};

    #[test]
    fn keep_only_drops_what_gone_objects_left_behind() {
        let mut keeper: ShapeKeeper<u8> = ShapeKeeper::new(1.0);
        let view = Viewpoint::plan(0.0);
        let bx: Box2 = [[0.0, 0.0], [1.0, 1.0]];
        // Both footprints are set before either result is kept: setting an object drops the kept
        // result of each object its box overlaps, so setting one after the other would drop the first.
        for id in [1, 2] {
            keeper.set(view, id, Some(Footprint::plan(bx)));
        }
        for id in [1, 2] {
            keeper.put(view, id, 7);
        }
        assert_eq!(keeper.entry_count(), 2);
        keeper.keep_only(&|id| id == 1);
        assert_eq!(keeper.entry_count(), 1);
        assert_eq!(keeper.shown(), vec![1]);
    }

    #[test]
    fn deleting_many_objects_leaves_no_grid_behind() {
        let mut keeper: ShapeKeeper<u8> = ShapeKeeper::new(1.0);
        let view = Viewpoint::plan(0.0);
        for id in 0..300 {
            let x = id as f64 * 2.0;
            keeper.set(view, id, Some(Footprint::plan([[x, 0.0], [x + 1.0, 1.0]])));
            keeper.put(view, id, 1);
        }
        // Half are deleted one at a time, through `set` with no footprint; the rest by `keep_only`.
        for id in 0..150 {
            keeper.set(view, id, None);
        }
        keeper.keep_only(&|_| false);
        assert!(keeper.grids.is_empty(), "{} grids left", keeper.grids.len());
        assert_eq!(keeper.entry_count(), 0);
    }

    /// Whether two boxes overlap, touching included.
    fn overlaps(a: Box2, b: Box2) -> bool {
        (0..2).all(|i| a[0][i] <= b[1][i] && b[0][i] <= a[1][i])
    }

    /// What a build from scratch gives: the shown objects that cover `object` in `view`, which
    /// overlap its box and may be in front of it.
    fn from_scratch(
        shown: &HashMap<u64, Vec<(Viewpoint, Footprint)>>,
        view: Viewpoint,
        object: u64,
    ) -> Vec<u64> {
        let find = |id: u64| {
            shown
                .get(&id)
                .and_then(|list| list.iter().find(|(v, _)| *v == view).map(|&(_, fp)| fp))
        };
        let Some(mine) = find(object) else {
            return Vec::new();
        };
        let mut ids: Vec<u64> = shown
            .keys()
            .copied()
            .filter(|&other| {
                other != object
                    && find(other).is_some_and(|theirs| {
                        overlaps(mine.bx, theirs.bx) && theirs.depth[0] <= mine.depth[1]
                    })
            })
            .collect();
        ids.sort_unstable();
        ids
    }

    /// A small deterministic generator, so the test repeats.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }

        fn range(&mut self, span: u64) -> f64 {
            (self.next() % span) as f64
        }

        fn boxed(&mut self) -> Box2 {
            let x = self.range(2000) - 500.0;
            let y = self.range(2000) - 500.0;
            let w = self.range(300) + 1.0;
            let h = self.range(300) + 1.0;
            [[x, y], [x + w, y + h]]
        }
    }

    #[test]
    fn a_result_is_kept_until_a_neighbour_changes() {
        let view = Viewpoint::plan(1200.0);
        let mut keeper: ShapeKeeper<Vec<u64>> = ShapeKeeper::new(300.0);
        let a = [[0.0, 0.0], [10.0, 10.0]];
        let b = [[20.0, 0.0], [30.0, 10.0]];
        keeper.changed(1, &[(view, Footprint::plan(a))]);
        keeper.changed(2, &[(view, Footprint::plan(b))]);
        keeper.put(view, 1, Vec::new());
        assert_eq!(keeper.get(view, 1), Some(&Vec::new()));
        // Object 2 moves to touch object 1: object 1's result must be out of date.
        keeper.changed(2, &[(view, Footprint::plan([[10.0, 0.0], [20.0, 10.0]]))]);
        assert_eq!(keeper.get(view, 1), None);
    }

    #[test]
    fn a_hidden_object_has_no_result() {
        let view = Viewpoint::plan(1200.0);
        let mut keeper: ShapeKeeper<u8> = ShapeKeeper::new(300.0);
        keeper.changed(1, &[(view, Footprint::plan([[0.0, 0.0], [1.0, 1.0]]))]);
        keeper.put(view, 1, 7);
        keeper.changed(1, &[]);
        assert_eq!(keeper.get(view, 1), None);
    }

    /// A section sees an object far away in plan that is in front of it: the plan grid alone would
    /// miss it. Moving that object out of the section's picture must make the result out of date.
    #[test]
    fn a_section_sees_an_object_far_away_in_plan_that_is_in_front() {
        let plan = Viewpoint::plan(1200.0);
        let section = Viewpoint::Section(9);
        let mut keeper: ShapeKeeper<Vec<u64>> = ShapeKeeper::new(300.0);
        let front_section = Footprint {
            bx: [[0.0, 0.0], [50.0, 50.0]],
            depth: [0.0, 10.0],
        };
        let behind_section = Footprint {
            bx: [[0.0, 0.0], [50.0, 50.0]],
            depth: [100.0, 200.0],
        };
        keeper.changed(
            1,
            &[
                (plan, Footprint::plan([[0.0, 0.0], [10.0, 10.0]])),
                (section, front_section),
            ],
        );
        keeper.changed(
            2,
            &[
                (plan, Footprint::plan([[5000.0, 5000.0], [5010.0, 5010.0]])),
                (section, behind_section),
            ],
        );
        keeper.put(section, 2, vec![1]);
        assert_eq!(keeper.get(section, 2), Some(&vec![1]));
        keeper.changed(
            1,
            &[
                (plan, Footprint::plan([[0.0, 0.0], [10.0, 10.0]])),
                (
                    section,
                    Footprint {
                        bx: [[500.0, 500.0], [510.0, 510.0]],
                        depth: [0.0, 10.0],
                    },
                ),
            ],
        );
        assert_eq!(keeper.get(section, 2), None);
    }

    /// After every random edit, no kept result is stale, and each result kept or made again equals
    /// one built from scratch, in a plan and in a section.
    #[test]
    fn random_edits_give_what_a_build_from_scratch_gives() {
        let plan = Viewpoint::plan(1200.0);
        let section = Viewpoint::Section(9);
        let mut rng = Lcg(7);
        let mut keeper: ShapeKeeper<Vec<u64>> = ShapeKeeper::new(300.0);
        let mut shown: HashMap<u64, Vec<(Viewpoint, Footprint)>> = HashMap::new();
        let place = |rng: &mut Lcg| {
            let bx = rng.boxed();
            let lo = rng.range(1000);
            let depth = [lo, lo + rng.range(500)];
            vec![
                (plan, Footprint::plan(bx)),
                (section, Footprint { bx, depth }),
            ]
        };
        for id in 0..40 {
            let now = place(&mut rng);
            keeper.changed(id, &now);
            shown.insert(id, now);
        }
        let mut made_again = 0;
        for _ in 0..2000 {
            let id = rng.next() % 40;
            match rng.next() % 3 {
                0 => {
                    let now = place(&mut rng);
                    keeper.changed(id, &now);
                    shown.insert(id, now);
                }
                1 => {
                    keeper.changed(id, &[]);
                    shown.remove(&id);
                }
                _ => {}
            }
            let mut ids: Vec<u64> = shown.keys().copied().collect();
            ids.sort_unstable();
            for object in ids {
                for view in [plan, section] {
                    let want = from_scratch(&shown, view, object);
                    match keeper.get(view, object).cloned() {
                        Some(held) => assert_eq!(
                            held, want,
                            "object {object} kept a stale result in {view:?}"
                        ),
                        None => {
                            made_again += 1;
                            keeper.put(view, object, want);
                        }
                    }
                }
            }
        }
        assert!(made_again > 0, "the edits never made a result stale");
    }

    /// The lines of one object as a camera sees them: counts and lengths in integer units, so that
    /// a kept result and a build from scratch compare exactly.
    type Totals = (usize, i64, i64);

    fn totals_of(lines: &[curva_kernel::hidden::DrawnLine], source: usize) -> Totals {
        let (mut count, mut shown, mut hidden) = (0, 0.0, 0.0);
        for line in lines.iter().filter(|l| l.source == source) {
            count += 1;
            let length = line.curve.length().unwrap();
            if line.visible {
                shown += length;
            } else {
                hidden += length;
            }
        }
        (
            count,
            (shown * 1.0e6).round() as i64,
            (hidden * 1.0e6).round() as i64,
        )
    }

    /// A box of the given position and size, standing on the plane z = 0 as a prism `height` high.
    struct Prism {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        height: f64,
    }

    impl Prism {
        fn body(&self) -> Body {
            let profile = Curve::polyline(
                vec![
                    [self.x, self.y, 0.0],
                    [self.x + self.w, self.y, 0.0],
                    [self.x + self.w, self.y + self.h, 0.0],
                    [self.x, self.y + self.h, 0.0],
                ],
                true,
            )
            .unwrap();
            Body::extruded(&[profile], [0.0, 0.0, 1.0], self.height, true).unwrap()
        }

        /// Its box as a camera at -y, looking along +y, sees it: x across, z up, y as depth.
        fn camera(&self) -> Footprint {
            Footprint {
                bx: [[self.x, 0.0], [self.x + self.w, self.height]],
                depth: [self.y, self.y + self.h],
            }
        }

        fn plan(&self) -> Footprint {
            Footprint::plan([[self.x, self.y], [self.x + self.w, self.y + self.h]])
        }
    }

    /// The kept hidden lines of each object, from a camera, match a build from scratch of the whole
    /// shown model after each random edit. A result depends only on the objects that cover it, so
    /// this is the check that the kept lines are the lines the whole model gives.
    #[test]
    fn kept_hidden_lines_match_a_build_from_scratch() {
        let camera = Viewpoint::Camera(1);
        let side = View {
            eye: [0.0, -10_000.0, 0.0],
            forward: [0.0, 1.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            parallel: true,
        };
        let scene = [[-2000.0; 3], [2000.0; 3]];
        let mut rng = Lcg(11);
        let mut keeper: ShapeKeeper<Totals> = ShapeKeeper::new(400.0);
        let mut shown: HashMap<u64, (Prism, Vec<(Viewpoint, Footprint)>)> = HashMap::new();
        let place = |rng: &mut Lcg| {
            let prism = Prism {
                x: rng.range(1200) - 600.0,
                y: rng.range(1200) - 600.0,
                w: rng.range(200) + 20.0,
                h: rng.range(200) + 20.0,
                height: rng.range(300) + 50.0,
            };
            let now = vec![
                (camera, prism.camera()),
                (Viewpoint::plan(0.0), prism.plan()),
            ];
            (prism, now)
        };
        for id in 0..6 {
            let (prism, now) = place(&mut rng);
            keeper.changed(id, &now);
            shown.insert(id, (prism, now));
        }
        for _ in 0..40 {
            let id = rng.next() % 6;
            match rng.next() % 3 {
                0 => {
                    let (prism, now) = place(&mut rng);
                    keeper.changed(id, &now);
                    shown.insert(id, (prism, now));
                }
                1 => {
                    keeper.changed(id, &[]);
                    shown.remove(&id);
                }
                _ => {}
            }
            let mut ids: Vec<u64> = shown.keys().copied().collect();
            ids.sort_unstable();
            let bodies: Vec<Body> = ids.iter().map(|id| shown[id].0.body()).collect();
            let lines =
                hidden_lines_in_scene(&bodies, &[], &side, Options::default(), scene).unwrap();
            for (index, &object) in ids.iter().enumerate() {
                let want = totals_of(&lines, index);
                match keeper.get(camera, object).copied() {
                    Some(held) => assert_eq!(held, want, "object {object} kept stale lines"),
                    None => keeper.put(camera, object, want),
                }
            }
        }
    }
}

#[cfg(test)]
mod dependants {
    use super::*;

    fn boxed(x0: f64, x1: f64) -> Footprint {
        Footprint::plan([[x0, 0.0], [x1, 900.0]])
    }

    #[test]
    fn a_moved_object_stales_the_results_that_depend_on_it_only() {
        let view = Viewpoint::plan(0.0);
        let mut keeper: ShapeKeeper<u32> = ShapeKeeper::new(1000.0);
        // 1 and 2 do not meet; 3 meets 2; 4 and 5 are far off.
        keeper.set(view, 1, Some(boxed(0.0, 900.0)));
        keeper.set(view, 2, Some(boxed(1000.0, 1900.0)));
        keeper.set(view, 3, Some(boxed(1800.0, 2700.0)));
        keeper.set(view, 4, Some(boxed(10_000.0, 10_900.0)));
        keeper.set(view, 5, Some(boxed(20_000.0, 20_900.0)));
        for id in 1..=5 {
            keeper.put(view, id, id as u32);
        }
        // Moving 2 away: 3 met it, so 3 is made again; 1 and 4 keep their results.
        keeper.set(view, 2, Some(boxed(4000.0, 4900.0)));
        assert!(
            keeper.get(view, 3).is_none(),
            "3 met 2 and must be made again"
        );
        assert_eq!(keeper.get(view, 1), Some(&1));
        assert_eq!(keeper.get(view, 4), Some(&4));
        // 5 moves next to 1: 1 has a new neighbour, so 1 is made again.
        keeper.set(view, 5, Some(boxed(100.0, 1000.0)));
        assert!(keeper.get(view, 1).is_none(), "1 met a new neighbour");
        assert_eq!(keeper.get(view, 4), Some(&4));
    }
}

#[cfg(test)]
mod gaps {
    use super::*;

    #[test]
    fn boxes_with_a_gap_between_them_do_not_depend_on_each_other() {
        let view = Viewpoint::plan(0.0);
        let mut keeper: ShapeKeeper<u32> = ShapeKeeper::new(1000.0);
        // Both in one grid cell, 200 mm apart: they do not overlap, so neither depends on the other.
        keeper.set(view, 1, Some(Footprint::plan([[0.0, 0.0], [400.0, 900.0]])));
        keeper.set(
            view,
            2,
            Some(Footprint::plan([[600.0, 0.0], [900.0, 900.0]])),
        );
        keeper.put(view, 1, 1);
        keeper.put(view, 2, 2);
        keeper.set(
            view,
            2,
            Some(Footprint::plan([[650.0, 0.0], [950.0, 900.0]])),
        );
        assert_eq!(keeper.get(view, 1), Some(&1), "1 does not overlap 2");
    }
}
