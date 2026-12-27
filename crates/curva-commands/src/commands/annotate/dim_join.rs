//! `DimJoin`: joins two neighbouring linear dimensions into one whose value is their sum. Pick the
//! dimension at the start first, then the one after it. A refusal says why and asks again.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DimJoin;

fn pick(reason: Option<&'static str>) -> Step {
    let request = Request::new("prompt.dim_join.pick", Kind::Objects);
    Step::Ask(match reason {
        Some(key) => Request {
            prompt: Message::new(key),
            ..request
        },
        None => request,
    })
}

impl Command for DimJoin {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => pick(None),
            Some(Answer::Objects(ids)) if ids.len() != 2 => pick(Some("error.dim_chain.pick_two")),
            Some(Answer::Objects(ids)) => match doc.join_dimensions(ids[0], ids[1]) {
                Ok(_) => Step::Done(Some(Message::new("done.dim_join"))),
                Err(reason) => pick(Some(reason)),
            },
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DimJoin;
    use crate::{Answer, Command, Step};
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Dimension, DimensionKind};

    /// A horizontal dimension from `from` to `to` along x, its line 300 mm above the points.
    fn dimension(doc: &mut Document, from: f64, to: f64) -> u64 {
        doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [from, 0.0, 0.0],
            second: [to, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        }))
    }

    #[test]
    fn two_neighbouring_dimensions_join_and_a_pick_of_one_asks_again() {
        let mut doc = Document::default();
        let (a, b) = (
            dimension(&mut doc, 0.0, 1000.0),
            dimension(&mut doc, 1000.0, 2000.0),
        );
        let mut command = DimJoin;
        assert!(matches!(command.step(&mut doc, None), Step::Ask(_)));
        // One object picked is not a pair: the command asks again.
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Objects(vec![a]))),
            Step::Ask(_)
        ));
        let mut command = DimJoin;
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Objects(vec![a, b]))),
            Step::Done(_)
        ));
    }

    #[test]
    fn dimensions_that_do_not_meet_are_refused_and_asked_again() {
        let mut doc = Document::default();
        let a = dimension(&mut doc, 0.0, 1000.0);
        let far = dimension(&mut doc, 5000.0, 6000.0);
        let mut command = DimJoin;
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Objects(vec![a, far]))),
            Step::Ask(_)
        ));
    }
}
