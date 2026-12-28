use std::collections::BTreeSet;

use crate::Document;

impl Document {
    /// Leaves out of the selection the objects that are gone.
    pub(crate) fn drop_missing_selection(&mut self) {
        let existing: BTreeSet<u64> = self.state.objects.iter().map(|o| o.id).collect();
        self.selection.retain(|id| existing.contains(id));
    }
}
