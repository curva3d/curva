//! `NewSection`: makes a section view from a section line. The answer is the section line, picked
//! in the drawing or one already in the model; then the name, or Enter for the line's reference
//! (`Section A`). The view's cut is the line's own cut, so a section made here is the same kind of
//! section as the line's view. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct NewSection {
    /// The section line chosen, once it is.
    line: Option<u64>,
}

impl Command for NewSection {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.line, answer) {
            (None, None) => Step::Ask(Request::new("prompt.newsection.line", Kind::Objects)),
            (None, Some(Answer::Objects(ids))) => {
                let &[id] = ids.as_slice() else {
                    return Step::Failed(Message::new("error.newsection.line"));
                };
                if doc.section_line_settings(id).is_none() {
                    return Step::Failed(Message::new("error.newsection.line"));
                }
                if doc.section_cut_of_line(id).is_none() {
                    return Step::Failed(Message::new("error.newsection.cut"));
                }
                self.line = Some(id);
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.newsection.name", Kind::Path)
                })
            }
            (Some(line), Some(Answer::Path(name))) => make(doc, line, name.trim()),
            (Some(line), Some(Answer::Empty)) => make(doc, line, ""),
            _ => unexpected(),
        }
    }
}

/// Makes the section view of `line`, named `typed`, or the line's reference when `typed` is empty.
/// A name in use is refused, as NewView refuses it.
fn make(doc: &mut Document, line: u64, typed: &str) -> Step {
    let name = if typed.is_empty() {
        let reference = doc
            .section_line_settings(line)
            .map(|settings| settings.reference)
            .unwrap_or_default();
        format!("Section {reference}")
    } else {
        typed.to_owned()
    };
    if doc.saved_view(&name).is_some() {
        return Step::Failed(Message::with("error.view_name_taken", vec![name]));
    }
    match doc.add_section_view(line, &name) {
        Some(_) => Step::Done(Some(Message::with("done.newsection", vec![name]))),
        None => Step::Failed(Message::new("error.newsection.cut")),
    }
}

#[cfg(test)]
mod tests {
    use super::NewSection;
    use crate::{Answer, Command};
    use curva_document::Document;
    use curva_document::section_view::KIND;

    #[test]
    fn a_section_line_makes_a_section_view_with_its_cut_and_undo_removes_it() {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 10000.0, "A")
            .unwrap();
        let mut command = NewSection::default();
        command.step(&mut doc, None);
        command.step(&mut doc, Some(Answer::Objects(vec![line])));
        command.step(&mut doc, Some(Answer::Empty));
        let view = doc.saved_view("Section A").expect("the section view");
        assert_eq!(view.kind, KIND);
        let cut = view.section_cut.clone().expect("its cut");
        assert_eq!(cut.line, line);
        assert_eq!(cut.depth, 10000.0);
        assert!(doc.undo(), "the view is one undo step");
        assert!(doc.saved_view("Section A").is_none());
    }

    #[test]
    fn an_object_that_is_no_section_line_is_refused() {
        let mut doc = Document::default();
        let plain = doc.add(
            curva_kernel::Curve::polyline(vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]], false).unwrap(),
        );
        let mut command = NewSection::default();
        command.step(&mut doc, None);
        let step = command.step(&mut doc, Some(Answer::Objects(vec![plain])));
        assert!(matches!(step, crate::Step::Failed(_)));
        assert!(doc.views().is_empty());
    }
}
