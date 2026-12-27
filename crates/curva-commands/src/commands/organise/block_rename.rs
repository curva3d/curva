//! The `RenameBlock` command.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// `RenameBlock`: renames a block definition: the name it has, then the new one. A name another
/// block has is refused; the instances keep the definition they use.
#[derive(Default)]
pub struct RenameBlock {
    definition: Option<u64>,
}

impl Command for RenameBlock {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.rename_block.name", Kind::Path)),
            Some(Answer::Path(text)) if self.definition.is_none() => {
                let name = text.trim().to_owned();
                match doc.definition_named(&name).map(|d| d.id) {
                    Some(id) => {
                        self.definition = Some(id);
                        Step::Ask(Request::new("prompt.rename_block.new", Kind::Path))
                    }
                    None => Step::Failed(Message::with("error.no_block", vec![name])),
                }
            }
            Some(Answer::Path(text)) => {
                let Some(definition) = self.definition else {
                    return unexpected();
                };
                let new = text.trim().to_owned();
                if new.is_empty() {
                    return Step::Ask(Request::new("prompt.rename_block.new", Kind::Path));
                }
                if doc
                    .definition_named(&new)
                    .is_some_and(|other| other.id != definition)
                {
                    return Step::Failed(Message::with("error.block_name_taken", vec![new]));
                }
                let old = doc
                    .definitions()
                    .iter()
                    .find(|d| d.id == definition)
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                doc.rename_definition(definition, new.clone());
                Step::Done(Some(Message::with("done.rename_block", vec![old, new])))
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
    fn rename_changes_the_name_and_refuses_a_taken_one() {
        let mut doc = Document::default();
        let stick = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[stick]);
        run(&mut doc, &["block", "0,0,0", "Chair"]);
        let ring = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[ring]);
        run(&mut doc, &["block", "0,0,0", "Lamp"]);
        run(&mut doc, &["renameblock", "Chair", "Seat"]);
        assert!(doc.definition_named("Seat").is_some());
        assert!(doc.definition_named("Chair").is_none());
        run(&mut doc, &["renameblock", "Seat", "Lamp"]);
        assert!(
            doc.definition_named("Seat").is_some(),
            "a name another block has is refused"
        );
    }
}
