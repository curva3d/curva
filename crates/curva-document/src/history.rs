//! History: objects that remember how they were made and follow the object they came from: a
//! curve from a curve (mirror, offset), a mesh from a surface or solid (Rhino's `Mesh`, #335).

use crate::{Document, Shape};
use curva_kernel::{Curve, Point, Similarity};
use serde::{Deserialize, Serialize};

/// How an object was made from another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Recipe {
    /// A mirror image of `source`.
    Mirror {
        /// The object it follows.
        source: u64,
        /// The mirror.
        change: Similarity,
    },
    /// An offset of `source`.
    Offset {
        /// The object it follows.
        source: u64,
        /// The direction straight out of the plane it was offset on.
        normal: Point,
        /// How far away it is.
        distance: f64,
        /// Which side it is on: `1.0` for the left looking along the source.
        side: f64,
        /// How its outside corners are filled; sharp in files from before #849.
        #[serde(default)]
        corner: curva_kernel::OffsetCorner,
        /// Which of the offset's curves it is, when the offset falls apart into several (#885).
        #[serde(default)]
        piece: usize,
        /// Rhino's `Loose` (#514): each vertex moved along its segment, not the offset of the curve.
        #[serde(default)]
        loose: bool,
        /// Rhino's `Trim` (#514): the loops an open curve's offset crosses itself with are taken
        /// away; false in files from before it, which kept them.
        #[serde(default)]
        trim: bool,
    },
    /// A mesh of the surface or solid `source` (Rhino's `Mesh`).
    MeshOf {
        /// The object it follows.
        source: u64,
        /// How fine, from 0 (coarse) to 1 (fine), as Rhino's slider
        /// (`curva_mesh::density_tolerances`).
        density: f64,
    },
    /// A loft through its curves, in the order they were made (#loft memory).
    Loft {
        /// The curves it is lofted through, in order: objects still in the model, or copies the
        /// record keeps.
        inputs: Vec<LoftInput>,
    },
    /// A recipe of a maker this build does not know, kept exactly as it was read so that the
    /// file saves back unchanged (#general record). It is never made or followed.
    Unknown(serde_json::Value),
}

/// Reads a stored recipe. One this build cannot read is kept as it was written.
pub(crate) fn read_recipe(value: serde_json::Value) -> Recipe {
    match serde_json::from_value::<Recipe>(value.clone()) {
        Ok(Recipe::Unknown(_)) | Err(_) => Recipe::Unknown(value),
        Ok(recipe) => recipe,
    }
}

/// Stores an optional recipe: an unknown one is written back as it was read.
pub(crate) fn serialize_optional<S: serde::Serializer>(
    recipe: &Option<Recipe>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match recipe {
        Some(Recipe::Unknown(value)) => value.serialize(serializer),
        other => other.serialize(serializer),
    }
}

/// Reads an optional recipe, keeping any this build does not know.
pub(crate) fn deserialize_optional<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Recipe>, D::Error> {
    Ok(Option::<serde_json::Value>::deserialize(deserializer)?.map(read_recipe))
}

/// One input of a loft: a curve object still in the model, or the record's own copy of a curve
/// that was deleted, or copied on its own (#loft memory).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LoftInput {
    /// The curve object with this id.
    Linked(u64),
    /// The record's own copy of the curve.
    Copied(Curve),
}

impl Recipe {
    /// What it is made from, in order.
    #[must_use]
    pub fn inputs(&self) -> Vec<LoftInput> {
        match self {
            Self::Mirror { source, .. }
            | Self::Offset { source, .. }
            | Self::MeshOf { source, .. } => {
                vec![LoftInput::Linked(*source)]
            }
            Self::Loft { inputs } => inputs.clone(),
            Self::Unknown(_) => Vec::new(),
        }
    }

    /// The same recipe with other inputs, for a loft; other recipes are unchanged.
    fn with_inputs(&self, inputs: Vec<LoftInput>) -> Self {
        match self {
            Self::Loft { .. } => Self::Loft { inputs },
            other => other.clone(),
        }
    }

