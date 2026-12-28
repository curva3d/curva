//! `ViewFromViewpoint`: makes a saved view from one of the model's viewpoints, given by its number in
//! the list (from one, as the list counts them). The view keeps the viewpoint's camera, cut or level.
//! One undo step; several views can be made from one viewpoint.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct ViewFromViewpoint;

impl Command for ViewFromViewpoint {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.viewfromviewpoint.index", Kind::Number)),
            Some(Answer::Number(number)) => {
                let viewpoints = doc.viewpoints();
                let chosen = if number.fract() == 0.0 && number >= 1.0 {
                    viewpoints.get(number as usize - 1)
                } else {
                    None
                };
                let Some(viewpoint) = chosen else {
                    return Step::Failed(Message::with(
                        "error.no_viewpoint",
                        vec![number.to_string()],
                    ));
                };
                let id = doc.view_from_viewpoint(viewpoint);
                let name = doc
                    .view_by_id(id)
                    .map(|view| view.name.clone())
                    .unwrap_or_default();
                Step::Done(Some(Message::with("done.viewfromviewpoint", vec![name])))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_view_is_made_from_the_numbered_viewpoint_with_its_level() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        run(&mut doc, &["ViewFromViewpoint", "1"]);
        assert_eq!(doc.views().len(), 1);
        let view = &doc.views()[0];
        assert_eq!(view.kind, "Top");
        assert_eq!(view.level, Some(ground));
        assert!(doc.undo());
        assert!(doc.views().is_empty());
    }

    #[test]
    fn two_views_made_from_one_viewpoint_share_it() {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0).unwrap();
        run(&mut doc, &["ViewFromViewpoint", "1"]);
        run(&mut doc, &["ViewFromViewpoint", "1"]);
        assert_eq!(doc.views().len(), 2);
        assert_eq!(doc.views()[0].level, doc.views()[1].level);
        assert_eq!(doc.views()[0].target, doc.views()[1].target);
    }

    #[test]
    fn a_number_with_no_viewpoint_makes_no_view() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["ViewFromViewpoint", "3"]);
        assert!(doc.views().is_empty());
        assert!(processor.log().last().unwrap().contains('3'));
    }
}
