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
        let Some(name) = self.panes[pane].named.clone() else {
            return Arc::default();
        };
        let Some(layers) = self
            .doc
            .saved_view(&name)
            .and_then(|view| view.hidden_layers.clone())
        else {
            return Arc::default();
        };
        let state = self.doc.state();
        let ids = hidden_layer_ids(&state.layers, &layers);
        if ids.is_empty() {
            return Arc::default();
        }
        let mut objects: Vec<u64> = state
            .objects
            .iter()
            .filter(|object| is_hidden_on(object.layer, &ids))
            .map(|object| object.id)
            .collect();
        objects.sort_unstable();
        let cached = &mut self.panes[pane].hidden;
        if **cached != objects {
            *cached = Arc::new(objects);
        }
        Arc::clone(cached)
    }
}
