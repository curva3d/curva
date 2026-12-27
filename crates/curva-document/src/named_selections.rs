//! Named selections, as Rhino's named selection sets: a selection saved under a name and selected
//! again later. An object deleted since drops out of the set.

use crate::Document;

impl Document {
    /// Saves the current selection under `name`, replacing a set of that name. Returns how many
    /// objects it holds.
    pub fn save_named_selection(&mut self, name: &str) -> usize {
        let ids = self.selection();
        let count = ids.len();
        match self
            .state
            .named_selections
            .iter_mut()
            .find(|(saved, _)| saved == name)
        {
            Some(entry) => entry.1 = ids,
            None => self.state.named_selections.push((name.to_owned(), ids)),
        }
        count
    }

    /// The objects a named selection holds that still exist. `None` when there is no such name.
    #[must_use]
    pub fn named_selection(&self, name: &str) -> Option<Vec<u64>> {
        let (_, ids) = self
            .state
            .named_selections
            .iter()
            .find(|(saved, _)| saved == name)?;
        Some(
            ids.iter()
                .copied()
                .filter(|id| self.state.objects.iter().any(|o| o.id == *id))
                .collect(),
        )
    }

    /// Deletes a named selection. Returns whether it existed.
    pub fn delete_named_selection(&mut self, name: &str) -> bool {
        let before = self.state.named_selections.len();
        self.state
            .named_selections
            .retain(|(saved, _)| saved != name);
        self.state.named_selections.len() != before
    }

    /// The names of the named selections, in the order they were saved.
    #[must_use]
    pub fn named_selection_names(&self) -> Vec<String> {
        self.state
            .named_selections
            .iter()
            .map(|(saved, _)| saved.clone())
            .collect()
    }
}
