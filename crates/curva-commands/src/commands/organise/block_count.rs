//! The `CountBlock` command.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// `CountBlock`: says how many copies (instances) a block has, and selects them all, so they can
/// be moved, hidden or exploded together.
#[derive(Default)]
pub struct CountBlock;

impl Command for CountBlock {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.count_block.name", Kind::Path)),
            Some(Answer::Path(text)) => {
                let name = text.trim().to_owned();
                let Some(definition) = doc.definition_named(&name).map(|d| d.id) else {
                    return Step::Failed(Message::with("error.no_block", vec![name]));
                };
                let copies = doc.instances_of(definition);
                doc.select(&copies);
                Step::Done(Some(Message::with(
                    "done.count_block",
                    vec![name, copies.len().to_string()],
                )))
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
    fn count_selects_every_copy_of_the_block() {
        let mut doc = Document::default();
        let stick = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[stick]);
        run(&mut doc, &["block", "0,0,0", "Stick"]);
        run(&mut doc, &["insert", "Stick", "5,0,0", "", ""]);
        run(&mut doc, &["insert", "Stick", "9,0,0", "", ""]);
        run(&mut doc, &["countblock", "Stick"]);
        assert_eq!(doc.selection().len(), 3, "the block and its two inserts");
    }
}
