//! Copied objects as text, so that another Curva window can paste them: the objects with their
//! memory, the names and colours of the layers they are on, and which document they came from.
//! Layers are matched by name in the document they are pasted into, made if missing, so the
//! objects land on the layers they were on.

use crate::{Document, Object, Recipe};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the text of a copy starts with, so a paste can tell a Curva clip from other text.
pub const PREFIX: &str = "Curva objects v1:";

/// What Curva copies: objects, the layers they are on and the document they are from.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Clip {
    /// The document the objects were copied from, as its identity.
    pub source: u64,
    /// Each object with its memory, as it was copied.
    pub objects: Vec<(Object, Option<Recipe>)>,
    /// The layers the objects were on: their id in the copying document, name and colour.
    pub layers: Vec<(u64, String, [f32; 3])>,
}

/// Whether a clipboard text is a Curva clip.
#[must_use]
pub fn is_clip(text: &str) -> bool {
    text.starts_with(PREFIX)
}

impl Clip {
    /// The text to put on the system clipboard, or `None` if the clip cannot be written.
    #[must_use]
    pub fn encode(&self) -> Option<String> {
        serde_json::to_string(self)
            .ok()
            .map(|json| format!("{PREFIX}{json}"))
    }

    /// The clip a clipboard text holds, if it holds one.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        serde_json::from_str(text.strip_prefix(PREFIX)?).ok()
    }
}

impl Document {
    /// Pastes a clip, as copied from any document: each object goes to the layer of its name
    /// here, made if there is none, and objects with no layer in the clip go on the current one.
    pub fn paste_clip(&mut self, clip: &Clip) -> Vec<u64> {
        let mut layers = BTreeMap::new();
        for (old, name, colour) in &clip.layers {
            let id = match self.state().layer_named(name) {
                Some(id) => id,
                None => {
                    let id = self.add_layer(name.clone());
                    self.set_layer_colour(id, *colour);
                    id
                }
            };
            layers.insert(*old, id);
        }
        let current = self.current_layer();
        let mapped: Vec<(Object, Option<Recipe>)> = clip
            .objects
            .iter()
            .map(|(object, memory)| {
                let mut object = object.clone();
                object.layer = layers.get(&object.layer).copied().unwrap_or(current);
                (object, memory.clone())
            })
            .collect();
        self.paste(clip.source, &mapped)
    }
}

#[cfg(test)]
mod tests {
    use super::{Clip, is_clip};
    use crate::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_clip_pasted_into_another_document_lands_on_the_layer_of_its_name() {
        let mut from = Document::default();
        let walls = from.add_layer("Walls".to_owned());
        let line = from.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        from.move_to_layer(&[line], walls);
        from.select(&[line]);
        let clip = Clip {
            source: from.identity(),
            objects: from
                .selection()
                .iter()
                .filter_map(|&id| {
                    let object = (**from.state().object(id)?).clone();
                    Some((object, from.copy_memory_of(id)))
                })
                .collect(),
            layers: from
                .layers()
                .iter()
                .filter(|layer| layer.id == walls)
                .map(|layer| (layer.id, layer.name.clone(), layer.colour))
                .collect(),
        };
        let text = clip.encode().unwrap();
        assert!(is_clip(&text));
        let decoded = Clip::decode(&text).unwrap();

        let mut to = Document::default();
        let added = to.paste_clip(&decoded);
        assert_eq!(added.len(), 1);
        let target = to.state().object(added[0]).unwrap().layer;
        assert_eq!(to.state().layer_named("Walls"), Some(target));
    }

    #[test]
    fn other_text_is_not_a_clip() {
        assert!(!is_clip("C:\\models\\house.3dm"));
        assert!(Clip::decode("C:\\models\\house.3dm").is_none());
    }
}
