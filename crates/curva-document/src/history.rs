//! History: objects that remember how they were made and follow the object they came from: a
//! curve from a curve (mirror, offset), a mesh from a surface or solid (Rhino's `Mesh`, #335).

use crate::{Document, Shape};
use curva_kernel::{Point, Similarity};
use serde::{Deserialize, Serialize};

/// How an object was made from another.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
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
}

impl Recipe {
    fn source(&self) -> u64 {
        match self {
            Self::Mirror { source, .. }
            | Self::Offset { source, .. }
            | Self::MeshOf { source, .. } => *source,
        }
    }

    /// Whether it can be made from `source`'s kind of shape: a curve for a mirror or offset, a
    /// surface or solid for a mesh.
    fn takes(&self, source: &Shape) -> bool {
        match self {
            Self::Mirror { .. } | Self::Offset { .. } => source.curve().is_some(),
            Self::MeshOf { .. } => source.body().is_some(),
        }
    }

    /// The object made from `source`, if it can be made.
    fn make(&self, source: &Shape) -> Option<Shape> {
        match self {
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
        if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id) {
            std::sync::Arc::make_mut(object).recipe = Some(recipe);
        }
    }

    /// The recipe an object remembers, if any.
    #[must_use]
    pub fn recipe_of(&self, id: u64) -> Option<Recipe> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.recipe)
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

    /// Remembers the objects made with History as they are in a file just opened, so that opening
    /// does not remake them: the stored results stand until an input changes (spec
    /// `object-memory.md` §9).
    pub(crate) fn remember_history_as_opened(&mut self) {
        self.history_made.clear();
        for index in 0..self.state.objects.len() {
            let Some(recipe) = self.state.objects[index].recipe else {
                continue;
            };
            let source = self
                .state
                .objects
                .iter()
                .find(|object| object.id == recipe.source())
                .filter(|object| recipe.takes(&object.shape))
                .cloned();
            if let Some(source) = source {
                let id = self.state.objects[index].id;
                let made = std::sync::Arc::downgrade(&self.state.objects[index]);
                self.history_made
                    .insert(id, (std::sync::Arc::downgrade(&source), made));
            }
        }
    }

    /// Remakes the objects made with History from the objects they follow, but only those whose
    /// source or own copy is a different object from the one the last refresh left. Holding a
    /// weak reference makes any later change to an object a new allocation, so "same allocation"
    /// means "unchanged since" (#912).
    fn refresh_curve_history(&mut self) {
        self.history_made
            .retain(|_, (_, made)| made.strong_count() > 0);
        for index in 0..self.state.objects.len() {
            let id = self.state.objects[index].id;
            let Some(recipe) = self.state.objects[index].recipe else {
                self.history_made.remove(&id);
                continue;
            };
            let source = self
                .state
                .objects
                .iter()
                .find(|object| object.id == recipe.source())
                .filter(|object| recipe.takes(&object.shape))
                .cloned();
            let Some(source) = source else {
                std::sync::Arc::make_mut(&mut self.state.objects[index]).recipe = None;
                self.history_made.remove(&id);
                continue;
            };
            let current = &self.state.objects[index];
            let unchanged = self.history_made.get(&id).is_some_and(|(from, made)| {
                from.ptr_eq(&std::sync::Arc::downgrade(&source))
                    && made.ptr_eq(&std::sync::Arc::downgrade(current))
            });
            if unchanged {
                continue;
            }
            if let Some(made) = recipe.make(&source.shape) {
                std::sync::Arc::make_mut(&mut self.state.objects[index]).shape = made;
            }
            // A source that cannot give a result leaves the object as it was; its outcome is
            // still remembered, since the same inputs give the same result.
            let made = std::sync::Arc::downgrade(&self.state.objects[index]);
            self.history_made
                .insert(id, (std::sync::Arc::downgrade(&source), made));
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

    /// Each object as it is now, held weakly so that a change to it shows as a new allocation.
    fn snapshot(doc: &Document) -> Vec<std::sync::Weak<crate::Object>> {
        doc.state()
            .objects
            .iter()
            .map(std::sync::Arc::downgrade)
            .collect()
    }

    /// How many objects are not the allocation the snapshot holds for them.
    fn replaced(doc: &Document, before: &[std::sync::Weak<crate::Object>]) -> usize {
        doc.state()
            .objects
            .iter()
            .zip(before)
            .filter(|(now, was)| !was.ptr_eq(&std::sync::Arc::downgrade(now)))
            .count()
    }

    #[test]
    fn a_refresh_remakes_only_what_changed() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let mut sources = Vec::new();
        for i in 0..20 {
            let x = f64::from(i) * 3.0;
            let source = doc.add(Curve::line([x, 0.0, 0.0], [x + 1.0, 0.0, 0.0]).unwrap());
            let child = doc.copy_transformed(&[source], &mirror())[0];
            doc.record_recipe(
                child,
                Recipe::Mirror {
                    source,
                    change: mirror(),
                },
            );
            sources.push(source);
        }
        doc.refresh_history();
        let before = snapshot(&doc);
        doc.refresh_history();
        assert_eq!(
            replaced(&doc, &before),
            0,
            "nothing changed, so nothing is remade"
        );

        // Moving one source changes it and the one mirror image that follows it, and no other.
        let before = snapshot(&doc);
        doc.translate(&[sources[7]], [0.0, 2.0, 0.0]);
        doc.refresh_history();
        assert_eq!(replaced(&doc, &before), 2);
    }

    #[test]
    fn opening_a_file_keeps_stored_results_until_an_input_changes() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add(line());
        // A stored result that the mirror of the source would not give today.
        let child = doc.add(Curve::line([9.0, 9.0, 0.0], [10.0, 9.0, 0.0]).unwrap());
        doc.record_recipe(
            child,
            Recipe::Mirror {
                source,
                change: mirror(),
            },
        );
        let path = std::env::temp_dir().join(format!("curva-open-{}.curva", std::process::id()));
        doc.save(&path).unwrap();
        let mut opened = Document::open(&path).unwrap();
        std::fs::remove_file(&path).ok();

        opened.refresh_history();
        assert_eq!(
            start_of(&opened, child),
            [9.0, 9.0, 0.0],
            "opening and refreshing must not change the stored result"
        );

        opened.translate(&[source], [0.0, 1.0, 0.0]);
        opened.refresh_history();
        assert_eq!(start_of(&opened, child), [-1.0, 1.0, 0.0]);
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
        let made = recipe.make(&doc.state().objects[0].shape.clone()).unwrap();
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
}
