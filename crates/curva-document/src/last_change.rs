//! What the last recorded change made or altered, for `SelLast`. It is worked out only when asked,
//! from the state before the change and the state after it, so that recording a change does not
//! compare every object in the model (#913 follow-up).

use crate::{Document, Object, State};
use std::collections::BTreeMap;
use std::sync::Arc;

impl Document {
    /// The objects the last recorded change made or altered that still exist. An object is
    /// altered when its shape differs; renaming, hiding or recolouring it is not.
    #[must_use]
    pub fn last_changed(&self) -> Vec<u64> {
        let Some(change) = self.last_change.as_deref() else {
            return Vec::new();
        };
        let (before, after) = change;
        let earlier: BTreeMap<u64, &Arc<Object>> =
            before.objects.iter().map(|o| (o.id, o)).collect();
        let changed: Vec<u64> = after
            .objects
            .iter()
            .filter(|now| match earlier.get(&now.id) {
                // The same object in both states cannot have changed its shape.
                Some(was) => !Arc::ptr_eq(was, now) && was.shape != now.shape,
                None => true,
            })
            .map(|now| now.id)
            .collect();
        self.existing(&changed)
    }

    /// Keeps the states either side of a recorded change, for [`Self::last_changed`].
    pub(crate) fn keep_last_change(&mut self, before: &State) {
        self.last_change = Some(Box::new((before.clone(), self.state.clone())));
    }
}
