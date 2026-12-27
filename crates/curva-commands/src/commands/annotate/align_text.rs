//! `AlignText`: lines up the left edges, bottoms or tops of picked texts on one plane, as one undo
//! step. The edge is chosen on the command line: `Left` (the default), `Top` or `Bottom`.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::TextEdge;

const LEFT: &str = "Left";
const TOP: &str = "Top";
const BOTTOM: &str = "Bottom";

/// The running command.
pub struct AlignText {
    edge: TextEdge,
}

impl Default for AlignText {
    fn default() -> Self {
        Self {
            edge: TextEdge::Left,
        }
    }
}

impl AlignText {
    fn ask(&self) -> Step {
        Step::Ask(Request {
            options: vec![LEFT, TOP, BOTTOM],
            ..Request::new("prompt.align_text.pick", Kind::Objects)
        })
    }
}

impl Command for AlignText {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(),
            Some(Answer::Option(LEFT)) => {
                self.edge = TextEdge::Left;
                self.ask()
            }
            Some(Answer::Option(TOP)) => {
                self.edge = TextEdge::Top;
                self.ask()
            }
            Some(Answer::Option(BOTTOM)) => {
                self.edge = TextEdge::Bottom;
                self.ask()
            }
            Some(Answer::Objects(ids)) => {
                let moved = doc.align_texts(&ids, self.edge);
                Step::Done(Some(Message::with(
                    "done.align_text",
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
    use curva_document::annotation::{Annotation, Text, TextAlign};

    fn note(origin: [f64; 3]) -> Annotation {
        Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: "Note".to_owned(),
            origin,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 5.0,
            font: None,
            align: TextAlign::Left,
            style: 0,
        })
    }

    #[test]
    fn align_text_lines_up_the_left_edges_of_picked_texts() {
        let mut doc = Document::default();
        let a = doc.add_annotation(note([10.0, 0.0, 0.0]));
        let b = doc.add_annotation(note([40.0, 30.0, 0.0]));
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["aligntext", "", ""]);
        assert_eq!(
            processor.log().last().map(String::as_str),
            Some("Aligned 1 text(s).")
        );
    }
}
