//! The objects one pane hides by its own layers (spec `sublayers.md`, "In this view"). A pane that
//! shows a saved view hides the layers that view hides, and only in that pane: the other panes
//! draw the same objects. The list is handed to the graphics card as a selection-table bit
//! (`Drawing::hidden`), so nothing is redrawn or re-sent when no pane hides a layer.

use std::sync::Arc;

use curva_viewport::{hidden_layer_ids, is_hidden_on};

use crate::Curva;

impl Curva {
    /// The objects `pane` hides by its own layers, sorted by id. Empty, and shared at no cost, when
    /// the pane hides no layer. The same list is kept while it stays the same, so the table is
    /// written only when it changes.
    pub(crate) fn pane_hidden_objects(&mut self, pane: usize) -> Arc<Vec<u64>> {
        let objects = self.hidden_object_ids(pane);
        // Kept as it is when unchanged, so an empty list stays the pane's shared empty one.
        let cached = &mut self.panes[pane].hidden;
        if **cached != objects {
            *cached = Arc::new(objects);
        }
        Arc::clone(cached)
    }

    /// The ids of the objects `pane` hides by the layers of the view it shows, sorted. Empty when
    /// it shows no saved view or that view hides no layer.
    fn hidden_object_ids(&self, pane: usize) -> Vec<u64> {
        let Some(name) = self.panes[pane].named.as_deref() else {
            return Vec::new();
        };
        let Some(layers) = self
            .doc
            .saved_view(name)
            .and_then(|view| view.hidden_layers.as_deref())
        else {
            return Vec::new();
        };
        let state = self.doc.state();
        let ids = hidden_layer_ids(&state.layers, layers);
        let mut objects: Vec<u64> = state
            .objects
            .iter()
            .filter(|object| is_hidden_on(object.layer, &ids))
            .map(|object| object.id)
            .collect();
        objects.sort_unstable();
        objects
    }
}

/// `ids` without the objects `hidden` lists, which is sorted, as a pane's list is. Every pick a
/// pane makes goes through this, so a hidden object cannot be picked in that pane.
pub(crate) fn without_hidden(ids: Vec<u64>, hidden: &[u64]) -> Vec<u64> {
    if hidden.is_empty() {
        return ids;
    }
    ids.into_iter()
        .filter(|id| hidden.binary_search(id).is_err())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::without_hidden;

    #[test]
    fn a_hidden_object_is_taken_out_and_the_rest_stay() {
        assert_eq!(without_hidden(vec![3, 5, 9], &[5]), vec![3, 9]);
    }

    #[test]
    fn nothing_hidden_changes_nothing() {
        assert_eq!(without_hidden(vec![3, 5, 9], &[]), vec![3, 5, 9]);
    }

    #[test]
    fn a_hidden_object_not_picked_stays_out_and_an_unknown_one_is_harmless() {
        assert_eq!(without_hidden(vec![3], &[5, 8]), vec![3]);
    }
}
