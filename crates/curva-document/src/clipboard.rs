//! Copied objects as text, so that another Curva window can paste them. A clip is a small
//! document (a `State`) holding the chosen objects and only the table entries they use: layers,
//! annotation styles, line types and architecture types. Pasting merges it into the target with
//! `Document::merge_from`: each table entry with the same name keeps the target's, the others are
//! added, and object references are mapped to what the target has. Shapes are scaled from the
//! clip's unit to the target's, so they keep their real size.
//!
//! Not carried yet: block definitions (instances are left out), levels (no object refers to
//! one), groups, recipes, live booleans and ties; an object that held one of those comes in
//! without it. Architecture object values in the document's own fields are not rescaled.

use crate::{Document, Linetype, Object, Shape, State, Unit};
use curva_kernel::Similarity;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What the text of a copy starts with, so a paste can tell a Curva clip from other text.
pub const PREFIX: &str = "Curva objects v1:";

/// The version of the clip text this Curva writes. A clip of another version is not pasted.
pub const VERSION: u32 = 1;

/// What Curva copies: a small document of the objects and the table entries they use.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Clip {
    /// The version of this clip text.
    pub version: u32,
    /// The document the objects were copied from, as its identity.
    pub source: u64,
    /// The unit the objects were drawn in.
    pub unit: Unit,
    /// The objects and the table entries they use.
    pub state: State,
}

/// What a paste did: the new objects and how many were left out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pasted {
    /// The new objects' ids, in order.
    pub added: Vec<u64>,
    /// Objects left out: a door or window whose wall is not in the clip, or an instance of a
    /// block, which is not carried yet.
    pub left_out: usize,
}

/// Whether a clipboard text is a Curva clip.
#[must_use]
pub fn is_clip(text: &str) -> bool {
    text.starts_with(PREFIX)
}

