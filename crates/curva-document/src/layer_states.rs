//! Layer states, as Rhino's: every layer's settings kept under a name, to go back to (spec
//! `ui-frame.md`, step 7c), and one layer's settings given to others.

use crate::{Document, Layer};
use serde::{Deserialize, Serialize};

/// Every layer's settings as they were, under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerState {
    /// What it is called.
    pub name: String,
    /// The layers as they were, found again by their ids.
    pub layers: Vec<Layer>,
    /// The layer new objects went on.
    pub current: u64,
}

impl Document {
    /// The layer states kept, in the order they were made.
    #[must_use]
    pub fn layer_states(&self) -> &[LayerState] {
        &self.state.layer_states
    }

    /// Keeps every layer's settings under `name`, in place of the state of that name if there is
    /// one. An empty name keeps nothing.
    pub fn keep_layer_state(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let kept = LayerState {
            name: name.to_owned(),
            layers: self.state.layers.clone(),
            current: self.state.current_layer,
        };
        let states = &mut self.state.layer_states;
        match states.iter_mut().find(|s| s.name == name) {
            Some(held) => *held = kept,
            None => states.push(kept),
        }
    }

    /// Gives the layers the settings they had in the state called `name`. Their names and places
    /// in the tree stay, as do layers made since. Returns whether there is such a state.
    pub fn restore_layer_state(&mut self, name: &str) -> bool {
        let states = &self.state.layer_states;
        let Some(kept) = states.iter().find(|s| s.name == name).cloned() else {
            return false;
        };
        for layer in &mut self.state.layers {
            if let Some(was) = kept.layers.iter().find(|l| l.id == layer.id) {
                layer.visible = was.visible;
                layer.locked = was.locked;
                layer.off_in_new_details = was.off_in_new_details;
                layer.take_look(was);
            }
        }
        if self.state.layer(kept.current).is_some() {
            self.state.current_layer = kept.current;
        }
        // The current layer is never hidden or locked, even when the state saved it so.
        let current = self.state.current_layer;
        if let Some(layer) = self.state.layers.iter_mut().find(|l| l.id == current) {
            layer.visible = true;
            layer.locked = false;
        }
        true
    }

    /// Forgets the layer state called `name`.
    pub fn delete_layer_state(&mut self, name: &str) {
        self.state.layer_states.retain(|s| s.name != name);
    }

    /// Gives layer `id` the look of layer `from`: its colours, linetype, print width and section
    /// style.
    pub fn match_layer(&mut self, id: u64, from: u64) {
        let Some(from) = self.state.layer(from).cloned() else {
            return;
        };
        if let Some(layer) = self.state.layers.iter_mut().find(|l| l.id == id) {
            layer.take_look(&from);
        }
    }
}

impl Layer {
    /// Takes how `from` draws and prints its objects.
    fn take_look(&mut self, from: &Self) {
        self.colour = from.colour;
        self.linetype = from.linetype;
        self.print_colour = from.print_colour;
        self.print_width = from.print_width;
        self.section.clone_from(&from.section);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::{Detail, paper_size};

    #[test]
    fn a_kept_state_brings_every_layers_settings_back() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        doc.set_layer_colour(walls, [1.0, 0.0, 0.0]);
        doc.set_layer_print_colour(walls, Some([0.0; 3]));
        doc.set_current_layer(walls);
        doc.keep_layer_state("Plan");
        let doors = doc.add_layer("Doors".to_owned());
        doc.set_current_layer(doors);
        doc.set_layer_visible(walls, false);
        doc.set_layer_colour(walls, [0.0, 0.0, 1.0]);
        doc.set_layer_print_colour(walls, None);
        doc.rename_layer(walls, "Outer walls".to_owned());
        doc.set_layer_colour(doors, [0.0, 1.0, 0.0]);
        assert!(doc.restore_layer_state("Plan"));
        let layer = doc.state().layer(walls).unwrap();
        assert!(layer.visible);
        assert_eq!(layer.colour, [1.0, 0.0, 0.0]);
        assert_eq!(layer.print_colour, Some([0.0; 3]));
        assert_eq!(layer.name, "Outer walls", "a name is not a setting");
        let made_since = doc.state().layer(doors).unwrap();
        assert_eq!(made_since.colour, [0.0, 1.0, 0.0]);
        assert_eq!(doc.current_layer(), walls);
        assert!(!doc.restore_layer_state("Elevation"));
    }

    #[test]
    fn the_current_layer_is_never_left_locked_or_hidden_by_a_restored_state() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let doors = doc.add_layer("Doors".to_owned());
        doc.set_current_layer(walls);
        doc.set_layer_locked(doors, true);
        doc.keep_layer_state("Plan");
        doc.set_layer_locked(doors, false);
        doc.set_current_layer(doors);
        doc.delete_layer(walls);
        assert!(doc.restore_layer_state("Plan"));
        assert_eq!(doc.current_layer(), doors);
        let layer = doc.state().layer(doors).unwrap();
        assert!(!layer.locked && layer.visible);
    }

    #[test]
    fn a_state_kept_again_takes_the_place_of_the_old_one_and_files_keep_it() {
        let mut doc = Document::default();
        let notes = doc.add_layer("Notes".to_owned());
        doc.keep_layer_state("Plan");
        doc.set_layer_locked(notes, true);
        doc.keep_layer_state(" Plan ");
        doc.keep_layer_state("  ");
        assert_eq!(doc.layer_states().len(), 1);
        assert!(doc.layer_states()[0].layers[1].locked);
        let text = serde_json::to_string(doc.state()).unwrap();
        let read: crate::State = serde_json::from_str(&text).unwrap();
        assert_eq!(&read, doc.state());
        doc.delete_layer_state("Plan");
        assert!(doc.layer_states().is_empty());
    }

    #[test]
    fn a_matched_layer_looks_as_the_other_and_keeps_its_name() {
        let mut doc = Document::default();
        let (a, b) = (doc.add_layer("A".into()), doc.add_layer("B".into()));
        doc.set_layer_colour(a, [0.5, 0.0, 0.5]);
        doc.set_layer_print_width(a, Some(0.5));
        doc.match_layer(b, a);
        let layer = doc.state().layer(b).unwrap();
        assert_eq!(
            (layer.colour, layer.print_width),
            ([0.5, 0.0, 0.5], Some(0.5))
        );
        assert_eq!(layer.name, "B");
    }

    #[test]
    fn an_object_prints_in_its_own_colour_then_its_layers_for_printing_then_its_layers() {
        let mut doc = Document::default();
        let line = crate::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        let id = doc.add(line);
        doc.set_layer_colour(0, [1.0, 0.0, 0.0]);
        let printed = |doc: &Document| {
            let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
            doc.state().object_print_colour(object)
        };
        assert_eq!(printed(&doc), [1.0, 0.0, 0.0]);
        doc.set_layer_print_colour(0, Some([0.0; 3]));
        assert_eq!(printed(&doc), [0.0; 3]);
        doc.set_colour(&[id], Some([0.0, 1.0, 0.0]));
        assert_eq!(printed(&doc), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_new_detail_hides_the_layers_that_are_off_in_new_details() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        let notes = doc.add_layer("Notes".to_owned());
        doc.set_layer_off_in_new_details(notes, true);
        doc.add_detail(
            sheet,
            Detail {
                frame: 7,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 100.0,
                scale: None,
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
                view: None,
            },
        );
        assert_eq!(doc.detail_of(7).unwrap().1.hidden_layers, [notes]);
    }
}
