//! Copied objects as text, so that another Curva window can paste them. A clip is a small
//! document (a `State`) holding the chosen objects and only the table entries they use: layers,
//! annotation styles, line types, architecture types, block definitions (nested ones too) and
//! the levels they stand on. Pasting merges it into the target with `Document::merge_from`: each
//! table entry with the same name keeps the target's, the others are added, and every id an
//! object holds is mapped to what the target has. Lengths scale from the clip's unit to the
//! target's, so things keep their real size. Architecture values are in metres whatever the
//! unit, so they stay as they are.

use crate::blocks::BlockDefinition;
use crate::levels::{Levels, OnLevel};
use crate::opo::OpoObject;
use crate::{Document, Linetype, Object, Recipe, Shape, State, Unit};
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
    /// Objects left out: a door or window whose wall is not in the clip, or one placed from a
    /// block definition the clip does not carry.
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

/// The block definition an object is placed from, if it is a block instance.
fn placed_from(object: &Object) -> Option<u64> {
    match &object.shape {
        Shape::Instance(instance) => Some(instance.definition),
        _ => None,
    }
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

/// Where a clip's ids and values land in the target: the id each table entry has there, the
/// scale from the clip's unit to the target's, and the clip's levels, for a height a wall cannot
/// keep as a level.
struct Maps<'a> {
    layers: BTreeMap<u64, u64>,
    styles: BTreeMap<u64, u64>,
    lines: BTreeMap<usize, usize>,
    levels: BTreeMap<u64, u64>,
    blocks: BTreeMap<u64, u64>,
    current: u64,
    fallback_style: u64,
    scale: f64,
    clip_unit_mm: f64,
    clip_levels: &'a Levels,
}

impl Maps<'_> {
    /// `object` as it lands in the target: its ids mapped and its lengths scaled. None when it
    /// is placed from a block definition the target does not have.
    fn land(&self, object: &Object) -> Option<Object> {
        let mut object = object.clone();
        object.layer = self
            .layers
            .get(&object.layer)
            .copied()
            .unwrap_or(self.current);
        object.linetype = mapped_linetype(object.linetype, &self.lines);
        object.built = object.built.and_then(|id| self.blocks.get(&id).copied());
        object.live = None;
        object.input_of = None;
        object.group = None;
        object.space = None;
        object.ties = Vec::new();
        let scaled = (self.scale - 1.0).abs() > f64::EPSILON;
        let similarity = Similarity::scaling([0.0; 3], self.scale);
        object.shape = match object.shape.clone() {
            Shape::Instance(mut instance) => {
                instance.definition = *self.blocks.get(&instance.definition)?;
                // A block's placement keeps its turn; only where it sits scales.
                if scaled {
                    for v in &mut instance.placement[3][..3] {
                        *v *= self.scale;
                    }
                }
                Shape::Instance(instance)
            }
            Shape::Opo(mut opo) => {
                self.settle_level(&mut opo);
                Shape::Opo(crate::opo::lengths_scaled(&opo, self.scale))
            }
            Shape::Annotation(mut annotation) => {
                let style = self
                    .styles
                    .get(&annotation.style())
                    .copied()
                    .unwrap_or(self.fallback_style);
                annotation.set_style(style);
                let shape = Shape::Annotation(annotation);
                if scaled { shape.mapped(&similarity) } else { shape }
            }
            other => {
                if scaled {
                    other.mapped(&similarity)
                } else {
                    other
                }
            }
        };
        Some(object)
    }

    /// Puts a wall on the target's level of the same name. Without one, the wall keeps its
    /// height as a typed one (the height up to the level above, as the clip's levels give it),
    /// and no level.
    fn settle_level(&self, opo: &mut OpoObject) {
        let Some(on) = opo.level.clone() else {
            return;
        };
        opo.level = None;
        if let Some(&kept) = self.levels.get(&on.id) {
            opo.level = Some(OnLevel {
                id: kept,
                reaches_above: on.reaches_above,
            });
        } else if on.reaches_above
            && let Some(metres) = self.height_on_level(opo, &on)
        {
            opo.values
                .insert("top_mode".to_owned(), serde_json::json!("unconnected"));
            opo.values
                .insert("unconnected_height".to_owned(), serde_json::json!(metres));
        }
    }

    /// The height, in metres, from the wall's base to the level above in the clip, or None when
    /// that is not more than a millimetre. Offsets are typed in metres; the clip's levels are in
    /// the clip's unit.
    fn height_on_level(&self, opo: &OpoObject, on: &OnLevel) -> Option<f64> {
        let own = self.clip_levels.get(on.id)?;
        let above = self.clip_levels.above(on.id)?;
        let mm = self.clip_unit_mm;
        let offset = |name: &str| {
            opo.values
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0)
                * 1000.0
        };
        let base = opo
            .inputs
            .get(crate::opo::PATH)
            .and_then(|points| points.first())
            .map_or(own.elevation, |p| p[2]);
        let height =
            above.elevation * mm + offset("top_offset") - base * mm - offset("base_offset");
        (height >= 1.0).then_some(height / 1000.0)
    }
}

