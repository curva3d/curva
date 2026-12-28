//! `TextHome`: puts a dimension's text back where it is measured, after it was moved.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct TextHome;

impl Command for TextHome {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.text_home.pick", Kind::Objects)),
            Some(Answer::Objects(ids)) => {
                let moved = doc.set_text_offset(&ids, None);
                Step::Done(Some(Message::with(
                    "done.text_home",
                    vec![moved.to_string()],
                )))
            }
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Dimension, DimensionKind};

    #[test]
    fn text_home_puts_a_moved_dimension_text_back() {
        let mut doc = Document::default();
        let id = doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [1000.0, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: Some([0.0, 500.0]),
        }));
        doc.select(&[id]);
        let processor = run(&mut doc, &["texthome", ""]);
        assert_eq!(
            processor.log().last().map(String::as_str),
            Some("Moved 1 text(s) back.")
        );
        let offset = match &doc.state().objects[0].shape {
            curva_document::Shape::Annotation(Annotation::Dimension(d)) => d.text_offset,
            _ => Some([9.0, 9.0]),
        };
        assert_eq!(offset, None);
    }
}
