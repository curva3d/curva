//! Object numbers for a window's scene, kept while the scene lives (step 2 of the outlines
//! refactor). An object keeps the number it was given when it first appeared; when it is deleted
//! its number is freed, and the next new object takes the lowest free number. Vertices carry these
//! small numbers, so the selection table has one row per number, and every view uses the same
//! table.

use std::collections::{BTreeSet, HashMap, HashSet};

/// The object in a row that no object holds: a freed number. No object has this id, so picking
/// never matches it.
pub const FREE_ROW: u64 = u64::MAX;

/// The number each object holds, and which object each row holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneNumbers {
    /// Each live object's row.
    by_id: HashMap<u64, u32>,
    /// Freed rows below `rows.len()`, lowest first.
    free: BTreeSet<u32>,
    /// The object id in each row, or [`FREE_ROW`] when its number is free.
    rows: Vec<u64>,
}

impl SceneNumbers {
    /// Brings the numbers up to date with the model's objects, in the model's order: objects
    /// that are gone free their rows, and new objects take the lowest free row (or a new one).
    /// Returns the rows whose object changed, in ascending order, so the chunks holding them can
    /// be drawn again and no other.
    pub fn sync(&mut self, ids: &[u64]) -> Vec<u32> {
        let alive: HashSet<u64> = ids.iter().copied().collect();
        let mut changed = BTreeSet::new();
        let gone: Vec<u64> = self
            .by_id
            .keys()
            .copied()
            .filter(|id| !alive.contains(id))
            .collect();
        for id in gone {
            if let Some(row) = self.by_id.remove(&id) {
                self.rows[row as usize] = FREE_ROW;
                self.free.insert(row);
                changed.insert(row);
            }
        }
        for &id in ids {
            if self.by_id.contains_key(&id) {
                continue;
            }
            let row = match self.free.pop_first() {
                Some(row) => row,
                None => {
                    self.rows.push(FREE_ROW);
                    u32::try_from(self.rows.len() - 1).expect("a scene has fewer than 2^32 objects")
                }
            };
            self.rows[row as usize] = id;
            self.by_id.insert(id, row);
            changed.insert(row);
        }
        changed.into_iter().collect()
    }

    /// The row of a live object, or `None` when it has none.
    #[must_use]
    pub fn number_of(&self, id: u64) -> Option<u32> {
        self.by_id.get(&id).copied()
    }

    /// The object in each row, [`FREE_ROW`] for a freed one.
    #[must_use]
    pub fn rows(&self) -> &[u64] {
        &self.rows
    }

    /// Each live object's number, as the drawing code looks them up.
    #[must_use]
    pub fn as_map(&self) -> HashMap<u64, u32> {
        self.by_id.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers are given in the model's order, from 0.
    #[test]
    fn numbers_follow_the_model_order() {
        let mut numbers = SceneNumbers::default();
        let changed = numbers.sync(&[10, 20, 30]);
        assert_eq!(changed, vec![0, 1, 2]);
        assert_eq!(numbers.number_of(20), Some(1));
        assert_eq!(numbers.rows(), &[10, 20, 30]);
    }

    /// Deleting an object frees its row, and the next new object takes that row, not a new one.
    /// Selecting the new object then reaches the same row, and the deleted object reaches none.
    #[test]
    fn delete_then_add_reuses_the_freed_row() {
        let mut numbers = SceneNumbers::default();
        numbers.sync(&[10, 20, 30]);
        assert_eq!(numbers.sync(&[10, 30]), vec![1]);
        assert_eq!(numbers.number_of(20), None);
        assert_eq!(numbers.rows(), &[10, FREE_ROW, 30]);
        assert_eq!(numbers.sync(&[10, 30, 40]), vec![1]);
        assert_eq!(numbers.number_of(40), Some(1));
        assert_eq!(numbers.rows(), &[10, 40, 30]);
    }

    /// Objects that stay keep their rows, so nothing else is drawn again.
    #[test]
    fn unchanged_objects_keep_their_rows() {
        let mut numbers = SceneNumbers::default();
        numbers.sync(&[1, 2, 3]);
        assert!(numbers.sync(&[1, 2, 3]).is_empty());
        assert_eq!(numbers.sync(&[3, 2, 1]), Vec::<u32>::new());
        assert_eq!(numbers.number_of(1), Some(0));
    }

    /// The lowest free row is taken first, whatever order the rows were freed in.
    #[test]
    fn the_lowest_free_row_is_taken_first() {
        let mut numbers = SceneNumbers::default();
        numbers.sync(&[1, 2, 3, 4]);
        numbers.sync(&[1, 4]);
        numbers.sync(&[1]);
        assert_eq!(numbers.sync(&[1, 9, 8]), vec![1, 2]);
        assert_eq!(numbers.number_of(9), Some(1));
        assert_eq!(numbers.number_of(8), Some(2));
    }
}
