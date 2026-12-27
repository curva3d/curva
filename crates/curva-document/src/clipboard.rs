//! Copied objects as text, so that another Curva window can paste them: the objects with their
//! memory, the names and colours of the layers they are on, the unit they are drawn in and the
//! document they came from. Layers are matched by name in the document they are pasted into,
//! made if missing. Shapes are scaled from the copying document's unit to the pasting one's, so
//! they keep their real size.
//!
//! Not carried yet: annotation styles, architecture styles, materials, line types, block
//! definitions and levels. Their ids in a pasted object mean nothing in the pasting document, so
//! an object that uses them is pasted with the id it had, as the document has it.

use crate::{Document, Object, Recipe, Shape, Unit};
use curva_kernel::Similarity;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What the text of a copy starts with, so a paste can tell a Curva clip from other text.
pub const PREFIX: &str = "Curva objects v1:";

/// The version of the clip text this Curva writes. A clip of another version is not pasted.
pub const VERSION: u32 = 1;

/// What Curva copies: objects, the layers they are on, the unit they are drawn in and the
/// document they are from.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Clip {
    /// The version of this clip text.
    pub version: u32,
    /// The document the objects were copied from, as its identity.
    pub source: u64,
    /// The unit the objects were drawn in.
    pub unit: Unit,
    /// Each object with its memory, as it was copied.
    pub objects: Vec<(Object, Option<Recipe>)>,
    /// The layers the objects were on: their id in the copying document, name and colour.
    pub layers: Vec<(u64, String, [f32; 3])>,
}

/// What a paste did: the new objects and how many were left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pasted {
    /// The new objects' ids, in order.
    pub added: Vec<u64>,
    /// Objects left out: a door or window whose wall is not in the clip.
    pub left_out: usize,
}

/// Whether a clipboard text is a Curva clip.
#[must_use]
pub fn is_clip(text: &str) -> bool {
    text.starts_with(PREFIX)
}

impl Clip {
    /// A clip of `objects` (with their memory) from a document in `unit`.
    #[must_use]
    pub fn new(
        source: u64,
        unit: Unit,
        objects: Vec<(Object, Option<Recipe>)>,
        layers: Vec<(u64, String, [f32; 3])>,
    ) -> Self {
        Self {
            version: VERSION,
            source,
            unit,
            objects,
            layers,
        }
    }

    /// The text to put on the system clipboard, or `None` if the clip cannot be written.
    #[must_use]
    pub fn encode(&self) -> Option<String> {
        serde_json::to_string(self)
            .ok()
            .map(|json| format!("{PREFIX}{json}"))
    }

    /// The clip a clipboard text holds, or a plain message saying why it cannot be pasted.
    ///
    /// # Errors
    /// When the text is not a Curva clip, cannot be read, or is of another version.
    pub fn decode(text: &str) -> Result<Self, String> {
        let body = text
            .strip_prefix(PREFIX)
            .ok_or_else(|| "The clipboard does not hold Curva objects.".to_owned())?;
        let clip: Self = serde_json::from_str(body)
            .map_err(|_| "The copied Curva objects could not be read. Copy them again.".to_owned())?;
        if clip.version != VERSION {
            return Err(format!(
                "The copied Curva objects are of version {} and this Curva reads version {VERSION}. Copy them again.",
                clip.version
            ));
        }
        Ok(clip)
    }
}

/// How many of `to` one of `from` is, for lengths and coordinates.
fn factor(from: Unit, to: Unit) -> f64 {
    from.millimetres() / to.millimetres()
}

impl Document {
    /// Pastes a clip, as copied from any document. Each object goes to the layer of its name
    /// here, made if there is none; objects with no layer in the clip go on the current one.
    /// Shapes are scaled from the clip's unit to this document's. A door or window whose wall is
    /// not in the clip is left out.
    pub fn paste_clip(&mut self, clip: &Clip) -> Pasted {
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
        let scale = factor(clip.unit, self.state().unit);
        let here: BTreeSet<u64> = clip.objects.iter().map(|(object, _)| object.id).collect();
        let mut left_out = 0;
        let mut mapped: Vec<(Object, Option<Recipe>)> = Vec::new();
        for (object, memory) in &clip.objects {
            if let Shape::Opo(opo) = &object.shape
                && opo.host.is_some_and(|host| !here.contains(&host.wall))
            {
                left_out += 1;
                continue;
            }
            let mut object = object.clone();
            object.layer = layers.get(&object.layer).copied().unwrap_or(current);
            if (scale - 1.0).abs() > f64::EPSILON {
                object.shape = object
                    .shape
                    .mapped(&Similarity::scaling([0.0; 3], scale));
            }
            mapped.push((object, memory.clone()));
        }
        let added = self.paste(clip.source, &mapped);
        Pasted { added, left_out }
    }
}

