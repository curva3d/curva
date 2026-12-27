//! The guarded changes: a user's edit leaves hidden and locked objects alone and counts them.
//! Split out of `lib.rs` to keep that file under the size limit.

use super::*;

impl Document {
    /// Removes objects by id. A locked or hidden object stays, and is counted as left alone.
    pub fn remove(&mut self, ids: &[u64]) {
        let ids = self.count_left(ids);
        self.remove_all(&ids);
    }

    /// Removes objects, hidden and locked ones included: for a change that follows from the model,
    /// such as a live boolean's inputs when it is broken.
    pub(crate) fn remove_all(&mut self, ids: &[u64]) {
        let ids = id_set(ids);
        self.forget_section_lines(&ids.iter().copied().collect::<Vec<u64>>());
        self.state
            .objects
            .retain(|object| !ids.contains(&object.id));
        self.selection.retain(|id| !ids.contains(id));
        self.follow_covers();
    }

    /// Moves objects by a vector. Hidden objects and those on a locked layer do not move.
    pub fn translate(&mut self, ids: &[u64], by: Point) {
        let ids = self.count_left(ids);
        self.translate_all(&ids, by);
    }

    /// Moves objects by a vector, locked or hidden ones included: for changes that are not an edit
    /// by the user, such as a level moving with its walls.
    pub(crate) fn translate_all(&mut self, ids: &[u64], by: Point) {
        let places = self.places_of(ids);
        let ids = id_set(ids);
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                let object = std::sync::Arc::make_mut(object);
                object.shape = object.shape.translated(by);
                object.recipe = None;
            }
        }
        self.openings_stayed =
            self.rehost_places(&places, |p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]]);
    }

    /// Turns, mirrors or resizes objects. Hidden objects and those on a locked layer do not move.
    pub fn transform(&mut self, ids: &[u64], change: &Similarity) {
        let ids = self.count_left(ids);
        self.transform_all(&ids, change);
    }

    /// Turns, mirrors or resizes objects, locked or hidden ones included: for changes that are not
    /// an edit by the user, such as a unit change.
    pub(crate) fn transform_all(&mut self, ids: &[u64], change: &Similarity) {
        let places = self.places_of(ids);
        let ids = id_set(ids);
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                let object = std::sync::Arc::make_mut(object);
                object.shape = keep_storey_height(&object.shape, object.shape.mapped(change));
                object.recipe = None;
            }
        }
        self.openings_stayed = self.rehost_places(&places, |p| change.point(p));
    }

    /// The selected ids, in order.
    #[must_use]
    pub fn selection(&self) -> Vec<u64> {
        self.selection.iter().copied().collect()
    }

    /// The selected objects that may move: hidden objects and those on a locked layer never do.
    #[must_use]
    pub fn movable_selection(&self) -> Vec<u64> {
        self.movable_of(&self.selection())
    }

    /// Of `ids`, those that may move, and the count of the others is added to the command's count
    /// of objects left alone. The change path calls this, so every command is counted in one place.
    pub(crate) fn count_left(&mut self, ids: &[u64]) -> Vec<u64> {
        let kept = self.movable_of(ids);
        let existing = ids
            .iter()
            .filter(|id| self.state.objects.iter().any(|object| object.id == **id))
            .count();
        self.left_out += existing - kept.len();
        kept
    }

    /// How many objects the lock left alone since this was last asked; the count is cleared.
    pub fn take_left_out(&mut self) -> usize {
        std::mem::take(&mut self.left_out)
    }

    /// Of `ids`, those that may move: not hidden, and not on a locked layer. The guarded changes
    /// (`translate`, `transform`, `replace`, `replace_shape`, `replace_shapes`, `remove`, and the
    /// user edits such as `change_opo_by_user`) use this, so a locked or hidden object is not
    /// changed by a user's command. Changes that follow from the model use the internal
    /// `*_all` functions and are not guarded.
    #[must_use]
    pub fn movable_of(&self, ids: &[u64]) -> Vec<u64> {
        ids.iter()
            .copied()
            .filter(|id| {
                self.state
                    .objects
                    .iter()
                    .find(|object| object.id == *id)
                    .is_some_and(|object| {
                        !object.hidden && !object.locked && !self.state.layer_locked(object.layer)
                    })
            })
            .collect()
    }
}

/// A wall that reaches the storey above keeps its height, which its storeys give: a change moves
/// its path only. Any other shape is as `mapped` left it.
pub fn keep_storey_height(before: &Shape, mapped: Shape) -> Shape {
    match (before, mapped) {
        (Shape::Opo(old), Shape::Opo(mut new))
            if old.level.is_some_and(|level| level.reaches_above) =>
        {
            if let Some(height) = old.values.get("unconnected_height") {
                new.values
                    .insert("unconnected_height".to_owned(), height.clone());
            }
            Shape::Opo(new)
        }
        (_, mapped) => mapped,
    }
}