    /// Whether it can be made from `source`'s kind of shape: a curve for a mirror, offset or
    /// loft, a surface or solid for a mesh.
    fn takes(&self, source: &Shape) -> bool {
        match self {
            Self::Mirror { .. } | Self::Offset { .. } => source.curve().is_some(),
            Self::Loft { .. } => source
                .curve()
                .is_some_and(|c| !matches!(c, Curve::Point { .. })),
            Self::MeshOf { .. } => source.body().is_some(),
            Self::Unknown(_) => false,
        }
    }

    /// The object made from its sources, in order, if it can be made.
    fn make(&self, inputs: &[&Shape]) -> Option<Shape> {
        let source = inputs.first()?;
        match self {
            Self::Loft { .. } => {
                let curves = inputs
                    .iter()
                    .map(|shape| shape.curve().cloned())
                    .collect::<Option<Vec<_>>>()?;
                let body = curva_kernel::Body::lofted(&curves, false).ok()?;
                Some(Shape::Body(body))
            }
            Self::Mirror { change, .. } => Some(Shape::Curve(source.curve()?.mapped(change))),
            Self::Offset {
                normal,
                distance,
                side,
                corner,
                piece,
                loose,
                trim,
                ..
            } => {
                let curve = source.curve()?;
                if *loose {
                    return curve
                        .offset_loose(*normal, *distance, *side)
                        .ok()
                        .map(Shape::Curve);
                }
                let copy = curve
                    .offset_pieces(*normal, *distance, *side, *corner)
                    .ok()?
                    .into_iter()
                    .nth(*piece)?;
                let copy = if *trim {
                    copy.without_loops().ok()?
                } else {
                    copy
                };
                Some(Shape::Curve(copy))
            }
            Self::MeshOf { density, .. } => {
                let body = source.body()?;
                let (low, high) = body.bounds().ok()?;
                let size = (0..3)
                    .map(|k| (high[k] - low[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let (chord, angle) = curva_mesh::density_tolerances(*density, size);
                let made = body.mesh_with(chord, Some(angle)).ok()?;
                Some(Shape::Mesh(curva_mesh::Mesh::from_body_mesh(&made)))
            }
            Self::Unknown(_) => None,
        }
    }
}

impl Document {
    /// Whether new results should remember how they were made.
    #[must_use]
    pub fn recording_history(&self) -> bool {
        self.recording_history
    }

    /// Turns history recording on or off.
    pub fn set_recording_history(&mut self, on: bool) {
        self.recording_history = on;
    }

    /// Makes an object remember how it was made, if recording is on.
    pub fn record_recipe(&mut self, id: u64, recipe: Recipe) {
        if !self.recording_history {
            return;
        }
        let Some(kept) = self.inputs_now(&recipe) else {
            return;
        };
        if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id) {
            std::sync::Arc::make_mut(object).recipe = Some(recipe);
            self.made_from.insert(id, kept);
        }
    }

    /// The objects a recipe's linked inputs are now: one entry per input, `None` for a copied
    /// curve. `None` if a linked input is missing.
    fn inputs_now(&self, recipe: &Recipe) -> Option<Vec<Option<std::sync::Arc<crate::Object>>>> {
        recipe
            .inputs()
            .iter()
            .map(|input| match input {
                LoftInput::Linked(id) => self
                    .state
                    .objects
                    .iter()
                    .find(|o| o.id == *id)
                    .cloned()
                    .map(Some),
                LoftInput::Copied(_) => Some(None),
            })
            .collect()
    }

    /// Gives the copies of lofts their memory (#loft memory). A loft copied with its curves is
    /// linked to the copies; one copied alone keeps its own copies of the curves, transformed
    /// like the copy, and so is independent of the original.
    pub(crate) fn copy_memory(
        &mut self,
        originals: &[u64],
        copies: &[u64],
        change: &dyn Fn(&Shape) -> Shape,
    ) {
        for (&original, &copy) in originals.iter().zip(copies) {
            let Some(Recipe::Loft { inputs }) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == original)
                .and_then(|o| o.recipe.clone())
            else {
                continue;
            };
            let inputs: Vec<LoftInput> = inputs
                .iter()
                .map(|input| match input {
                    LoftInput::Linked(id) => match originals.iter().position(|o| o == id) {
                        Some(k) => LoftInput::Linked(copies[k]),
                        None => self
                            .state
                            .objects
                            .iter()
                            .find(|o| o.id == *id)
                            .and_then(|o| change(&o.shape).curve().cloned())
                            .map_or_else(|| input.clone(), LoftInput::Copied),
                    },
                    LoftInput::Copied(curve) => change(&Shape::Curve(curve.clone()))
                        .curve()
                        .cloned()
                        .map_or_else(|| input.clone(), LoftInput::Copied),
                })
                .collect();
            let recipe = Recipe::Loft { inputs };
            let Some(kept) = self.inputs_now(&recipe) else {
                continue;
            };
            if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == copy) {
                std::sync::Arc::make_mut(object).recipe = Some(recipe);
                self.made_from.insert(copy, kept);
            }
        }
    }

