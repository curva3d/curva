//! Isolate and Unisolate, as Rhino does them: Isolate hides every shown object in this space that
//! is not chosen, locked ones too, and remembers what it hid. Unisolate shows exactly those again.

use crate::Document;

impl Document {
    /// Hides every shown object in this space that is not in `chosen`, locked ones too, and keeps
    /// their ids for [`Self::unisolate`]. Returns how many were hidden.
    pub fn isolate(&mut self, chosen: &[u64]) -> usize {
        let others: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| {
                !o.hidden
                    && !chosen.contains(&o.id)
                    && o.space == self.space
                    && self.state.layer_shown(o.layer)
            })
            .map(|o| o.id)
            .collect();
        self.hide(&others);
        self.state.isolated = others.clone();
        others.len()
    }

    /// Shows exactly what the last Isolate hid, and nothing else. Layers are not changed here, so an
    /// object on a layer that is off still does not draw. Returns how many came back.
    pub fn unisolate(&mut self) -> usize {
        let ids = std::mem::take(&mut self.state.isolated);
        let mut shown = 0;
        for object in &mut self.state.objects {
            if object.hidden && ids.contains(&object.id) {
                std::sync::Arc::make_mut(object).hidden = false;
                shown += 1;
            }
        }
        shown
    }
}