#[cfg(test)]
mod tests {
    use super::{Clip, is_clip};
    use crate::opo::{Host, OpoObject};
    use crate::{Document, Shape, Unit};
    use curva_kernel::Curve;

    /// A clip of the objects `ids` of `from`, as the app copies them.
    fn clip_of(from: &Document, ids: &[u64]) -> Clip {
        let objects = ids
            .iter()
            .filter_map(|&id| {
                let object = (**from.state().object(id)?).clone();
                Some((object, from.copy_memory_of(id)))
            })
            .collect();
        let layers = from
            .layers()
            .iter()
            .map(|layer| (layer.id, layer.name.clone(), layer.colour))
            .collect();
        Clip::new(from.identity(), from.state().unit, objects, layers)
    }

    #[test]
    fn a_clip_round_trips_through_its_text() {
        let mut from = Document::default();
        let line = from.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        let text = clip_of(&from, &[line]).encode().unwrap();
        assert!(is_clip(&text));
        let decoded = Clip::decode(&text).unwrap();
        assert_eq!(decoded.objects.len(), 1);
    }

    #[test]
    fn other_or_damaged_text_gives_a_message_and_no_clip() {
        assert!(Clip::decode("C:\\models\\house.3dm").is_err());
        let damaged = format!("{}{{not json", super::PREFIX);
        assert!(Clip::decode(&damaged).unwrap_err().contains("could not be read"));
    }

    #[test]
    fn a_clip_of_another_version_is_refused_with_a_message() {
        let mut clip = clip_of(&Document::default(), &[]);
        clip.version = 99;
        let text = clip.encode().unwrap();
        assert!(Clip::decode(&text).unwrap_err().contains("version 99"));
    }

    #[test]
    fn a_line_copied_from_a_millimetre_model_keeps_its_size_in_a_metre_model() {
        // A 1000 mm line in a millimetre model is 1 m long in a metre model.
        let mut from = Document::default();
        let line = from.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        let clip = clip_of(&from, &[line]);
        let mut to = Document::default();
        to.set_unit(Unit::Metres, false);
        let pasted = to.paste_clip(&clip);
        assert_eq!(pasted.added.len(), 1);
        let end = to
            .state()
            .object(pasted.added[0])
            .unwrap()
            .curve()
            .unwrap()
            .control_points()
            .unwrap()[1];
        assert!((end[0] - 1.0).abs() < 1e-9, "the end is at {}", end[0]);
    }

    #[test]
    fn a_door_pasted_with_its_wall_is_hosted_by_the_pasted_wall() {
        let mut from = Document::default();
        let wall = from.add_opo(OpoObject::new("IfcWall"));
        let mut door = OpoObject::new("IfcDoor");
        door.host = Some(Host::new(wall, 0.5));
        let door_id = from.add_opo(door);
        let clip = clip_of(&from, &[wall, door_id]);
        let mut to = Document::default();
        let pasted = to.paste_clip(&clip);
        assert_eq!(pasted.left_out, 0);
        assert_eq!(pasted.added.len(), 2);
        let door_host = match &to.state().object(pasted.added[1]).unwrap().shape {
            Shape::Opo(opo) => opo.host.unwrap().wall,
            _ => panic!("the door is not an opening"),
        };
        assert_eq!(door_host, pasted.added[0]);
    }

    #[test]
    fn a_door_without_its_wall_is_left_out_and_counted() {
        let mut from = Document::default();
        let wall = from.add_opo(OpoObject::new("IfcWall"));
        let mut door = OpoObject::new("IfcDoor");
        door.host = Some(Host::new(wall, 0.5));
        let door_id = from.add_opo(door);
        let clip = clip_of(&from, &[door_id]);
        let mut to = Document::default();
        let pasted = to.paste_clip(&clip);
        assert!(pasted.added.is_empty());
        assert_eq!(pasted.left_out, 1);
    }
}
