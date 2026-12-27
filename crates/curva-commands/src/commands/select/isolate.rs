//! `Isolate`: hides everything except the chosen objects, locked ones too, as Rhino does, and
//! `Unisolate`: shows again exactly what the last `Isolate` hid.

use crate::commands::{ask_objects, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Isolate;

impl Command for Isolate {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return ask_objects("prompt.isolate.objects");
        };
        let hidden = doc.isolate(&chosen);
        Step::Done(Some(Message::with("done.hide", vec![hidden.to_string()])))
    }
}

/// `Unisolate`: shows what the last `Isolate` hid, and nothing else.
#[derive(Default)]
pub struct Unisolate;

impl Command for Unisolate {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let shown = doc.unisolate();
        Step::Done(Some(Message::with("done.show", vec![shown.to_string()])))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn everything_else_hides_and_unisolate_brings_back_exactly_that() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.select(&[a]);
        run(&mut doc, &["isolate"]);
        assert_eq!(doc.selectable(), [a]);
        run(&mut doc, &["unisolate"]);
        assert_eq!(doc.selectable(), [a, b]);
    }

    #[test]
    fn a_locked_object_is_hidden_by_isolate_and_comes_back_as_it_was() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let locked = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.lock(&[locked]);
        let already_hidden = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 1.0]).unwrap());
        doc.hide(&[already_hidden]);
        doc.select(&[a]);
        run(&mut doc, &["isolate"]);
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == locked)
                .unwrap()
                .hidden
        );
        run(&mut doc, &["unisolate"]);
        // Back as they were: the locked one is shown again but stays locked, and the object that
        // was hidden before Isolate stays hidden.
        let back = doc.state().objects.iter().find(|o| o.id == locked).unwrap();
        assert!(!back.hidden && back.locked);
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == already_hidden)
                .unwrap()
                .hidden
        );
    }
}