    /// The memory a copy of object `id` takes, when it is a loft: its curves as its own copies,
    /// so the copy is independent of the original (#loft memory).
    #[must_use]
    pub fn copy_memory_of(&self, id: u64) -> Option<Recipe> {
        let Recipe::Loft { inputs } = self.recipe_of(id)? else {
            return None;
        };
        let inputs = inputs
            .iter()
            .map(|input| match input {
                LoftInput::Linked(source) => self
                    .state
                    .objects
                    .iter()
                    .find(|o| o.id == *source)
                    .and_then(|o| o.shape.curve().cloned())
                    .map(LoftInput::Copied),
                LoftInput::Copied(curve) => Some(LoftInput::Copied(curve.clone())),
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Recipe::Loft { inputs })
    }

    /// Adds a shape that takes the memory a copy took from [`Self::copy_memory_of`] (#loft memory).
    pub fn add_shape_with_memory(
        &mut self,
        shape: Shape,
        layer: Option<u64>,
        memory: Option<Recipe>,
    ) -> u64 {
        let id = self.add_shape_on(shape, layer);
        if let Some(recipe) = memory
            && let Some(kept) = self.inputs_now(&recipe)
            && let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id)
        {
            std::sync::Arc::make_mut(object).recipe = Some(recipe);
            self.made_from.insert(id, kept);
        }
        id
    }

    /// What object `id` is made from, if it remembers: the ids of its curves that are still
    /// objects, and how many of its curves are kept copies in the record (#loft memory).
    #[must_use]
    pub fn made_from_of(&self, id: u64) -> Option<(Vec<u64>, usize)> {
        let recipe = self.recipe_of(id)?;
        let mut linked = Vec::new();
        let mut copies = 0;
        for input in recipe.inputs() {
            match input {
                LoftInput::Linked(source) => linked.push(source),
                LoftInput::Copied(_) => copies += 1,
            }
        }
        Some((linked, copies))
    }