impl Clip {
    /// A clip of `state` from a document in `unit`.
    #[must_use]
    pub fn new(source: u64, unit: Unit, state: State) -> Self {
        Self {
            version: VERSION,
            source,
            unit,
            state,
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
        let clip: Self = serde_json::from_str(body).map_err(|_| {
            "The copied Curva objects could not be read. Copy them again.".to_owned()
        })?;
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

/// The line type `line` as a clip holds it: its definition copied into `state` once, with its
/// index there. A line type the source does not have is continuous.
fn carry_linetype(
    source: &State,
    state: &mut State,
    map: &mut BTreeMap<usize, usize>,
    line: Linetype,
) -> Linetype {
    let Linetype::Custom(index) = line else {
        return line;
    };
    let index = usize::from(index);
    if let Some(&kept) = map.get(&index) {
        return Linetype::Custom(u16::try_from(kept).unwrap_or(0));
    }
    let Some(definition) = source.linetypes.get(index) else {
        return Linetype::Continuous;
    };
    let kept = state.linetypes.len();
    state.linetypes.push(definition.clone());
    map.insert(index, kept);
    Linetype::Custom(u16::try_from(kept).unwrap_or(0))
}

/// A line type of a clip, as the target has it, by the index the clip gave it.
fn mapped_linetype(line: Linetype, lines: &BTreeMap<usize, usize>) -> Linetype {
    match line {
        Linetype::Custom(index) => lines
            .get(&usize::from(index))
            .map_or(Linetype::Continuous, |kept| {
                Linetype::Custom(u16::try_from(*kept).unwrap_or(0))
            }),
        other => other,
    }
}

impl Document {
    /// A clip of the objects `ids`, with the layers, annotation styles, line types and
    /// architecture types they use, and nothing else.
    #[must_use]
    pub fn clip_of(&self, ids: &[u64]) -> Clip {
        let copied: Vec<(Object, Option<crate::Recipe>)> = ids
            .iter()
            .filter_map(|&id| {
                let object = (**self.state().object(id)?).clone();
                Some((object, self.copy_memory_of(id)))
            })
            .collect();
        self.clip_of_objects(&copied)
    }

    /// A clip of copied objects, each with its memory, from this document: the layers, styles,
    /// line types and architecture types they use, and nothing else.
    #[must_use]
    pub fn clip_of_objects(&self, copied: &[(Object, Option<crate::Recipe>)]) -> Clip {
        let source = self.state();
        let mut state = State {
            unit: source.unit,
            ..State::default()
        };
        let mut line_map = BTreeMap::new();
        let mut objects: Vec<Object> = copied
            .iter()
            .map(|(object, memory)| {
                let mut object = object.clone();
                object.recipe = memory.clone().or(object.recipe);
                object
            })
            .collect();
        for object in &mut objects {
            object.linetype =
                carry_linetype(source, &mut state, &mut line_map, object.linetype);
        }
        let used_layers: BTreeSet<u64> = objects.iter().map(|o| o.layer).collect();
        for layer in &source.layers {
            if used_layers.contains(&layer.id) {
                let mut layer = layer.clone();
                layer.linetype =
                    carry_linetype(source, &mut state, &mut line_map, layer.linetype);
                state.layers.push(layer);
            }
        }
        let styles: BTreeSet<u64> = objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(annotation) => Some(annotation.style()),
                _ => None,
            })
            .collect();
        state.annotation_styles = source
            .annotation_styles
            .iter()
            .filter(|style| styles.contains(&style.id))
            .cloned()
            .collect();
        let types: BTreeSet<String> = objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Opo(opo) => Some(opo.opo_type.clone()),
                _ => None,
            })
            .collect();
        state.opo_types = source
            .opo_types
            .iter()
            .filter(|kind| types.contains(&kind.key))
            .cloned()
            .collect();
        state.objects = objects.into_iter().map(Arc::new).collect();
        Clip::new(self.identity(), source.unit, state)
    }

    /// Merges a clip into this document. Each layer, annotation style, line type and
    /// architecture type with the same name as one here keeps this document's; the others are
    /// added. Each object gets a new id and the layer, styles and line type it has here. A
    /// door or window whose wall is not in the clip, and an instance of a block, are left out.
    /// Shapes are scaled from the clip's unit to this document's.
    pub fn merge_from(&mut self, clip: &Clip) -> Pasted {
        let src = &clip.state;
        let mut lines = BTreeMap::new();
        for (index, definition) in src.linetypes.iter().enumerate() {
            let kept = match self
                .state()
                .linetypes
                .iter()
                .position(|d| d.name == definition.name)
            {
                Some(kept) => kept,
                None => match self.add_linetype(&definition.name, &definition.pattern) {
                    Linetype::Custom(kept) => usize::from(kept),
                    _ => continue,
                },
            };
            lines.insert(index, kept);
        }
        let mut layers = BTreeMap::new();
        for layer in &src.layers {
            let id = match self.state().layer_named(&layer.name) {
                Some(id) => id,
                None => {
                    let id = self.add_layer(layer.name.clone());
                    self.set_layer_colour(id, layer.colour);
                    let line = mapped_linetype(layer.linetype, &lines);
                    if line != Linetype::ByLayer {
                        self.set_layer_linetype(id, line);
                    }
                    id
                }
            };
            layers.insert(layer.id, id);
        }
        let mut styles = BTreeMap::new();
        for style in &src.annotation_styles {
            let id = self.add_annotation_style(style.clone());
            styles.insert(style.id, id);
        }
        for kind in &src.opo_types {
            if !self.state().opo_types.iter().any(|k| k.key == kind.key) {
                self.add_opo_type(kind.clone());
            }
        }
        let current = self.current_layer();
        let fallback_style = self.current_annotation_style();
        let scale = factor(clip.unit, self.state().unit);
        let here: BTreeSet<u64> = src.objects.iter().map(|o| o.id).collect();
        let mut left_out = 0;
        let mut mapped: Vec<(Object, Option<crate::Recipe>)> = Vec::new();
        for object in &src.objects {
            let wall_missing = matches!(&object.shape, Shape::Opo(opo)
                if opo.host.is_some_and(|host| !here.contains(&host.wall)));
            if wall_missing || matches!(object.shape, Shape::Instance(_)) {
                left_out += 1;
                continue;
            }
            let mut object = (**object).clone();
            object.layer = layers.get(&object.layer).copied().unwrap_or(current);
            object.linetype = mapped_linetype(object.linetype, &lines);
            if let Shape::Annotation(annotation) = &mut object.shape {
                let style = styles
                    .get(&annotation.style())
                    .copied()
                    .unwrap_or(fallback_style);
                annotation.set_style(style);
            }
            object.live = None;
            object.input_of = None;
            object.group = None;
            object.space = None;
            object.ties = Vec::new();
            if (scale - 1.0).abs() > f64::EPSILON {
                object.shape = object.shape.mapped(&Similarity::scaling([0.0; 3], scale));
            }
            let memory = object.recipe.clone();
            mapped.push((object, memory));
        }
        let added = self.paste(clip.source, &mapped);
        Pasted { added, left_out }
    }
}

