//! The one-layer commands, as Rhino has them: `OneLayerOff` turns off the layers of the objects
//! chosen, `OneLayerOn` shows only those layers and turns the rest off, and `OneLayerLock` locks
//! the layers of the objects chosen. Rhino's `OneLayerOn` and `OneLayerOff` are confirmed in its
//! docs; `OneLayerLock` is not yet confirmed against Rhino's own help page.

use crate::commands::ask_objects;
use crate::commands::support::chosen;
use crate::{Answer, Command, Step};
use curva_document::Document;
use std::collections::BTreeSet;

/// What a one-layer command does to the layers of the objects chosen.
#[derive(Clone, Copy)]
enum Change {
    /// Turns the layers off.
    Off,
    /// Shows the layers and turns every other layer off.
    On,
    /// Locks the layers.
    Lock,
}

/// Applies `change` to the layers of `objects`.
fn apply(doc: &mut Document, objects: &[u64], change: Change) {
    let picked: BTreeSet<u64> = objects.iter().filter_map(|id| doc.layer_of(*id)).collect();
    match change {
        Change::Off => {
            for id in &picked {
                doc.set_layer_visible(*id, false);
            }
        }
        Change::On => {
            let all: Vec<u64> = doc.layers().iter().map(|layer| layer.id).collect();
            for id in all {
                doc.set_layer_visible(id, picked.contains(&id));
            }
        }
        Change::Lock => {
            for id in &picked {
                doc.set_layer_locked(*id, true);
            }
        }
    }
}

/// One step of a one-layer command: asks for objects, then applies `change` to their layers.
fn step(doc: &mut Document, answer: Option<Answer>, change: Change) -> Step {
    let objects = chosen(doc, &answer);
    if objects.is_empty() {
        return ask_objects("prompt.onelayer.objects");
    }
    apply(doc, &objects, change);
    Step::Done(None)
}

/// `OneLayerOff`: turns off the layers of the objects chosen.
#[derive(Default)]
pub struct OneLayerOff;

impl Command for OneLayerOff {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        step(doc, answer, Change::Off)
    }
}

/// `OneLayerOn`: shows the layers of the objects chosen and turns every other layer off.
#[derive(Default)]
pub struct OneLayerOn;

impl Command for OneLayerOn {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        step(doc, answer, Change::On)
    }
}

/// `OneLayerLock`: locks the layers of the objects chosen.
#[derive(Default)]
pub struct OneLayerLock;

impl Command for OneLayerLock {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        step(doc, answer, Change::Lock)
    }
}

/// `SetLayerToObject`: makes the layer of the object chosen the current layer. Rhino's name for it
/// is confirmed in its Rhino 6 Mac docs; the Rhino 8 page is not checked yet.
#[derive(Default)]
pub struct SetLayerToObject;

impl Command for SetLayerToObject {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let objects = chosen(doc, &answer);
        let Some(layer) = objects.iter().find_map(|id| doc.layer_of(*id)) else {
            return ask_objects("prompt.setlayertoobject.object");
        };
        doc.set_current_layer(layer);
        Step::Done(None)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// Two layers, each with one line on it. Returns the document and the layers and objects.
    fn two_layers() -> (Document, u64, u64, u64, u64) {
        let mut doc = Document::default();
        let a = doc.add_layer("A".to_owned());
        let b = doc.add_layer("B".to_owned());
        let on_a = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let on_b = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.move_to_layer(&[on_a], a);
        doc.move_to_layer(&[on_b], b);
        (doc, a, b, on_a, on_b)
    }

    fn visible(doc: &Document, layer: u64) -> bool {
        doc.layers().iter().find(|l| l.id == layer).unwrap().visible
    }

    #[test]
    fn one_layer_off_turns_off_only_the_layer_of_the_object_chosen() {
        let (mut doc, a, b, on_a, _) = two_layers();
        doc.select(&[on_a]);
        run(&mut doc, &["OneLayerOff"]);
        assert!(!visible(&doc, a));
        assert!(visible(&doc, b));
    }

    #[test]
    fn one_layer_on_shows_only_the_layer_of_the_object_chosen() {
        let (mut doc, a, b, on_a, _) = two_layers();
        doc.select(&[on_a]);
        run(&mut doc, &["OneLayerOn"]);
        assert!(visible(&doc, a));
        assert!(!visible(&doc, b));
    }

    #[test]
    fn set_layer_to_object_makes_the_object_layer_current() {
        let (mut doc, a, _, on_a, _) = two_layers();
        doc.select(&[on_a]);
        run(&mut doc, &["SetLayerToObject"]);
        assert_eq!(doc.current_layer(), a);
    }

    #[test]
    fn one_layer_lock_locks_only_the_layer_of_the_object_chosen() {
        let (mut doc, a, b, on_a, _) = two_layers();
        doc.select(&[on_a]);
        run(&mut doc, &["OneLayerLock"]);
        let locked = |layer: u64| doc.layers().iter().find(|l| l.id == layer).unwrap().locked;
        assert!(locked(a));
        assert!(!locked(b));
    }
}
