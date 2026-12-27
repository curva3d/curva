//! The switches that decide whether a level's objects move with its elevation: the level's own
//! Linked switch and each object's Moves with its level switch. Both are on by default; a set of
//! switched-off levels or objects stays empty, so files without any are unchanged.

use crate::Document;
use crate::levels::Levels;

impl Levels {
    /// Whether the level moves its objects when its elevation changes. On by default.
    #[must_use]
    pub fn linked(&self, level: u64) -> bool {
        !self.fixed_levels.contains(&level)
    }

    /// Whether an object moves with its level. On by default.
    #[must_use]
    pub fn moves_with_level(&self, object: u64) -> bool {
        !self.fixed_objects.contains(&object)
    }

    /// Sets whether the level moves its objects, as the level's switch.
    pub fn set_linked(&mut self, level: u64, linked: bool) {
        if linked {
            self.fixed_levels.remove(&level);
        } else {
            self.fixed_levels.insert(level);
        }
    }

    /// Drops the switch of a deleted object, so that nothing is left behind for it.
    pub fn forget_object(&mut self, object: u64) {
        self.fixed_objects.remove(&object);
    }

    /// Sets whether an object moves with its level.
    pub fn set_moves_with_level(&mut self, object: u64, moves: bool) {
        if moves {
            self.fixed_objects.remove(&object);
        } else {
            self.fixed_objects.insert(object);
        }
    }
}

impl Document {
    /// Whether an object moves with its level: its own switch and its level's are both on.
    #[must_use]
    pub fn moves_with_level(&self, id: u64) -> bool {
        self.state.levels.moves_with_level(id)
    }

    /// Turns a level's switch, which decides whether its objects move with its elevation. The caller
    /// records the undo step. False when there is no such level.
    pub fn set_level_linked(&mut self, id: u64, linked: bool) -> bool {
        if self.state.levels.get(id).is_none() {
            return false;
        }
        self.state.levels.set_linked(id, linked);
        // Its sub-levels, and their sub-levels in turn, follow it.
        let mut below = vec![id];
        let mut found: Vec<u64> = Vec::new();
        while let Some(at) = below.pop() {
            let subs: Vec<u64> = self
                .state
                .levels
                .list
                .iter()
                .filter(|l| l.parent == Some(at))
                .map(|l| l.id)
                .collect();
            for sub in subs {
                if !found.contains(&sub) {
                    found.push(sub);
                    below.push(sub);
                }
            }
        }
        for sub in found {
            self.state.levels.set_linked(sub, linked);
        }
        true
    }

    /// Turns the switch "Moves with its level" of each of `ids` that is on a level. Returns how many were
    /// set. Turning it off or on moves nothing: it only decides what the next change of the level does.
    pub fn set_moves_with_level(&mut self, ids: &[u64], moves: bool) -> usize {
        let placed: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|&id| self.is_on_a_level(id))
            .collect();
        for &id in &placed {
            self.state.levels.set_moves_with_level(id, moves);
        }
        placed.len()
    }

    /// Whether `id` is a wall, slab or plain object placed on a level.
    #[must_use]
    pub fn is_on_a_level(&self, id: u64) -> bool {
        match self.opo_object(id) {
            Some(opo) => opo.level.is_some(),
            None => self
                .state
                .objects
                .iter()
                .any(|o| o.id == id && o.level.is_some()),
        }
    }
}