#[cfg(test)]
mod tests {
    use super::{Clip, is_clip};
    use crate::annotation::{Annotation, Dimension, DimensionKind};
    use crate::opo::{Host, OpoObject};
    use crate::{Document, Shape, Unit};
    use curva_kernel::Curve;

    #[test]
    fn a_clip_round_trips_through_its_text() {
        let mut from = Document::default();
        let line = from.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        let text = from.clip_of(&[line]).encode().unwrap();
        assert!(is_clip(&text));
        assert_eq!(Clip::decode(&text).unwrap().state.objects.len(), 1);
    }

    #[test]
    fn other_or_damaged_text_gives_a_message_and_no_clip() {
        assert!(Clip::decode("C:\\models\\house.3dm").is_err());
        let damaged = format!("{}{{not json", super::PREFIX);
        assert!(Clip::decode(&damaged).unwrap_err().contains("could not be read"));
    }

    #[test]
    fn a_clip_of_another_version_is_refused_with_a_message() {
        let mut clip = Document::default().clip_of(&[]);
        clip.version = 99;
        let text = clip.encode().unwrap();
        assert!(Clip::decode(&text).unwrap_err().contains("version 99"));
    }

    #[test]
    fn a_line_copied_from_a_millimetre_model_keeps_its_size_in_a_metre_model() {
        // A 1000 mm line in a millimetre model is 1 m long in a metre model.
        let mut from = Document::default();
        let line = from.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        let clip = from.clip_of(&[line]);
        let mut to = Document::default();
        to.set_unit(Unit::Metres, false);
        let pasted = to.merge_from(&clip);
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

    /// A millimetre model with a wall, a door in it, and a dimension in a style of its own.
    fn wall_door_and_style() -> Document {
        let mut from = Document::default();
        let mut style = from.annotation_styles()[0].clone();
        style.name = "Clip style".to_owned();
        let style_id = from.add_annotation_style(style);
        let wall = from.add_opo(OpoObject::new("IfcWall"));
        let mut door = OpoObject::new("IfcDoor");
        door.host = Some(Host::new(wall, 0.5));
        from.add_opo(door);
        from.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [1000.0, 0.0, 0.0],
            line: [500.0, 100.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: style_id,
            text: None,
        }));
        from
    }

    #[test]
    fn a_wall_with_its_door_style_and_type_pastes_into_an_empty_metre_model_once() {
        let from = wall_door_and_style();
        let clip = from.clip_of(&from.state().objects.iter().map(|o| o.id).collect::<Vec<_>>());
        let mut to = Document::default();
        to.set_unit(Unit::Metres, false);
        let before = (
            to.layers().len(),
            to.annotation_styles().len(),
            to.state().opo_types.len(),
        );
        let pasted = to.merge_from(&clip);
        assert_eq!(pasted.added.len(), 3);
        assert_eq!(pasted.left_out, 0);
        let wall = pasted.added[0];
        let door_host = match &to.state().object(pasted.added[1]).unwrap().shape {
            Shape::Opo(opo) => opo.host.unwrap().wall,
            _ => panic!("the door is not an opening"),
        };
        assert_eq!(door_host, wall);
        assert!(to.annotation_styles().iter().any(|s| s.name == "Clip style"));
        let after_first = (
            to.layers().len(),
            to.annotation_styles().len(),
            to.state().opo_types.len(),
        );
        assert!(after_first.1 > before.1);
        assert!(after_first.2 > before.2);

        to.merge_from(&clip);
        let after_second = (
            to.layers().len(),
            to.annotation_styles().len(),
            to.state().opo_types.len(),
        );
        assert_eq!(after_first, after_second, "a second paste adds no entries");
    }

    #[test]
    fn a_door_without_its_wall_is_left_out_and_counted() {
        let mut from = Document::default();
        let wall = from.add_opo(OpoObject::new("IfcWall"));
        let mut door = OpoObject::new("IfcDoor");
        door.host = Some(Host::new(wall, 0.5));
        let door_id = from.add_opo(door);
        let clip = from.clip_of(&[door_id]);
        let mut to = Document::default();
        let pasted = to.merge_from(&clip);
        assert!(pasted.added.is_empty());
        assert_eq!(pasted.left_out, 1);
    }
}
