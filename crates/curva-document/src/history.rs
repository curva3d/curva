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
    /// A loft through the curves `sources`, in the order they were made (#loft memory). Its
    /// input curves stay remembered, so the loft can be edited through them.
    Loft {
        /// The curves it is lofted through, in order.
        sources: Vec<u64>,
    },
}

impl Recipe {
    /// The objects it is made from, in order.
    #[must_use]
    pub fn source_ids(&self) -> Vec<u64> {
        match self {
            Self::Mirror { source, .. }
            | Self::Offset { source, .. }
            | Self::MeshOf { source, .. } => vec![*source],
            Self::Loft { sources } => sources.clone(),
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
        let sources: Option<Vec<std::sync::Arc<crate::Object>>> = recipe
            .source_ids()
            .into_iter()
            .map(|source| self.state.objects.iter().find(|o| o.id == source).cloned())
            .collect();
        let Some(sources) = sources else {
            return;
        };
        if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id) {
            std::sync::Arc::make_mut(object).recipe = Some(recipe);
            self.made_from.insert(id, sources);
        }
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
            let sources: Option<Vec<_>> = recipe
                .source_ids()
                .iter()
                .map(|source| by_id.get(source).cloned())
                .collect();
            if let Some(sources) = sources {
                self.made_from.insert(object.id, sources);
            }
        }
    }

    /// Remakes the objects made with History from the objects they follow, but only those whose
    /// inputs changed since they were last made (#912). An input that is the same `Arc` as the one
    /// kept when the object was made is unchanged, since any edit to it clones it first. A
    /// different `Arc` with an equal shape (a new colour or name, say) is not a change either.
    fn refresh_curve_history(&mut self) {
        for index in 0..self.state.objects.len() {
            let Some(recipe) = self.state.objects[index].recipe.clone() else {
                continue;
            };
            let id = self.state.objects[index].id;
            let sources: Option<Vec<std::sync::Arc<crate::Object>>> = recipe
                .source_ids()
                .into_iter()
                .map(|source| {
                    self.state
                        .objects
                        .iter()
                        .find(|object| object.id == source)
                        .filter(|object| recipe.takes(&object.shape))
                        .cloned()
                })
                .collect();
            let Some(sources) = sources else {
                self.made_from.remove(&id);
                std::sync::Arc::make_mut(&mut self.state.objects[index]).recipe = None;
                continue;
            };
            let unchanged = self.made_from.get(&id).is_some_and(|kept| {
                kept.len() == sources.len()
                    && kept.iter().zip(&sources).all(|(old, new)| {
                        std::sync::Arc::ptr_eq(old, new) || old.shape == new.shape
                    })
            });
            if unchanged {
                self.made_from.insert(id, sources);
                continue;
            }
            let shapes: Vec<&Shape> = sources.iter().map(|object| &object.shape).collect();
            if let Some(made) = recipe.make(&shapes) {
                std::sync::Arc::make_mut(&mut self.state.objects[index]).shape = made;
                self.made_from.insert(id, sources);
                #[cfg(test)]
                {
                    self.remakes += 1;
                }
            }
        }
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
}
