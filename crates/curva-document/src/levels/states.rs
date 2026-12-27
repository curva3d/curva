//! The saved states of the levels: which levels are hidden and locked, kept under a name, and
//! brought back by it. Undone with the model.

use super::*;

impl Document {
    /// Saves the hidden and locked flags of every level as a named state. False when the name is
    /// empty or already taken.
    pub fn save_level_state(&mut self, name: &str) -> bool {
        let name = name.trim();
        let levels = &mut self.state.levels;
        if name.is_empty() || levels.states.iter().any(|s| s.name == name) {
            return false;
        }
        let covered = levels
            .list
            .iter()
            .map(|l| (l.id, l.hidden, l.locked))
            .collect();
        levels.states.push(LevelState {
            name: name.to_owned(),
            levels: covered,
        });
        true
    }

    /// Restores a saved state: the flags of the levels it covers. The current level stays shown, as
    /// it cannot be hidden; levels it does not cover keep their flags. The caller records the change
    /// once, so one undo takes it back. False when there is no such state.
    pub fn restore_level_state(&mut self, name: &str) -> bool {
        let levels = &mut self.state.levels;
        let Some(state) = levels.states.iter().find(|s| s.name == name).cloned() else {
            return false;
        };
        for (id, hidden, locked) in state.levels {
            let current = levels.current == Some(id);
            if let Some(level) = levels.list.iter_mut().find(|l| l.id == id) {
                level.hidden = hidden && !current;
                level.locked = locked;
            }
        }
        true
    }

    /// Deletes a saved state. False when there is none by that name.
    pub fn delete_level_state(&mut self, name: &str) -> bool {
        let states = &mut self.state.levels.states;
        let before = states.len();
        states.retain(|s| s.name != name);
        states.len() != before
    }

    /// The saved states' names, oldest first.
    #[must_use]
    pub fn level_state_names(&self) -> Vec<String> {
        self.state
            .levels
            .states
            .iter()
            .map(|s| s.name.clone())
            .collect()
    }
}