impl Document {
    /// A clip of the objects `ids`, with the tables they use.
    #[must_use]
    pub fn clip_of(&self, ids: &[u64]) -> Clip {
        let copied: Vec<(Object, Option<Recipe>)> = ids
            .iter()
            .filter_map(|&id| {
                let object = (**self.state().object(id)?).clone();
                Some((object, self.copy_memory_of(id)))
            })
            .collect();
        self.clip_of_objects(&copied)
    }

    /// A clip of copied objects, each with its memory, from this document: the layers, styles,
    /// line types, architecture types, block definitions and levels they use, and nothing else.
    #[must_use]
    pub fn clip_of_objects(&self, copied: &[(Object, Option<Recipe>)]) -> Clip {
        let source = self.state();
        let mut objects: Vec<Object> = copied
            .iter()
            .map(|(object, memory)| {
                let mut object = object.clone();
                object.recipe = memory.clone().or(object.recipe);
                object
            })
            .collect();
        // The block definitions the objects are placed from, and those they are made of.
        let mut queue: Vec<u64> = objects.iter().filter_map(placed_from).collect();
        let mut wanted = BTreeSet::new();
        let mut definitions: Vec<BlockDefinition> = Vec::new();
        while let Some(id) = queue.pop() {
            if !wanted.insert(id) {
                continue;
            }
            let Some(definition) = source.blocks.iter().find(|d| d.id == id) else {
                continue;
            };
            queue.extend(definition.objects.iter().filter_map(placed_from));
            definitions.push(definition.clone());
        }
        let mut layers_used = BTreeSet::new();
        let mut styles_used = BTreeSet::new();
        let mut types_used = BTreeSet::new();
        let mut levels_used = BTreeSet::new();
        for object in objects
            .iter()
            .chain(definitions.iter().flat_map(|d| d.objects.iter()))
        {
            layers_used.insert(object.layer);
            if let Some(on) = &object.level {
                levels_used.insert(on.id);
                if on.reaches_above
                    && let Some(above) = source.levels.above(on.id)
                {
                    levels_used.insert(above.id);
                }
            }
            match &object.shape {
                Shape::Annotation(annotation) => {
                    styles_used.insert(annotation.style());
                }
                Shape::Opo(opo) => {
                    types_used.insert(opo.opo_type.clone());
                }
                _ => {}
            }
        }
        for definition in &definitions {
            if let Some(key) = &definition.opo {
                types_used.insert(key.clone());
            }
        }
        // A sublayer comes with the layers it is under, so the tree is kept.
        let mut frontier: Vec<u64> = layers_used.iter().copied().collect();
        while let Some(id) = frontier.pop() {
            let parent = source.layers.iter().find(|l| l.id == id).and_then(|l| l.parent);
            if let Some(parent) = parent
                && layers_used.insert(parent)
            {
                frontier.push(parent);
            }
        }
        let mut state = State {
            unit: source.unit,
            ..State::default()
        };
        let mut lines = BTreeMap::new();
        for object in objects
            .iter_mut()
            .chain(definitions.iter_mut().flat_map(|d| d.objects.iter_mut()))
        {
            object.linetype = carry_linetype(source, &mut state, &mut lines, object.linetype);
        }
        for layer in &source.layers {
            if layers_used.contains(&layer.id) {
                let mut layer = layer.clone();
                layer.linetype = carry_linetype(source, &mut state, &mut lines, layer.linetype);
                state.layers.push(layer);
            }
        }
        state.annotation_styles = source
            .annotation_styles
            .iter()
            .filter(|style| styles_used.contains(&style.id))
            .cloned()
            .collect();
        state.opo_types = source
            .opo_types
            .iter()
            .filter(|kind| types_used.contains(&kind.key))
            .cloned()
            .collect();
        for id in levels_used {
            if state.levels.get(id).is_none()
                && let Some(level) = source.levels.get(id)
            {
                state.levels.keep(level.clone());
            }
        }
        state.blocks = definitions;
        state.objects = objects.into_iter().map(Arc::new).collect();
        Clip::new(self.identity(), source.unit, state)
    }

