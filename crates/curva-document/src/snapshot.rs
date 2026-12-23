//! A read-only copy of the model for a worker thread to read while the user goes on working.
//!
//! The copy shares each object with the model (objects are kept behind `Arc`s), so taking it costs
//! one pointer per object and no copying of bodies. When the worker is done, its result is applied
//! only if the model is still the one the copy came from ([`Document::unchanged_since`]); otherwise
//! the result is dropped and the command says so. The selection and the view are not part of the
//! model state and are not in the copy, so a change to only those does not count.

use crate::{Document, state::State};

/// The model as it was when the copy was taken.
#[derive(Clone)]
pub struct Snapshot {
    state: State,
    /// The values kept for later runs of commands, which a result may depend on.
    remembered: std::collections::BTreeMap<String, f64>,
}

impl Document {
    /// A read-only copy of the model, to hand to a worker thread.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state.clone(),
            remembered: self.remembered.clone(),
        }
    }

    /// Whether the model is still exactly the one `snapshot` was taken from: the same objects
    /// (by identity, not by value) and the same layers, names and remembered values.
    #[must_use]
    pub fn unchanged_since(&self, snapshot: &Snapshot) -> bool {
        let (now, then) = (&self.state, &snapshot.state);
        now.objects.len() == then.objects.len()
            && now
                .objects
                .iter()
                .zip(&then.objects)
                .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
            && self.remembered == snapshot.remembered
            && {
                // Everything else in the state, with the objects taken out of both copies.
                let mut now = now.clone();
                let mut then = then.clone();
                now.objects.clear();
                then.objects.clear();
                now == then
            }
    }
}

impl Snapshot {
    /// A document holding the copied model, for reading. It has no undo and no view, and changes
    /// to it are not seen by the model it came from.
    #[must_use]
    pub fn document(&self) -> Document {
        Document {
            state: self.state.clone(),
            remembered: self.remembered.clone(),
            ..Document::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Document, Shape};
    use curva_kernel::Curve;

    fn line(x: f64) -> Shape {
        Shape::Curve(Curve::line([x, 0.0, 0.0], [x + 1.0, 0.0, 0.0]).unwrap())
    }

    #[test]
    fn a_snapshot_is_unchanged_until_the_model_changes() {
        let mut doc = Document::default();
        doc.add_shape(line(0.0));
        let snapshot = doc.snapshot();
        assert!(doc.unchanged_since(&snapshot));
        doc.add_shape(line(5.0));
        assert!(!doc.unchanged_since(&snapshot));
    }

    #[test]
    fn a_changed_object_makes_the_snapshot_stale() {
        let mut doc = Document::default();
        let id = doc.add_shape(line(0.0));
        let snapshot = doc.snapshot();
        doc.translate(&[id], [0.0, 1.0, 0.0]);
        assert!(!doc.unchanged_since(&snapshot));
    }

    #[test]
    fn selecting_does_not_make_the_snapshot_stale() {
        let mut doc = Document::default();
        let id = doc.add_shape(line(0.0));
        let snapshot = doc.snapshot();
        doc.select(&[id]);
        assert!(doc.unchanged_since(&snapshot));
    }

    #[test]
    fn a_removal_after_an_addition_is_still_a_change() {
        let mut doc = Document::default();
        doc.add_shape(line(0.0));
        let snapshot = doc.snapshot();
        let id = doc.add_shape(line(5.0));
        assert!(!doc.unchanged_since(&snapshot));
        doc.remove(&[id]);
        assert!(
            !doc.unchanged_since(&snapshot),
            "ids moved on, so the state differs"
        );
    }

    #[test]
    fn the_copy_reads_the_model_it_came_from() {
        let mut doc = Document::default();
        doc.add_shape(line(0.0));
        doc.add_shape(line(3.0));
        let copy = doc.snapshot().document();
        assert_eq!(copy.state().objects.len(), 2);
        assert_eq!(copy.state().objects[1].id, doc.state().objects[1].id);
    }

    #[test]
    #[ignore = "a timing run: cargo test -p curva-document --release snapshot -- --ignored --nocapture"]
    fn timing_on_five_thousand_objects() {
        let mut doc = Document::default();
        for i in 0..5_000 {
            doc.add_shape(line(f64::from(i)));
        }
        let start = std::time::Instant::now();
        let snapshot = doc.snapshot();
        let took = start.elapsed();
        let start = std::time::Instant::now();
        let same = doc.unchanged_since(&snapshot);
        let check = start.elapsed();
        assert!(same);
        println!("snapshot of 5,000 objects: {took:?}; unchanged check: {check:?}");
    }
}
