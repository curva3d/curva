//! Edges and faces of surfaces and solids picked for commands such as FilletEdge and Shell.
//! Which are picked is not saved and not part of undo.

use crate::{Document, Shape};

/// One edge: the object it belongs to and its number among that body's edges.
pub type EdgePick = (u64, usize);

/// One face: the object it belongs to and its number among that body's faces.
pub type FacePick = (u64, usize);

impl Document {
    /// The picked faces, leaving out those of objects that are gone or no longer bodies.
    #[must_use]
    pub fn face_selection(&self) -> Vec<FacePick> {
        self.face_selection
            .iter()
            .copied()
            .filter(|(id, _)| {
                self.state
                    .objects
                    .iter()
                    .any(|o| o.id == *id && o.shape.body().is_some())
            })
            .collect()
    }

    /// Replaces the picked faces.
    pub fn select_faces(&mut self, faces: &[FacePick]) {
        self.face_selection = faces.to_vec();
    }

    /// The picked edges, leaving out those of objects that are gone or no longer bodies.
    #[must_use]
    pub fn edge_selection(&self) -> Vec<EdgePick> {
        self.edge_selection
            .iter()
            .copied()
            .filter(|(id, _)| {
                self.state
                    .objects
                    .iter()
                    .any(|o| o.id == *id && o.shape.body().is_some())
            })
            .collect()
    }

    /// Replaces the picked edges.
    pub fn select_edges(&mut self, edges: &[EdgePick]) {
        self.edge_selection = edges.to_vec();
    }

    /// Replaces an object's shape, keeping its id, layer and name.
    pub fn replace_shape(&mut self, id: u64, shape: Shape) {
        if self.count_left(&[id]).is_empty() {
            return;
        }
        let had_memory = self.state.object(id).is_some_and(|o| o.recipe.is_some());
        self.replace_shape_all(id, shape);
        if had_memory && self.state.object(id).is_some_and(|o| o.recipe.is_none()) {
            self.memory_forgotten += 1;
        }
    }

    /// Replaces several objects' shapes in one change. A hidden or locked object is left as it is
    /// and counted. A door or window goes with its wall only when the wall really changed: a wall
    /// skipped as locked or hidden leaves its doors and windows where they are.
    pub fn replace_shapes(&mut self, changes: Vec<(u64, Shape)>) {
        let batch: Vec<u64> = changes.iter().map(|(id, _)| *id).collect();
        let (doors, others): (Vec<_>, Vec<_>) = changes
            .into_iter()
            .partition(|(id, _)| self.opo_object(*id).is_some_and(|opo| opo.host.is_some()));
        let mut changed = Vec::new();
        // A live boolean's input follows its result when the result really changed, hidden or not.
        let (inputs, rest): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|(id, _)| self.state.object(*id).is_some_and(|o| o.input_of.is_some()));
        for (id, shape) in rest {
            if !self.count_left(&[id]).is_empty() {
                changed.push(id);
                self.replace_shape_all(id, shape);
            }
        }
        for (id, shape) in inputs {
            let follows = self
                .state
                .object(id)
                .and_then(|o| o.input_of)
                .is_some_and(|r| changed.contains(&r));
            if follows || !self.count_left(&[id]).is_empty() {
                changed.push(id);
                self.replace_shape_all(id, shape);
            }
        }
        for (id, shape) in doors {
            let wall = self.opo_object(id).and_then(|opo| opo.host).map(|h| h.wall);
            match wall {
                // Its wall changed: the door goes with it, locked or not.
                Some(wall) if changed.contains(&wall) => self.replace_shape_all(id, shape),
                // Its wall is in this change but stayed: the door stays too, uncounted.
                Some(wall) if batch.contains(&wall) => {}
                // Its wall is not in this change: the door moves on its own if it may.
                _ => {
                    if !self.count_left(&[id]).is_empty() {
                        self.replace_shape_all(id, shape);
                    }
                }
            }
        }
    }

    /// Replaces an object's shape even when it is locked or hidden: for a wall rebuilding its own
    /// corners, or a live input following its boolean.
    pub(crate) fn replace_shape_all(&mut self, id: u64, shape: Shape) {
        // An object that stops being a solid, as an Explode in place leaves it, is gone for the
        // walls that follow it: they keep the top it had (see `keep_last_tops`).
        if shape.body().is_none() && !matches!(shape, Shape::Opo(_)) {
            self.keep_last_tops(&std::collections::BTreeSet::from([id]));
        }
        if let Some(object) = self.state.object_mut(id) {
            let object = std::sync::Arc::make_mut(object);
            object.shape = shape;
            object.recipe = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn edges_of_bodies_stay_picked_and_others_drop_out() {
        let mut doc = Document::default();
        let solid = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select_edges(&[(solid, 2), (line, 0)]);
        assert_eq!(doc.edge_selection(), [(solid, 2)]);
        doc.remove(&[solid]);
        assert!(doc.edge_selection().is_empty());
    }
}
