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
                if let Some(key) = doc.visibility_refusal(chosen, true) {
                    return Step::Failed(Message::with(key, vec![name]));
                }
                // The picked layer becomes current first: the current layer cannot be turned off,
                // so this makes it the one layer that stays on (its parents stay on with it).
                doc.set_current_layer(chosen);
                doc.set_layer_visible(chosen, true);
                let others: Vec<u64> = doc
                    .layers()
                    .iter()
                    .map(|layer| layer.id)
                    .filter(|id| *id != chosen)
                    .collect();
                for id in others {
                    doc.set_layer_visible(id, false);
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
pub struct DeleteLayer {
    /// The layer asked about once it has objects: its id, name and the objects on it and its
    /// sublayers.
    pending: Option<(u64, String, Vec<u64>)>,
}

impl Command for DeleteLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if let Some((id, name, objects)) = self.pending.take() {
            return match answer {
                Some(Answer::Option("Yes")) => {
                    // The objects and the layer go as one undo step (the command records it).
                    doc.remove(&objects);
                    doc.delete_layer(id);
                    let count = objects.len().to_string();
                    Step::Done(Some(Message::with(
                        "done.deletelayer_with_objects",
                        vec![name, count],
                    )))
                }
                _ => Step::Done(Some(Message::with("done.deletelayer_kept", vec![name]))),
            };
        }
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
                let objects: Vec<u64> = doc
                    .state()
                    .objects
                    .iter()
                    .filter(|o| tree.contains(&o.layer))
                    .map(|o| o.id)
                    .collect();
                if objects.is_empty() {
                    doc.delete_layer(id);
                    return Step::Done(Some(Message::with("done.deletelayer", vec![name])));
                }
                // Asked with No as the default: Enter keeps the layer and its objects.
                let count = objects.len().to_string();
                let prompt = Message::with("prompt.deletelayer.objects", vec![count, name.clone()]);
                self.pending = Some((id, name, objects));
                Step::Ask(Request {
                    prompt,
                    options: vec!["No", "Yes"],
                    ..Request::new("prompt.deletelayer.objects", Kind::Choice)
                })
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

/// What a layer switch does.
#[derive(Clone, Copy)]
enum Switch {
    Hide,
    Show,
    Lock,
    Unlock,
}

/// Asks for a layer and switches it, or says why it cannot be switched.
fn switch_layer(doc: &mut Document, answer: Option<Answer>, switch: Switch) -> Step {
    match answer {
        None => Step::Ask(Request::new("prompt.layer_switch.name", Kind::Path)),
        Some(Answer::Path(name)) => {
            let name = name.trim().to_owned();
            let Some(id) = layer_named(doc, &name) else {
                return Step::Failed(Message::with("error.no_layer", vec![name]));
            };
            let (refusal, done) = match switch {
                Switch::Hide => (doc.visibility_refusal(id, false), "done.hidelayer"),
                Switch::Show => (doc.visibility_refusal(id, true), "done.showlayer"),
                Switch::Lock => (doc.lock_refusal(id, true), "done.locklayer"),
                Switch::Unlock => (doc.lock_refusal(id, false), "done.unlocklayer"),
            };
            if let Some(key) = refusal {
                return Step::Failed(Message::with(key, vec![name]));
            }
            match switch {
                Switch::Hide => doc.set_layer_visible(id, false),
                Switch::Show => doc.set_layer_visible(id, true),
                Switch::Lock => doc.set_layer_locked(id, true),
                Switch::Unlock => doc.set_layer_locked(id, false),
            }
            Step::Done(Some(Message::with(done, vec![name])))
        }
        _ => unexpected(),
    }
}

/// `HideLayer`: hides a layer, or says why it cannot (the current layer cannot be hidden).
#[derive(Default)]
pub struct HideLayer;

impl Command for HideLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        switch_layer(doc, answer, Switch::Hide)
    }
}

/// `ShowLayer`: shows a layer, or says why it cannot (one under a hidden layer cannot be shown).
#[derive(Default)]
pub struct ShowLayer;

impl Command for ShowLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        switch_layer(doc, answer, Switch::Show)
    }
}

/// `LockLayer`: locks a layer, or says why it cannot (the current layer cannot be locked).
#[derive(Default)]
pub struct LockLayer;

impl Command for LockLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        switch_layer(doc, answer, Switch::Lock)
    }
}

/// `UnlockLayer`: unlocks a layer, or says why it cannot (one under a locked layer cannot).
#[derive(Default)]
pub struct UnlockLayer;

impl Command for UnlockLayer {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        switch_layer(doc, answer, Switch::Unlock)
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
        let default_layer = doc.layers()[0].id;
        let before = doc.state().clone();
        run(&mut doc, &["onelayeron", "walls"]);
        assert!(doc.state().layer_shown(walls));
        assert!(!doc.state().layer_shown(other));
        // The picked layer is made current, so the default layer can be turned off with the rest.
        assert_eq!(doc.current_layer(), walls);
        assert!(!doc.state().layer_shown(default_layer));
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
        run(&mut doc, &["deletelayer", "used", "No"]);
        assert!(
            doc.state().layer(used).is_some(),
            "No keeps the layer and its objects"
        );
        run(&mut doc, &["deletelayer", "used", "Yes"]);
        assert!(doc.state().layer(used).is_none(), "Yes deletes the layer");
        assert!(
            !doc.state().objects.iter().any(|o| o.id == line),
            "and its objects"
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
