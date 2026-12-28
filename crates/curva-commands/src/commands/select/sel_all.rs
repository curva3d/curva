//! `SelAll`: selects everything that can be selected.

use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct SelAll;

impl Command for SelAll {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let all = doc.selectable();
        doc.select(&all);
        Step::Done(Some(Message::with(
            "done.select",
            vec![all.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn select_all_and_invert_take_only_what_an_open_pane_shows() {
        let mut doc = Document::default();
        let shown = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let unshown = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.set_unshown([unshown].into_iter().collect());
        run(&mut doc, &["SelAll"]);
        assert_eq!(doc.selection(), vec![shown]);
        run(&mut doc, &["SelNone"]);
        run(&mut doc, &["Invert"]);
        assert_eq!(doc.selection(), vec![shown]);
    }
}
