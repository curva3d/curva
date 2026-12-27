//! Layer states, as Rhino's Layer States: each layer's visibility, lock, colour, linetype and print
//! width saved under a name and restored later. A layer added since a state was saved is left alone.

use crate::Document;
use serde::{Deserialize, Serialize};

/// A layer state: a name and what each layer was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerState {
    /// The name the state is saved under.
    pub name: String,
    /// What each layer was when the state was saved.
    pub layers: Vec<SavedLayer>,
}

/// One layer as a layer state keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedLayer {
    /// The layer's id.
    pub id: u64,
    /// Whether the layer was shown.
    pub visible: bool,
    /// Whether the layer was locked.
    pub locked: bool,
    /// The layer's colour.
    pub colour: [f32; 3],
    /// The layer's linetype.
    pub linetype: crate::Linetype,
    /// The layer's print width, if it had one.
    pub print_width: Option<f64>,
}

impl Document {
    /// Saves every layer's state under `name`, replacing a state of that name. Returns how many
    /// layers it holds.
    pub fn save_layer_state(&mut self, name: &str) -> usize {
        let layers: Vec<SavedLayer> = self
            .state
            .layers
            .iter()
            .map(|layer| SavedLayer {
                id: layer.id,
                visible: layer.visible,
                locked: layer.locked,
                colour: layer.colour,
                linetype: layer.linetype.clone(),
                print_width: layer.print_width,
            })
            .collect();
        let count = layers.len();
        let state = LayerState {
            name: name.to_owned(),
            layers,
        };
        match self
            .state
            .layer_states
            .iter_mut()
            .find(|saved| saved.name == name)
        {
            Some(existing) => *existing = state,
            None => self.state.layer_states.push(state),
        }
        count
    }

    /// Restores the layer state called `name`: each layer it holds gets its visibility, lock,
    /// colour, linetype and print width back. Layers added since are left alone. The current layer
    /// is kept on, as it cannot be turned off. Returns false when there is no such state.
    pub fn restore_layer_state(&mut self, name: &str) -> bool {
        let Some(saved) = self
            .state
            .layer_states
            .iter()
            .find(|state| state.name == name)
            .cloned()
        else {
            return false;
        };
        for want in &saved.layers {
            if let Some(layer) = self.layer_mut(want.id) {
                layer.visible = want.visible;
                layer.locked = want.locked;
                layer.colour = want.colour;
                layer.linetype = want.linetype.clone();
                layer.print_width = want.print_width;
            }
        }
        let current = self.state.current_layer;
        if let Some(layer) = self.layer_mut(current) {
            layer.visible = true;
        }
        let shown = self.selectable();
        self.selection.retain(|id| shown.contains(id));
        true
    }

    /// Renames a layer state. Returns false when there is no state called `old`, or one already
    /// called `new`.
    pub fn rename_layer_state(&mut self, old: &str, new: &str) -> bool {
        if self.state.layer_states.iter().any(|s| s.name == new)
            || !self.state.layer_states.iter().any(|s| s.name == old)
        {
            return false;
        }
        for state in &mut self.state.layer_states {
            if state.name == old {
                state.name = new.to_owned();
            }
        }
        true
    }

    /// Deletes a layer state. Returns whether it existed.
    pub fn delete_layer_state(&mut self, name: &str) -> bool {
        let before = self.state.layer_states.len();
        self.state.layer_states.retain(|state| state.name != name);
        self.state.layer_states.len() != before
    }

    /// The names of the layer states, in the order they were saved.
    #[must_use]
    pub fn layer_state_names(&self) -> Vec<String> {
        self.state
            .layer_states
            .iter()
            .map(|state| state.name.clone())
            .collect()
    }
}
