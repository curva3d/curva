//! The kept shape results of plans and sections (spec `live-plans.md` §4, #1453 step 4): one result
//! for each viewpoint and object, out of date when the object, or an object it may join or be hidden
//! by, changes. Only the bookkeeping lives here. The caller computes each result, and nothing is
//! drawn.

use std::collections::HashMap;

/// The corners of a box in plan, as `[low, high]`, each `[x, y]`.
pub type Box2 = [[f64; 2]; 2];

/// The size of a cell of the grid, in model units.
const CELL: f64 = 500.0;

fn cell_of(v: f64) -> i64 {
    (v / CELL).floor() as i64
}

/// Where a shape is seen from. Results are kept by viewpoint, not by view, so two sheets showing one
/// plan at two scales share the shape work (the coordinator's split of step 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Viewpoint {
    /// A plan cut at a level, the level's bits so that it hashes.
    Plan(u64),
    /// A section along a section line, by that line's object id.
    Section(u64),
    /// A camera, by a number the caller gives it.
    Camera(u64),
}

impl Viewpoint {
    /// The plan cut at `level`.
    #[must_use]
    pub fn plan(level: f64) -> Self {
        Self::Plan(level.to_bits())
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
/// deleted. Each object is also kept in a grid of its box in plan, so the objects near it are found
/// without comparing every pair. A result is out of date when the revision of any object it depends
/// on has changed.
pub struct ShapeKeeper<T> {
    next: u64,
    revisions: HashMap<u64, u64>,
    boxes: HashMap<u64, Box2>,
    cells: HashMap<(i64, i64), Vec<u64>>,
    store: HashMap<(Viewpoint, u64), Entry<T>>,
}

impl<T> Default for ShapeKeeper<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ShapeKeeper<T> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            next: 0,
            revisions: HashMap::new(),
            boxes: HashMap::new(),
            cells: HashMap::new(),
            store: HashMap::new(),
        }
    }

    /// Records a change to `object`: it is now at `now` in plan, or `None` when it is hidden or
    /// deleted. Every object near its old place or its new one is changed too, since it may join
    /// with `object` or be hidden by it, so their results are out of date.
    pub fn changed(&mut self, object: u64, now: Option<Box2>) {
        let mut touched = Vec::new();
        if let Some(old) = self.boxes.get(&object).copied() {
            touched.extend(self.near(old));
        }
        if let Some(new) = now {
            touched.extend(self.near(new));
        }
        self.remove_from_grid(object);
        if let Some(new) = now {
            self.add_to_grid(object, new);
        }
        touched.push(object);
        for other in touched {
            self.bump(other);
        }
    }

    /// Keeps `value` as the result of `object` from `view`. It depends on the objects near `object`
    /// now, and on `object` itself. Nothing is kept for an object that is not shown.
    pub fn put(&mut self, view: Viewpoint, object: u64, value: T) {
        let Some(placed) = self.boxes.get(&object).copied() else {
            return;
        };
        let mut ids = self.near(placed);
        ids.push(object);
        ids.sort_unstable();
        ids.dedup();
        let deps = ids
            .into_iter()
            .map(|other| (other, self.revisions.get(&other).copied()))
            .collect();
        self.store.insert((view, object), Entry { deps, value });
    }

    /// The kept result of `object` from `view`, if it is still up to date.
    #[must_use]
    pub fn get(&self, view: Viewpoint, object: u64) -> Option<&T> {
        if !self.boxes.contains_key(&object) {
            return None;
        }
        let entry = self.store.get(&(view, object))?;
        entry
            .deps
            .iter()
            .all(|&(other, seen)| self.revisions.get(&other).copied() == seen)
            .then_some(&entry.value)
    }

    fn bump(&mut self, object: u64) {
        self.next += 1;
        self.revisions.insert(object, self.next);
    }

    /// The shown objects whose boxes lie in the cells that `placed` covers: every object that
    /// overlaps it, and possibly some that do not.
    fn near(&self, placed: Box2) -> Vec<u64> {
        let mut found = Vec::new();
        for cx in cell_of(placed[0][0])..=cell_of(placed[1][0]) {
            for cy in cell_of(placed[0][1])..=cell_of(placed[1][1]) {
                if let Some(list) = self.cells.get(&(cx, cy)) {
                    found.extend(list.iter().copied());
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    fn add_to_grid(&mut self, object: u64, placed: Box2) {
        self.boxes.insert(object, placed);
        for cx in cell_of(placed[0][0])..=cell_of(placed[1][0]) {
            for cy in cell_of(placed[0][1])..=cell_of(placed[1][1]) {
                self.cells.entry((cx, cy)).or_default().push(object);
            }
        }
    }

    fn remove_from_grid(&mut self, object: u64) {
        let Some(placed) = self.boxes.remove(&object) else {
            return;
        };
        for cx in cell_of(placed[0][0])..=cell_of(placed[1][0]) {
            for cy in cell_of(placed[0][1])..=cell_of(placed[1][1]) {
                if let Some(list) = self.cells.get_mut(&(cx, cy)) {
                    list.retain(|&other| other != object);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether two boxes overlap, touching included.
    fn overlaps(a: Box2, b: Box2) -> bool {
        (0..2).all(|i| a[0][i] <= b[1][i] && b[0][i] <= a[1][i])
    }

    /// What a build from scratch gives: the shown objects whose boxes overlap `object`'s.
    fn from_scratch(shown: &HashMap<u64, Box2>, object: u64) -> Vec<u64> {
        let placed = shown[&object];
        let mut ids: Vec<u64> = shown
            .iter()
            .filter(|&(&other, &their)| other != object && overlaps(placed, their))
            .map(|(&other, _)| other)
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

        fn boxed(&mut self) -> Box2 {
            let x = (self.next() % 2000) as f64 - 500.0;
            let y = (self.next() % 2000) as f64 - 500.0;
            let w = (self.next() % 300 + 1) as f64;
            let h = (self.next() % 300 + 1) as f64;
            [[x, y], [x + w, y + h]]
        }
    }

    #[test]
    fn a_result_is_kept_until_a_neighbour_changes() {
        let view = Viewpoint::plan(1200.0);
        let mut keeper: ShapeKeeper<Vec<u64>> = ShapeKeeper::new();
        let a = [[0.0, 0.0], [10.0, 10.0]];
        let b = [[20.0, 0.0], [30.0, 10.0]];
        keeper.changed(1, Some(a));
        keeper.changed(2, Some(b));
        keeper.put(view, 1, Vec::new());
        assert_eq!(keeper.get(view, 1), Some(&Vec::new()));
        // Object 2 moves to touch object 1: object 1's result must be out of date.
        keeper.changed(2, Some([[10.0, 0.0], [20.0, 10.0]]));
        assert_eq!(keeper.get(view, 1), None);
    }

    #[test]
    fn a_hidden_object_has_no_result() {
        let view = Viewpoint::plan(1200.0);
        let mut keeper: ShapeKeeper<u8> = ShapeKeeper::new();
        keeper.changed(1, Some([[0.0, 0.0], [1.0, 1.0]]));
        keeper.put(view, 1, 7);
        keeper.changed(1, None);
        assert_eq!(keeper.get(view, 1), None);
    }

    /// After every random edit (moves, hides, shows and deletions), no kept result is ever stale,
    /// and each result that is kept or made again equals one built from scratch.
    #[test]
    fn random_edits_give_what_a_build_from_scratch_gives() {
        let view = Viewpoint::plan(1200.0);
        let mut rng = Lcg(7);
        let mut keeper: ShapeKeeper<Vec<u64>> = ShapeKeeper::new();
        let mut shown: HashMap<u64, Box2> = HashMap::new();
        for id in 0..40 {
            let placed = rng.boxed();
            shown.insert(id, placed);
            keeper.changed(id, Some(placed));
        }
        let mut made_again = 0;
        for _ in 0..2000 {
            let id = rng.next() % 40;
            match rng.next() % 3 {
                0 => {
                    let placed = rng.boxed();
                    shown.insert(id, placed);
                    keeper.changed(id, Some(placed));
                }
                1 => {
                    shown.remove(&id);
                    keeper.changed(id, None);
                }
                _ => {}
            }
            let mut ids: Vec<u64> = shown.keys().copied().collect();
            ids.sort_unstable();
            for object in ids {
                let want = from_scratch(&shown, object);
                match keeper.get(view, object).cloned() {
                    Some(held) => assert_eq!(held, want, "object {object} kept a stale result"),
                    None => {
                        made_again += 1;
                        keeper.put(view, object, want);
                    }
                }
            }
        }
        assert!(made_again > 0, "the edits never made a result stale");
    }
}