    /// Merges a clip into this document. Each layer, annotation style, line type, architecture
    /// type and block definition with the same name as one here keeps this document's; the
    /// others are added. A level is matched by name, never made. Every object gets a new id and
    /// the layer, styles, line type, block and level this document has for the clip's. A door or
    /// window whose wall is not in the clip, and a block instance whose definition is not
    /// carried, are left out. Lengths scale from the clip's unit to this document's.
    pub fn merge_from(&mut self, clip: &Clip) -> Pasted {
        let src = &clip.state;
        let scale = clip.unit.millimetres() / self.state().unit.millimetres();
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
        let mut created = Vec::new();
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
                    created.push((layer.id, id));
                    id
                }
            };
            layers.insert(layer.id, id);
        }
        // A sublayer made here goes under its parent's layer here, when the clip has the parent.
        for (clip_id, new_id) in created {
            let parent = src
                .layers
                .iter()
                .find(|l| l.id == clip_id)
                .and_then(|l| l.parent);
            if let Some(&kept) = parent.and_then(|p| layers.get(&p)) {
                self.set_layer_parent(new_id, Some(kept));
            }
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
        let mut levels = BTreeMap::new();
        for level in src.levels.highest_first() {
            if let Some(kept) = self.state().levels.named(&level.name) {
                levels.insert(level.id, kept.id);
            }
        }
        let mut blocks: BTreeMap<u64, u64> = BTreeMap::new();
        for definition in &src.blocks {
            if let Some(kept) = self
                .state()
                .blocks
                .iter()
                .find(|d| d.name == definition.name)
            {
                blocks.insert(definition.id, kept.id);
            }
        }
        let current = self.current_layer();
        let fallback_style = self.current_annotation_style();
        let clip_unit_mm = clip.unit.millimetres();
        // A definition is added once the definitions it is made of are: nested ones first.
        let mut pending: Vec<&BlockDefinition> = src
            .blocks
            .iter()
            .filter(|d| !blocks.contains_key(&d.id))
            .collect();
        loop {
            let mut waiting = Vec::new();
            let mut added = false;
            for definition in pending {
                let ready = definition
                    .objects
                    .iter()
                    .filter_map(placed_from)
                    .all(|id| blocks.contains_key(&id));
                if !ready {
                    waiting.push(definition);
                    continue;
                }
                let maps = Maps {
                    layers: layers.clone(),
                    styles: styles.clone(),
                    lines: lines.clone(),
                    levels: levels.clone(),
                    blocks: blocks.clone(),
                    current,
                    fallback_style,
                    scale,
                    clip_unit_mm,
                    clip_levels: &src.levels,
                };
                let mut objects = Vec::new();
                for object in &definition.objects {
                    let Some(mut object) = maps.land(object) else {
                        continue;
                    };
                    object.recipe = None;
                    if let Shape::Opo(opo) = &mut object.shape {
                        opo.host = None;
                    }
                    object.id = self.state.next_id;
                    self.state.next_id += 1;
                    objects.push(object);
                }
                let new = self.add_definition(
                    definition.name.clone(),
                    objects,
                    definition.linked.clone(),
                );
                if let Some(block) = self.state.blocks.iter_mut().find(|b| b.id == new) {
                    block.opo = definition.opo.clone();
                    block.description = definition.description.clone();
                    block.plan = definition.plan.clone();
                }
                blocks.insert(definition.id, new);
                added = true;
            }
            if waiting.is_empty() || !added {
                break;
            }
            pending = waiting;
        }
        let maps = Maps {
            layers,
            styles,
            lines,
            levels,
            blocks,
            current,
            fallback_style,
            scale,
            clip_unit_mm,
            clip_levels: &src.levels,
        };
        let here: BTreeSet<u64> = src.objects.iter().map(|o| o.id).collect();
        let mut left_out = 0;
        let mut landed: Vec<(Object, Option<Recipe>)> = Vec::new();
        for object in &src.objects {
            let wall_missing = matches!(&object.shape, Shape::Opo(opo)
                if opo.host.is_some_and(|host| !here.contains(&host.wall)));
            if wall_missing {
                left_out += 1;
                continue;
            }
            match maps.land(object) {
                Some(land) => landed.push((land, object.recipe.clone())),
                None => left_out += 1,
            }
        }
        // The memories are set after the paste, with their ids mapped to the new objects: a
        // memory given to the paste would name the target's objects by the clip's ids.
        let copied_ids: Vec<u64> = landed.iter().map(|(object, _)| object.id).collect();
        let memories: Vec<Option<Recipe>> = landed.iter().map(|(_, m)| m.clone()).collect();
        let to_paste: Vec<(Object, Option<Recipe>)> =
            landed.into_iter().map(|(object, _)| (object, None)).collect();
        let added = self.paste(clip.source, &to_paste);
        let landed_ids: BTreeMap<u64, u64> =
            copied_ids.into_iter().zip(added.iter().copied()).collect();
        for (memory, new) in memories.into_iter().zip(&added) {
            if let Some(recipe) =
                memory.and_then(|r| r.remapped(&|old| landed_ids.get(&old).copied()))
            {
                self.remember_made(*new, recipe);
            }
        }
        Pasted { added, left_out }
    }
}

