//! `UseAsTemplate`: marks the sheet being worked on as a template, or unmarks it (spec
//! `layouts-and-views-panels.md` §5, step 4). It is one step, so one undo takes it back.

use crate::commands::unexpected;
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct UseAsTemplate;

impl Command for UseAsTemplate {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if answer.is_some() {
            return unexpected();
        }
        let Some(id) = doc.space() else {
            return Step::Failed(Message::new("error.sheet_only"));
        };
        let on = !doc.layout(id).is_some_and(|l| l.is_template());
        doc.set_template(id, on);
        let key = if on {
            "done.template_on"
        } else {
            "done.template_off"
        };
        Step::Done(Some(Message::new(key)))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::layouts::PAPER_SIZES;

    #[test]
    fn the_mark_goes_on_and_off_and_each_change_is_one_undo_step() {
        let mut doc = Document::default();
        let id = doc.add_layout("Plan".to_owned(), PAPER_SIZES[1], true);
        doc.set_space(Some(id));
        run(&mut doc, &["UseAsTemplate"]);
        assert!(doc.layout(id).unwrap().is_template());
        run(&mut doc, &["UseAsTemplate"]);
        assert!(!doc.layout(id).unwrap().is_template());
        assert!(doc.undo());
        assert!(doc.layout(id).unwrap().is_template());
    }

    #[test]
    fn it_needs_a_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["UseAsTemplate"]);
        assert!(doc.templates().is_empty());
    }
}