    /// The recipe an object remembers, if any.
    #[must_use]
    pub fn recipe_of(&self, id: u64) -> Option<Recipe> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.recipe.clone())
    }

    /// Remakes every object whose source has changed, then moves dimensions tied to objects that
    /// changed (`tie`). An object whose source has gone forgets its recipe and stays as it is. A
    /// source that can no longer give a result leaves the object as it was. Objects are in order
    /// of making, so a chain of recipes updates in one pass.
    /// Doors and windows then follow their walls, and OPO objects out of date are rebuilt
    /// (`opo`).
    pub fn refresh_history(&mut self) {
        self.refresh_curve_history();
        self.refresh_live();
        self.refresh_opo();
        self.refresh_ties();
    }

    /// Keeps the inputs of every remembered object as they are now, for a model that was just
    /// read from a file, so that opening it remakes nothing (#912).
    pub(crate) fn remember_inputs(&mut self) {
        self.made_from.clear();
        let by_id: std::collections::HashMap<u64, std::sync::Arc<crate::Object>> = self
            .state
            .objects
            .iter()
            .map(|o| (o.id, std::sync::Arc::clone(o)))
            .collect();
        for object in &self.state.objects {
            let Some(recipe) = &object.recipe else {
                continue;
            };
            let kept: Option<Vec<_>> = recipe
                .inputs()
                .iter()
                .map(|input| match input {
                    LoftInput::Linked(id) => by_id.get(id).cloned().map(Some),
                    LoftInput::Copied(_) => Some(None),
                })
                .collect();
            if let Some(kept) = kept {
                self.made_from.insert(object.id, kept);
            }
        }
    }

    /// Remakes the objects made with History from their inputs, but only those whose inputs
    /// changed since they were last made (#912). An input that is the same `Arc` as the one kept
    /// when the object was made is unchanged, since any edit to it clones it first. A different
    /// `Arc` with an equal shape (a new colour or name, say) is not a change either. A loft's
    /// copied curves never change, and a loft whose curve was deleted keeps a copy of it, taken
    /// from the last shape it was made from (#loft memory).
    fn refresh_curve_history(&mut self) {
        for index in 0..self.state.objects.len() {
            let Some(recipe) = self.state.objects[index].recipe.clone() else {
                continue;
            };
            let id = self.state.objects[index].id;
            let kept = self.made_from.get(&id).cloned().unwrap_or_default();
            let mut inputs = recipe.inputs();
            let mut converted = false;
            let mut held: Vec<Option<std::sync::Arc<crate::Object>>> = Vec::new();
            let mut missing = false;
            for (k, input) in inputs.iter_mut().enumerate() {
                match input {
                    LoftInput::Copied(_) => held.push(None),
                    LoftInput::Linked(source) => {
                        let found = self
                            .state
                            .objects
                            .iter()
                            .find(|o| o.id == *source)
                            .filter(|o| recipe.takes(&o.shape))
                            .cloned();
                        if let Some(object) = found {
                            held.push(Some(object));
                            continue;
                        }
                        let last = kept.get(k).cloned().flatten();
                        match last.and_then(|o| o.shape.curve().cloned()) {
                            Some(curve) if matches!(recipe, Recipe::Loft { .. }) => {
                                *input = LoftInput::Copied(curve);
                                converted = true;
                                held.push(None);
                            }
                            _ => {
                                missing = true;
                                break;
                            }
                        }
                    }
                }
            }
            if missing {
                self.made_from.remove(&id);
                std::sync::Arc::make_mut(&mut self.state.objects[index]).recipe = None;
                continue;
            }
            let unchanged = kept.len() == held.len()
                && held.iter().zip(&kept).all(|(new, old)| match (new, old) {
                    (Some(new), Some(old)) => {
                        std::sync::Arc::ptr_eq(new, old) || new.shape == old.shape
                    }
                    (None, _) => true,
                    (Some(_), None) => false,
                });
            if unchanged {
                if converted {
                    std::sync::Arc::make_mut(&mut self.state.objects[index]).recipe =
                        Some(recipe.with_inputs(inputs));
                }
                self.made_from.insert(id, held);
                continue;
            }
            let shapes: Option<Vec<Shape>> = inputs
                .iter()
                .zip(&held)
                .map(|(input, object)| match (input, object) {
                    (_, Some(object)) => Some(object.shape.clone()),
                    (LoftInput::Copied(curve), None) => Some(Shape::Curve(curve.clone())),
                    (LoftInput::Linked(_), None) => None,
                })
                .collect();
            let Some(shapes) = shapes else {
                continue;
            };
            let refs: Vec<&Shape> = shapes.iter().collect();
            let made_recipe = recipe.with_inputs(inputs.clone());
            if let Some(made) = made_recipe.make(&refs) {
                let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
                object.shape = made;
                if converted {
                    object.recipe = Some(made_recipe);
                }
                self.made_from.insert(id, held);
                #[cfg(test)]
                {
                    self.remakes += 1;
                }
            } else if converted {
                std::sync::Arc::make_mut(&mut self.state.objects[index]).recipe =
                    Some(recipe.with_inputs(inputs));
            }
        }
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;
    use serde_json::json;

    #[derive(Serialize, Deserialize)]
    struct Holder(
        #[serde(
            default,
            serialize_with = "serialize_optional",
            deserialize_with = "deserialize_optional"
        )]
        Option<Recipe>,
    );

    #[test]
    fn a_recipe_of_an_unknown_maker_is_kept_as_it_was_written() {
        let written = json!({"Gear": {"teeth": 12, "module": 2.5, "later": [1, 2]}});
        let holder: Holder = serde_json::from_value(json!(written.clone())).unwrap();
        assert!(matches!(holder.0, Some(Recipe::Unknown(_))));
        assert_eq!(serde_json::to_value(&holder).unwrap(), written);
    }

    #[test]
    fn an_unknown_recipe_is_never_made_or_followed() {
        let recipe = Recipe::Unknown(json!({"Gear": {}}));
        assert!(recipe.inputs().is_empty());
        assert!(!recipe.takes(&Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap())));
        assert!(recipe.make(&[]).is_none());
    }

    #[test]
    fn a_known_recipe_still_reads_as_itself() {
        let loft = json!({"Loft": {"inputs": [{"Linked": 4}]}});
        let holder: Holder = serde_json::from_value(loft.clone()).unwrap();
        assert!(matches!(holder.0, Some(Recipe::Loft { .. })));
        assert_eq!(serde_json::to_value(&holder).unwrap(), loft);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::{Body, Curve};

    const X: Point = [1.0, 0.0, 0.0];

    fn line() -> Curve {
        Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap()
    }

    fn mirror() -> Similarity {
        Similarity::mirror([0.0; 3], X)
    }

    /// A line and its mirror image, with history on.
    fn with_child() -> (Document, u64, u64) {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add(line());
        let child = doc.copy_transformed(&[source], &mirror())[0];
        doc.record_recipe(
            child,
            Recipe::Mirror {
                source,
                change: mirror(),
            },
        );
        (doc, source, child)
    }

    fn start_of(doc: &Document, id: u64) -> Point {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.curve().unwrap().sample().unwrap()[0]
    }

    #[test]
    fn a_child_follows_its_source() {
        let (mut doc, source, child) = with_child();
        doc.translate(&[source], [3.0, 1.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, child), [-4.0, 1.0, 0.0]);
    }

    #[test]
    fn nothing_is_remembered_with_recording_off() {
        let mut doc = Document::default();
        let source = doc.add(line());
        let child = doc.copy_transformed(&[source], &mirror())[0];
        doc.record_recipe(
            child,
            Recipe::Mirror {
                source,
                change: mirror(),
            },
        );
        assert_eq!(doc.recipe_of(child), None);
    }

    #[test]
    fn deleting_the_source_leaves_the_child_and_forgets_the_recipe() {
        let (mut doc, source, child) = with_child();
        doc.remove(&[source]);
        doc.refresh_history();
        assert_eq!(doc.recipe_of(child), None);
        assert_eq!(start_of(&doc, child), [-1.0, 0.0, 0.0]);
    }

    #[test]
    fn editing_the_child_breaks_its_history() {
        let (mut doc, source, child) = with_child();
        doc.translate(&[child], [0.0, 5.0, 0.0]);
        assert_eq!(doc.recipe_of(child), None);
        doc.translate(&[source], [9.0, 0.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, child), [-1.0, 5.0, 0.0]);
    }

    #[test]
    fn moving_source_and_child_together_keeps_the_child_where_it_was_moved() {
        let (mut doc, source, child) = with_child();
        let both = [source, child];
        doc.translate(&both, [0.0, 5.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, source), [1.0, 5.0, 0.0]);
        assert_eq!(start_of(&doc, child), [-1.0, 5.0, 0.0]);
    }

    #[test]
    fn a_chain_of_children_updates_in_one_pass() {
        let (mut doc, source, child) = with_child();
        let shift = Similarity::mirror([10.0, 0.0, 0.0], X);
        let grandchild = doc.copy_transformed(&[child], &shift)[0];
        doc.record_recipe(
            grandchild,
            Recipe::Mirror {
                source: child,
                change: shift,
            },
        );
        doc.translate(&[source], [1.0, 0.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, grandchild), [22.0, 0.0, 0.0]);
    }

    #[test]
    fn recipes_are_kept_in_files() {
        let (doc, _, child) = with_child();
        let text = serde_json::to_string(doc.state()).unwrap();
        let back: crate::State = serde_json::from_str(&text).unwrap();
        assert_eq!(&back, doc.state());
        assert!(
            back.objects
                .iter()
                .any(|o| o.id == child && o.recipe.is_some())
        );
    }

    #[test]
    fn a_mesh_made_with_history_follows_its_solid() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        let recipe = Recipe::MeshOf {
            source,
            density: 0.5,
        };
        let shape = doc.state().objects[0].shape.clone();
        let made = recipe.make(&[&shape]).unwrap();
        let mesh = doc.add_shape(made);
        doc.record_recipe(mesh, recipe);
        let bounds = |doc: &Document| {
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == mesh)
                .and_then(|o| o.shape.mesh())
                .and_then(curva_mesh::Mesh::bounds)
                .unwrap()
        };
        assert_eq!(bounds(&doc), ([0.0; 3], [10.0, 10.0, 10.0]));
        // The solid grows; the mesh follows it.
        doc.replace_shape(
            source,
            Shape::Body(Body::cuboid([0.0; 3], [20.0, 10.0, 5.0]).unwrap()),
        );
        doc.refresh_history();
        assert_eq!(bounds(&doc), ([0.0; 3], [20.0, 10.0, 5.0]));
        assert!(doc.recipe_of(mesh).is_some());
        // A curve in the solid's place cannot be meshed: the mesh forgets its recipe and stays.
        doc.replace_shape(source, Shape::Curve(line()));
        doc.refresh_history();
        assert!(doc.recipe_of(mesh).is_none());
        assert_eq!(bounds(&doc), ([0.0; 3], [20.0, 10.0, 5.0]));
    }

    /// A line, a mirror of it, and a mirror of that, all remembered, with history on.
    fn with_chain() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(line());
        let b = doc.copy_transformed(&[a], &mirror())[0];
        doc.record_recipe(
            b,
            Recipe::Mirror {
                source: a,
                change: mirror(),
            },
        );
        let c = doc.copy_transformed(&[b], &mirror())[0];
        doc.record_recipe(
            c,
            Recipe::Mirror {
                source: b,
                change: mirror(),
            },
        );
        (doc, a, b, c)
    }

    fn shape_of(doc: &Document, id: u64) -> Shape {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
            .clone()
    }

    #[test]
    fn a_changed_input_remakes_its_chain_once() {
        let (mut doc, a, b, c) = with_chain();
        doc.refresh_history();
        assert_eq!(doc.remakes, 0, "nothing changed, so nothing is remade");
        let other = Curve::line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap();
        doc.replace(a, other);
        doc.remakes = 0;
        doc.refresh_history();
        assert_eq!(
            doc.remakes, 2,
            "the mirror and the mirror of it follow the input"
        );
        assert_ne!(shape_of(&doc, c), shape_of(&doc, b));
    }

    #[test]
    fn an_unrelated_edit_remakes_nothing() {
        let (mut doc, _, _, _) = with_chain();
        doc.refresh_history();
        doc.add(Curve::line([9.0, 9.0, 0.0], [9.5, 9.0, 0.0]).unwrap());
        doc.remakes = 0;
        doc.refresh_history();
        assert_eq!(doc.remakes, 0);
    }

    #[test]
    fn a_change_that_keeps_the_shape_remakes_nothing() {
        let (mut doc, a, _, _) = with_chain();
        doc.refresh_history();
        std::sync::Arc::make_mut(doc.state.objects.iter_mut().find(|o| o.id == a).unwrap()).name =
            "renamed".to_owned();
        doc.remakes = 0;
        doc.refresh_history();
        assert_eq!(doc.remakes, 0, "a new name is not a new shape");
    }

    #[test]
    fn a_model_read_from_a_file_remakes_nothing_until_an_edit() {
        let (doc, _, _, _) = with_chain();
        let mut opened = Document::default();
        opened.set_recording_history(true);
        opened.state = doc.state().clone();
        opened.remember_inputs();
        opened.refresh_history();
        assert_eq!(opened.remakes, 0);
    }

    #[test]
    fn undo_brings_back_the_shape_it_had() {
        let (mut doc, a, b, _) = with_chain();
        doc.refresh_history();
        let before = shape_of(&doc, b);
        let state_before = doc.state().clone();
        doc.replace(a, Curve::line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap());
        doc.refresh_history();
        doc.record_change(state_before);
        assert!(doc.undo());
        doc.remakes = 0;
        doc.refresh_history();
        assert_eq!(shape_of(&doc, b), before);
        assert_eq!(
            doc.remakes, 2,
            "the restored input differs from the last one it was made from"
        );
        assert!(doc.redo());
        doc.refresh_history();
    }

    /// Two circles and a loft through them, remembered, with history on.
    fn with_loft() -> (Document, u64, u64, u64) {
        use curva_kernel::Body;
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        let body = Body::lofted(
            &[
                Curve::circle([0.0; 3], 2.0).unwrap(),
                Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap(),
            ],
            false,
        )
        .unwrap();
        let loft = doc.add_shape(Shape::Body(body));
        doc.record_recipe(
            loft,
            Recipe::Loft {
                inputs: vec![LoftInput::Linked(a), LoftInput::Linked(b)],
            },
        );
        doc.refresh_history();
        (doc, a, b, loft)
    }

    fn area_of(doc: &Document, id: u64) -> f64 {
        shape_of(doc, id).body().unwrap().area().unwrap()
    }

    #[test]
    fn deleting_a_loft_curve_keeps_a_copy_and_the_loft_still_follows_the_rest() {
        let (mut doc, a, b, loft) = with_loft();
        let before = area_of(&doc, loft);
        doc.remove(&[b]);
        doc.refresh_history();
        assert!(doc.recipe_of(loft).is_some(), "the loft keeps its memory");
        assert!(matches!(
            doc.recipe_of(loft),
            Some(Recipe::Loft { inputs }) if matches!(inputs[1], LoftInput::Copied(_))
        ));
        assert_eq!(
            area_of(&doc, loft),
            before,
            "deleting nothing changes the loft"
        );
        doc.replace(a, Curve::circle([0.0; 3], 4.0).unwrap());
        doc.remakes = 0;
        doc.refresh_history();
        assert_eq!(
            doc.remakes, 1,
            "the loft remakes from its copy and the remaining curve"
        );
    }

    #[test]
    fn a_loft_copied_with_its_curves_is_linked_to_the_copies() {
        let (mut doc, a, b, loft) = with_loft();
        let copies = doc.copy_transformed(&[a, b, loft], &mirror());
        let (a2, b2, loft2) = (copies[0], copies[1], copies[2]);
        assert!(matches!(
            doc.recipe_of(loft2),
            Some(Recipe::Loft { inputs }) if inputs == vec![LoftInput::Linked(a2), LoftInput::Linked(b2)]
        ));
        let original = area_of(&doc, loft);
        doc.replace(b2, Curve::circle([0.0, 0.0, 3.0], 5.0).unwrap());
        doc.refresh_history();
        assert_eq!(
            area_of(&doc, loft),
            original,
            "editing the copy's curve leaves the original"
        );
        assert_ne!(area_of(&doc, loft2), original, "and changes the copy");
    }

    #[test]
    fn a_loft_copied_alone_owns_its_curves() {
        let (mut doc, a, _, loft) = with_loft();
        let copy = doc.copy_transformed(&[loft], &mirror())[0];
        assert!(matches!(
            doc.recipe_of(copy),
            Some(Recipe::Loft { inputs }) if inputs.iter().all(|i| matches!(i, LoftInput::Copied(_)))
        ));
        let before = area_of(&doc, copy);
        doc.replace(a, Curve::circle([0.0; 3], 6.0).unwrap());
        doc.refresh_history();
        assert_eq!(
            area_of(&doc, copy),
            before,
            "editing the original's curve leaves the copy"
        );
    }

    #[test]
    fn a_loft_pasted_owns_its_curves() {
        let (mut doc, a, _, loft) = with_loft();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == loft)
            .unwrap()
            .shape
            .clone();
        let memory = doc.copy_memory_of(loft);
        let pasted = doc.add_shape_with_memory(shape, None, memory);
        assert!(matches!(
            doc.recipe_of(pasted),
            Some(Recipe::Loft { inputs }) if inputs.iter().all(|i| matches!(i, LoftInput::Copied(_)))
        ));
        let before = area_of(&doc, pasted);
        doc.replace(a, Curve::circle([0.0; 3], 6.0).unwrap());
        doc.refresh_history();
        assert_eq!(
            area_of(&doc, pasted),
            before,
            "the paste does not follow the original"
        );
    }
}
