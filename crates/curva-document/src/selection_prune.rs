use std::collections::BTreeSet;

use crate::Document;

impl Document {
    /// Leaves out of the selection what can no longer be picked: objects that are gone, hidden or
    /// locked, and objects on a layer that is off or locked. Undo, redo and any change that hides
    /// or locks an object (a block edit, a live boolean) can leave such an object selected, and a
    /// grip would then change it.
    pub(crate) fn drop_missing_selection(&mut self) {
        let state = &self.state;
        let pickable: BTreeSet<u64> = state
            .objects
            .iter()
            .filter(|o| {
                !o.hidden && !o.locked && state.layer_shown(o.layer) && !state.layer_locked(o.layer)
            })
            .map(|o| o.id)
            .collect();
        self.selection.retain(|id| pickable.contains(id));
    }
}