#[cfg(test)]
mod tests {
    use super::{Clip, is_clip};
    use crate::annotation::{Annotation, Dimension, DimensionKind};
    use crate::levels::OnLevel;
    use crate::opo::{Host, OpoObject};
    use crate::{Document, Instance, Object, Placement, Shape, Unit};
    use curva_kernel::Curve;

    fn identity() -> Placement {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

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

    /// A loft made from two curves, with its memory naming them, in `from`; returns the ids.
    fn loft_of_two_curves(from: &mut Document) -> (u64, u64, u64) {
        let a = from.add(Curve::line([0.0; 3], [0.0, 0.0, 1.0]).unwrap());
        let b = from.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let loft = from.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        let memory = crate::Recipe::loft(vec![
            crate::LoftInput::Linked(a),
            crate::LoftInput::Linked(b),
        ]);
        from.remember_made(loft, memory);
        (a, b, loft)
    }

    #[test]
    fn a_loft_pasted_with_its_curves_is_made_from_the_pasted_curves() {
        let mut from = Document::default();
        let (a, b, loft) = loft_of_two_curves(&mut from);
        let clip = from.clip_of(&[a, b, loft]);
        let mut to = Document::default();
        // A stranger in the target with the clip's own ids, so a link not remapped would hit it.
        to.add(Curve::line([0.0; 3], [9.0, 0.0, 0.0]).unwrap());
        to.add(Curve::line([0.0; 3], [9.0, 0.0, 0.0]).unwrap());
        let pasted = to.merge_from(&clip);
        assert_eq!(pasted.added.len(), 3);
        let (new_a, new_b, new_loft) = (pasted.added[0], pasted.added[1], pasted.added[2]);
        let memory = to
            .state()
            .object(new_loft)
            .unwrap()
            .recipe
            .clone()
            .expect("the loft keeps its memory");
        assert_eq!(
            memory.inputs(),
            &[
                crate::LoftInput::Linked(new_a),
                crate::LoftInput::Linked(new_b)
            ]
        );
    }

    #[test]
    fn a_loft_whose_curves_are_not_in_the_clip_keeps_its_shape_without_memory() {
        let mut from = Document::default();
        let (_, _, loft) = loft_of_two_curves(&mut from);
        let clip = from.clip_of(&[loft]);
        let mut to = Document::default();
        let pasted = to.merge_from(&clip);
        assert_eq!(pasted.added.len(), 1);
        let object = to.state().object(pasted.added[0]).unwrap();
        assert!(object.recipe.is_none(), "a link to a curve not pasted is dropped");
    }

    #[test]
    fn a_300_mm_wall_from_a_millimetre_model_stays_300_mm_in_a_metre_model() {
        // The path runs 5 000 mm along x. Typed values are in metres: a 300 mm thickness is 0.3.
        let mut from = Document::default();
        let mut wall = OpoObject::new("IfcWall");
        wall.inputs.insert(
            crate::opo::PATH.to_owned(),
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        );
        wall.values
            .insert("thickness".to_owned(), serde_json::json!(0.3));
        let id = from.add_opo(wall);
        let clip = from.clip_of(&[id]);
        let mut to = Document::default();
        to.set_unit(Unit::Metres, false);
        let pasted = to.merge_from(&clip);
        let object = to.state().object(pasted.added[0]).unwrap();
        let Shape::Opo(opo) = &object.shape else {
            panic!("the wall is an architecture object");
        };
        assert_eq!(opo.values["thickness"], serde_json::json!(0.3));
        assert_eq!(opo.inputs[crate::opo::PATH][1], [5.0, 0.0, 0.0]);
    }

    #[test]
    fn a_wall_on_a_level_the_target_has_by_name_goes_on_that_level() {
        let mut from = Document::default();
        let ground = from.add_level("Ground", 0.0).unwrap();
        let mut wall = OpoObject::new("IfcWall");
        wall.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let id = from.add_opo(wall);
        let clip = from.clip_of(&[id]);
        let mut to = Document::default();
        // A level of the target with the clip's id, so an unmapped link would hit it.
        to.add_level("Upper", 3000.0);
        let ground_there = to.add_level("Ground", 0.0).unwrap();
        let pasted = to.merge_from(&clip);
        let object = to.state().object(pasted.added[0]).unwrap();
        let Shape::Opo(opo) = &object.shape else {
            panic!("the wall is an architecture object");
        };
        assert_eq!(opo.level.as_ref().map(|l| l.id), Some(ground_there));
    }

    #[test]
    fn a_wall_reaching_the_level_above_keeps_its_height_when_the_target_has_no_such_level() {
        let mut from = Document::default();
        let ground = from.add_level("Ground", 0.0).unwrap();
        from.add_level("First", 3000.0);
        let mut wall = OpoObject::new("IfcWall");
        wall.level = Some(OnLevel {
            id: ground,
            reaches_above: true,
        });
        let id = from.add_opo(wall);
        let clip = from.clip_of(&[id]);
        let mut to = Document::default();
        to.set_unit(Unit::Metres, false);
        let pasted = to.merge_from(&clip);
        let object = to.state().object(pasted.added[0]).unwrap();
        let Shape::Opo(opo) = &object.shape else {
            panic!("the wall is an architecture object");
        };
        assert!(opo.level.is_none());
        let height = opo.values["unconnected_height"].as_f64().unwrap();
        assert!((height - 3.0).abs() < 1e-9, "the wall is {height} m high");
        assert_eq!(opo.values["top_mode"], serde_json::json!("unconnected"));
    }

    #[test]
    fn a_block_with_a_nested_block_pastes_once_and_keeps_the_target_definition_of_its_name() {
        let mut from = Document::default();
        let line = Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let chair = from.add_definition("Chair".into(), vec![Object::plain(0, line, 0)], None);
        let placed_chair = Shape::Instance(Instance {
            definition: chair,
            placement: identity(),
        });
        let table = from.add_definition(
            "Table".into(),
            vec![Object::plain(0, placed_chair, 0)],
            None,
        );
        let placed = from.add_shape_with_memory(
            Shape::Instance(Instance {
                definition: table,
                placement: identity(),
            }),
            None,
            None,
        );
        let clip = from.clip_of(&[placed]);
        let mut to = Document::default();
        let existing_chair = to.add_definition("Chair".into(), Vec::new(), None);
        let pasted = to.merge_from(&clip);
        let count = |doc: &Document, name: &str| {
            doc.state().blocks.iter().filter(|b| b.name == name).count()
        };
        assert_eq!(count(&to, "Chair"), 1, "the target's Chair is kept, not doubled");
        assert_eq!(count(&to, "Table"), 1);
        let new_table = to
            .state()
            .blocks
            .iter()
            .find(|b| b.name == "Table")
            .unwrap()
            .id;
        let Shape::Instance(top) = to.state().object(pasted.added[0]).unwrap().shape else {
            panic!("the table is placed");
        };
        assert_eq!(top.definition, new_table);
        let inner = to
            .state()
            .blocks
            .iter()
            .find(|b| b.id == new_table)
            .unwrap()
            .objects[0]
            .shape
            .clone();
        match inner {
            Shape::Instance(chair_placed) => {
                assert_eq!(chair_placed.definition, existing_chair);
            }
            _ => panic!("the table holds a chair"),
        }
    }

    #[test]
    fn a_sublayer_pasted_stays_under_the_layer_of_its_name_in_the_target() {
        let mut from = Document::default();
        let walls = from.add_layer("Walls".to_owned());
        let doors = from.add_layer("Doors".to_owned());
        from.set_layer_parent(doors, Some(walls));
        let curve = Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let line = from.add_shape_with_memory(curve, Some(doors), None);
        let clip = from.clip_of(&[line]);
        let mut to = Document::default();
        // A layer of the target with the clip's id, so a parent not mapped would land on it.
        to.add_layer("Other".to_owned());
        let pasted = to.merge_from(&clip);
        let layer = to.state().object(pasted.added[0]).unwrap().layer;
        let parent = to.layers().iter().find(|l| l.id == layer).unwrap().parent;
        assert_eq!(parent, to.state().layer_named("Walls"));
        assert!(parent.is_some());
    }
}
