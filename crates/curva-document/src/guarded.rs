//! The guarded changes: a user's edit leaves hidden and locked objects alone and counts them.
//! Split out of `lib.rs` to keep that file under the size limit.

use super::*;

/// The ids given, as a set, so that a long list is matched in one lookup per object (#913).
pub(crate) fn id_set(ids: &[u64]) -> BTreeSet<u64> {
    ids.iter().copied().collect()
}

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
        self.keep_last_tops(&ids);
        self.forget_section_lines(&ids.iter().copied().collect::<Vec<u64>>());
        self.state
            .objects
            .retain(|object| !ids.contains(&object.id));
        self.selection.retain(|id| !ids.contains(id));
        self.forget_joints(&ids);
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
        let how = crate::history::Placement::Move(by);
        let mut forgot = 0;
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                let object = std::sync::Arc::make_mut(object);
                object.shape = object.shape.translated(by);
                if after_change(&mut object.recipe, &ids, &how) {
                    forgot += 1;
                }
            }
        }
        self.memory_forgotten += forgot;
        self.follow_holes(&|id| ids.contains(&id), &crate::blocks::moved_by(by));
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
        let reflects = change.reflects();
        // A member with an own profile, mirrored, gets the profile's mirror image (a copy, or the
        // profile itself when it is its own mirror), and its roll turns the other way.
        let mut mirrors: std::collections::BTreeMap<u64, u64> = std::collections::BTreeMap::new();
        if reflects {
            let own: Vec<(u64, u64)> = self
                .state
                .objects
                .iter()
                .filter(|o| ids.contains(&o.id))
                .filter_map(|o| match &o.shape {
                    Shape::Opo(opo) => opo.own_profile.map(|p| (o.id, p)),
                    _ => None,
                })
                .collect();
            for (object, profile) in own {
                if let Some(mirror) = self.mirrored_profile(profile) {
                    mirrors.insert(object, mirror);
                }
            }
        }
        let how = crate::history::Placement::Turn(*change);
        let mut forgot = 0;
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                let object = std::sync::Arc::make_mut(object);
                let id = object.id;
                object.shape = keep_storey_height(&object.shape, object.shape.mapped(change));
                if after_change(&mut object.recipe, &ids, &how) {
                    forgot += 1;
                }
                if reflects && let Shape::Opo(opo) = &mut object.shape {
                    if let Some(roll) = opo.values.get("roll").and_then(|v| v.as_f64()) {
                        opo.values.insert("roll".into(), (-roll).into());
                    }
                    if let Some(&profile) = mirrors.get(&id) {
                        opo.own_profile = Some(profile);
                    }
                    // Across a vertical plane, a member's left is its right; its centre and its top
                    // and bottom stay.
                    if change.mirrors_vertically()
                        && let Some(h) = opo.values.get("justification_h").and_then(|v| v.as_str())
                    {
                        let flipped = match h {
                            "left" => Some("right"),
                            "right" => Some("left"),
                            _ => None,
                        };
                        if let Some(flipped) = flipped {
                            opo.values.insert("justification_h".into(), flipped.into());
                        }
                    }
                }
            }
        }
        self.memory_forgotten += forgot;
        self.follow_holes(
            &|id| ids.contains(&id),
            &crate::blocks::of_similarity(change),
        );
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

/// Gives an object the memory it keeps after a change `how` made to it and to the objects `ids`
/// together. Returns whether it forgot how it was made.
fn after_change(
    recipe: &mut Option<crate::history::Recipe>,
    ids: &std::collections::BTreeSet<u64>,
    how: &crate::history::Placement,
) -> bool {
    let Some(old) = recipe.take() else {
        return false;
    };
    match old.followed(&|id| ids.contains(&id), how) {
        Some(kept) => {
            *recipe = Some(kept);
            false
        }
        None => true,
    }
}
