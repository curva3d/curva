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

/// What a window's chunks were drawn for: the named view shown (`None` for the model itself), the
/// layers hidden in it, and the origin positions are measured from. Panes that show the same key
/// share one set of chunks; a change of key draws every chunk again.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SceneKey {
    /// The named view shown, or `None` for the model.
    pub shown: Option<u64>,
    /// The layers hidden in what is shown, sorted.
    pub hidden_layers: Vec<u64>,
    /// The origin, as bits, so equal origins compare equal.
    pub origin: [u64; 3],
    /// Whether the drawing is a plan: a Top view, or a pane looking straight down. Section marks show
    /// in plans only.
    pub plan: bool,
}

impl SceneKey {
    /// The key for `shown` with `hidden_layers` hidden, measured from `origin`.
    #[must_use]
    pub fn new(shown: Option<u64>, mut hidden_layers: Vec<u64>, origin: [f64; 3]) -> Self {
        hidden_layers.sort_unstable();
        hidden_layers.dedup();
        Self {
            shown,
            hidden_layers,
            origin: origin.map(f64::to_bits),
            plan: false,
        }
    }
}

/// The chunks of a window's scene (step 2a): each chunk of [`crate::lines::CHUNK_OBJECTS`] numbered
/// objects drawn once and kept, so an edit draws again only the chunks it touches. `T` is what a
/// chunk is drawn as.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneChunks<T> {
    /// What the chunks were drawn for, or `None` before the first update.
    key: Option<SceneKey>,
    /// Each object's number.
    numbers: SceneNumbers,
    /// Each object's fingerprint as last drawn; a changed one draws its chunk again.
    prints: std::collections::HashMap<u64, u64>,
    /// The drawn chunks, by chunk index.
    chunks: std::collections::BTreeMap<u32, std::sync::Arc<T>>,
}

impl<T> Default for SceneChunks<T> {
    fn default() -> Self {
        Self {
            key: None,
            numbers: SceneNumbers::default(),
            prints: std::collections::HashMap::new(),
            chunks: std::collections::BTreeMap::new(),
        }
    }
}

impl<T> SceneChunks<T> {
    /// The drawn chunks, by chunk index.
    #[must_use]
    pub fn chunks(&self) -> &std::collections::BTreeMap<u32, std::sync::Arc<T>> {
        &self.chunks
    }

    /// The objects' numbers these chunks use.
    #[must_use]
    pub fn numbers(&self) -> &SceneNumbers {
        &self.numbers
    }

    /// Brings the chunks up to date with `key` and with `prints`, each object's id and
    /// fingerprint. `draw` draws a chunk from the numbers of every object. Returns the chunks
    /// drawn again, ascending: a change of key draws them all, and otherwise only the chunks of
    /// objects that came, went or changed.
    pub fn update(
        &mut self,
        key: SceneKey,
        prints: &[(u64, u64)],
        draw: impl Fn(&std::collections::HashMap<u64, u32>, u32) -> T,
    ) -> Vec<u32> {
        let ids: Vec<u64> = prints.iter().map(|(id, _)| *id).collect();
        let key_same = self.key.as_ref() == Some(&key);
        let mut dirty: std::collections::BTreeSet<u32> = self
            .numbers
            .sync(&ids)
            .into_iter()
            .map(crate::lines::chunk_of)
            .collect();
        for &(id, print) in prints {
            if let Some(row) = self.numbers.number_of(id)
                && self.prints.get(&id) != Some(&print)
            {
                dirty.insert(crate::lines::chunk_of(row));
            }
        }
        self.prints = prints.iter().copied().collect();
        let live: std::collections::BTreeSet<u32> = self
            .numbers
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, id)| **id != FREE_ROW)
            .map(|(row, _)| crate::lines::chunk_of(row as u32))
            .collect();
        if !key_same {
            dirty.extend(self.chunks.keys().copied());
            dirty.extend(live.iter().copied());
        }
        self.key = Some(key);
        self.chunks.retain(|chunk, _| !dirty.contains(chunk));
        let map = self.numbers.as_map();
        let mut drawn = Vec::new();
        for chunk in dirty {
            if live.contains(&chunk) {
                self.chunks
                    .insert(chunk, std::sync::Arc::new(draw(&map, chunk)));
                drawn.push(chunk);
            }
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Objects 0..300, one per chunk slot, drawn as the sorted ids in each chunk.
    fn ids_in(map: &std::collections::HashMap<u64, u32>, chunk: u32) -> Vec<u64> {
        let mut ids: Vec<u64> = map
            .iter()
            .filter(|(_, row)| crate::lines::chunk_of(**row) == chunk)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// A first update draws every chunk; a changed object draws only its chunk; a removed one
    /// draws only the chunk its number was in; a changed key draws them all again.
    #[test]
    fn an_edit_draws_only_the_chunks_it_touches() {
        let key = SceneKey::new(None, vec![], [0.0; 3]);
        let mut prints: Vec<(u64, u64)> = (0..300).map(|id| (id, 1)).collect();
        let mut chunks: SceneChunks<Vec<u64>> = SceneChunks::default();
        assert_eq!(chunks.update(key.clone(), &prints, ids_in), vec![0, 1]);
        assert_eq!(chunks.chunks()[&1].len(), 44);

        prints[5].1 = 2;
        assert_eq!(chunks.update(key.clone(), &prints, ids_in), vec![0]);

        prints.remove(5);
        assert_eq!(chunks.update(key.clone(), &prints, ids_in), vec![0]);
        assert!(!chunks.chunks()[&0].contains(&5));

        let moved = SceneKey::new(None, vec![], [1000.0, 0.0, 0.0]);
        assert_eq!(chunks.update(moved, &prints, ids_in), vec![0, 1]);
    }

    /// Hidden layers are part of the key, whatever order they are given in.
    #[test]
    fn hidden_layers_are_part_of_the_key() {
        assert_eq!(
            SceneKey::new(Some(3), vec![9, 2, 9], [0.0; 3]),
            SceneKey::new(Some(3), vec![2, 9], [0.0; 3]),
        );
        assert_ne!(
            SceneKey::new(None, vec![2], [0.0; 3]),
            SceneKey::new(Some(3), vec![2], [0.0; 3]),
        );
    }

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

impl SceneKey {
    /// The same key, for a drawing that is a plan (or not): the plan's marks show only in plans.
    #[must_use]
    pub fn with_plan(mut self, plan: bool) -> Self {
        self.plan = plan;
        self
    }
}

#[cfg(test)]
mod plan_key_tests {
    use super::SceneKey;

    #[test]
    fn a_plan_and_a_model_drawing_have_different_keys() {
        let model = SceneKey::new(None, vec![], [0.0; 3]);
        assert_ne!(model, SceneKey::new(None, vec![], [0.0; 3]).with_plan(true));
        assert_eq!(
            model,
            SceneKey::new(None, vec![], [0.0; 3]).with_plan(false)
        );
    }
}
