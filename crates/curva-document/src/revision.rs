//! The document's revision: a number that changes with every recorded change, undo, redo, restore
//! and squash. Each is a number no other state in the run has, so a view can tell that the model
//! it shows is not the one it drew, even when another file has the same counts. Not saved.

use crate::Document;
use std::sync::atomic::{AtomicU64, Ordering};

/// A document's revision, numbered from one run-wide counter.
#[derive(Debug)]
pub(crate) struct Revision(u64);

static NEXT: AtomicU64 = AtomicU64::new(1);

impl Default for Revision {
    /// A new document, made by new, open or load, starts at a number no other state has.
    fn default() -> Self {
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Revision {
    /// Gives the document a new number: its state has changed.
    pub(crate) fn bump(&mut self) {
        self.0 = NEXT.fetch_add(1, Ordering::Relaxed);
    }
}

impl Document {
    /// This model's revision: it changes with every change, undo, redo, restore and squash, and
    /// differs between two documents and between two states of one document.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision.0
    }

    /// Marks the model as changed without recording an undo step, for a change made while a drag
    /// is still open or a setting that is not undoable. Caches built on the revision are let go.
    pub(crate) fn touch(&mut self) {
        self.revision.bump();
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use curva_kernel::Curve;

    /// A change, an undo and a redo each give a new revision, and two documents never share one.
    #[test]
    fn each_change_undo_and_redo_gives_a_new_revision_and_documents_differ() {
        let mut doc = Document::default();
        let other = Document::default();
        assert_ne!(doc.revision(), other.revision());
        let start = doc.revision();
        let before = doc.state().clone();
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        doc.record_change(before);
        let changed = doc.revision();
        assert_ne!(changed, start, "a recorded change");
        assert!(doc.undo());
        let undone = doc.revision();
        assert_ne!(undone, changed, "an undo");
        assert!(doc.redo());
        assert_ne!(doc.revision(), undone, "a redo");
    }

    /// Every change a panel makes gives a new revision, also those that come while the pointer is
    /// held and are recorded only when it is let go.
    #[test]
    fn a_panels_change_gives_a_new_revision_also_during_a_drag() {
        let mut doc = Document::default();
        let mut drags = crate::drag_steps::DragSteps::default();
        let layer = doc.layers()[0].id;
        drags.observe(&mut doc, true, false);
        for grey in [0.1, 0.2, 0.3] {
            let before = doc.revision();
            drags.change(&mut doc, |doc| {
                doc.set_layer_colour(layer, [grey; 3]);
            });
            assert_ne!(doc.revision(), before, "{grey}");
        }
        let held = doc.revision();
        drags.observe(&mut doc, false, false);
        assert_ne!(doc.revision(), held, "let go");
        let before = doc.revision();
        drags.change(&mut doc, |doc| doc.set_layer_collapsed(layer, true));
        assert_ne!(doc.revision(), before, "folding a layer");
        let kept = doc.revision();
        doc.set_layer_colour(layer, [0.3; 3]);
        assert_ne!(doc.revision(), kept, "without an undo step");
    }
}
