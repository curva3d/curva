//! The layer commands Rhino users type daily: `OneLayerOn`, `DeleteLayer` and `RenameLayer`.
//! Each says what it did, or why it did not.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The id of the layer called `name`, ignoring case.
fn layer_named(doc: &Document, name: &str) -> Option<u64> {
    doc.layers()
        .iter()
        .find(|layer| layer.name.eq_ignore_ascii_case(name))
        .map(|layer| layer.id)
}

/// `OneLayerOn`: turns one layer on and every other layer off, as Rhino does. The current layer
/// cannot be turned off, so it stays on, and the message says so. One undo step.
#[derive(Default)]
pub struct OneLayerOn;

impl Command for OneLayerOn {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.onelayeron.name", Kind::Path)),
            Some(Answer::Path(name)) => {
                let name = name.trim().to_owned();
                let Some(chosen) = layer_named(doc, &name) else {
                    return Step::Failed(Message::with("error.no_layer", vec![name]));
                };
                let others: Vec<u64> = doc
                    .layers()
                    .iter()
                    .map(|layer| layer.id)
                    .filter(|id| *id != chosen)
                    .collect();
                for id in others {
                    doc.set_layer_visible(id, false);
                }
                doc.set_layer_visible(chosen, true);
                if !doc.state().layer_shown(chosen) {
                    // Under a parent that is off: the parent has to be on first.
                    return Step::Failed(Message::with("error.layer_parent_off", vec![name]));
                }
                let current = doc.current_layer();
                if current != chosen && doc.state().layer_shown(current) {
                    let current_name = doc.state().layer_path(current);
                    return Step::Done(Some(Message::with(
                        "done.onelayeron_current",
                        vec![name, current_name],
                    )));
                }
                Step::Done(Some(Message::with("done.onelayeron", vec![name])))
            }
            _ => unexpected(),
        }
    }
}

/// `DeleteLayer`: deletes a layer and its sublayers when nothing on them is in use. The current
/// layer, and a layer with objects on it, are refused, and the message says which.
#[derive(Default)]
pub struct DeleteLayer;

impl Command for DeleteLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.deletelayer.name", Kind::Path)),
            Some(Answer::Path(name)) => {
                let name = name.trim().to_owned();
                let Some(id) = layer_named(doc, &name) else {
                    return Step::Failed(Message::with("error.no_layer", vec![name]));
                };
                let tree = doc.state().layer_tree(id);
                if tree.contains(&doc.current_layer()) {
                    return Step::Failed(Message::with("error.layer_current", vec![name]));
                }
                if !doc.delete_layer(id) {
                    return Step::Failed(Message::with("error.layer_in_use", vec![name]));
                }
                Step::Done(Some(Message::with("done.deletelayer", vec![name])))
            }
            _ => unexpected(),
        }
    }
}

/// `RenameLayer`: gives a layer a new name. A name another layer has is refused.
#[derive(Default)]
pub struct RenameLayer {
    layer: Option<u64>,
}

impl Command for RenameLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.renamelayer.name", Kind::Path)),
            Some(Answer::Path(name)) if self.layer.is_none() => {
                let name = name.trim().to_owned();
                match layer_named(doc, &name) {
                    Some(id) => {
                        self.layer = Some(id);
                        Step::Ask(Request::new("prompt.renamelayer.new", Kind::Path))
                    }
                    None => Step::Failed(Message::with("error.no_layer", vec![name])),
                }
            }
            Some(Answer::Path(text)) => {
                let Some(id) = self.layer else {
                    return unexpected();
                };
                let new = text.trim().to_owned();
                if new.is_empty() {
                    return Step::Ask(Request::new("prompt.renamelayer.new", Kind::Path));
                }
                if layer_named(doc, &new).is_some_and(|other| other != id) {
                    return Step::Failed(Message::with("error.layer_name_taken", vec![new]));
                }
                let old = doc.state().layer_path(id);
                doc.rename_layer(id, new.clone());
                Step::Done(Some(Message::with("done.renamelayer", vec![old, new])))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn one_layer_on_turns_the_others_off_and_undoes_in_one_step() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let other = doc.add_layer("Other".to_owned());
        let before = doc.state().clone();
        run(&mut doc, &["onelayeron", "walls"]);
        assert!(doc.state().layer_shown(walls));
        assert!(!doc.state().layer_shown(other));
        // The current layer (layer 0) cannot be turned off, so it stays on: the message says so.
        assert!(doc.state().layer_shown(doc.current_layer()));
        assert!(doc.undo());
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn delete_layer_refuses_the_current_layer_and_one_in_use() {
        let mut doc = Document::default();
        let old = doc.add_layer("Old".to_owned());
        let used = doc.add_layer("Used".to_owned());
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.move_to_layer(&[line], used);
        doc.set_current_layer(old);
        run(&mut doc, &["deletelayer", "old"]);
        assert!(doc.state().layer(old).is_some(), "the current layer stays");
        let first = doc.layers()[0].id;
        doc.set_current_layer(first);
        run(&mut doc, &["deletelayer", "used"]);
        assert!(
            doc.state().layer(used).is_some(),
            "a layer with objects stays"
        );
        run(&mut doc, &["deletelayer", "old"]);
        assert!(
            doc.state().layer(old).is_none(),
            "an empty layer is deleted"
        );
    }

    #[test]
    fn rename_layer_changes_the_name_and_refuses_a_taken_one() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        doc.add_layer("Doors".to_owned());
        run(&mut doc, &["renamelayer", "walls", "Partitions"]);
        assert_eq!(doc.state().layer(walls).unwrap().name, "Partitions");
        run(&mut doc, &["renamelayer", "partitions", "Doors"]);
        assert_eq!(doc.state().layer(walls).unwrap().name, "Partitions");
    }
}
