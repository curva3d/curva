//! `DimSplit`: splits a linear dimension at a point between its ends into two that add up. A point
//! outside the dimension is refused with the reason, and asked again.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::NOT_DIMENSIONS;

/// The running command: the dimension picked, if any.
#[derive(Default)]
pub struct DimSplit {
    dimension: Option<u64>,
}

fn ask(request: Request, reason: Option<&'static str>) -> Step {
    Step::Ask(match reason {
        Some(key) => Request {
            prompt: Message::new(key),
            ..request
        },
        None => request,
    })
}

impl Command for DimSplit {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.dimension, answer) {
            (None, None) => ask(Request::new("prompt.dim_split.pick", Kind::Objects), None),
            (None, Some(Answer::Objects(ids))) if ids.len() == 1 => {
                self.dimension = Some(ids[0]);
                ask(Request::new("prompt.dim_split.point", Kind::Point), None)
            }
            (None, Some(Answer::Objects(_))) => ask(
                Request::new("prompt.dim_split.pick", Kind::Objects),
                Some("error.dim_chain.pick_one"),
            ),
            (Some(id), Some(Answer::Point(at))) => match doc.split_dimension(id, at) {
                Ok(_) => Step::Done(Some(Message::new("done.dim_split"))),
                Err(reason) if reason == NOT_DIMENSIONS => {
                    // The object picked is not a dimension: pick again instead of asking the point.
                    self.dimension = None;
                    ask(
                        Request::new("prompt.dim_split.pick", Kind::Objects),
                        Some(reason),
                    )
                }
                Err(reason) => ask(
                    Request::new("prompt.dim_split.point", Kind::Point),
                    Some(reason),
                ),
            },
            (Some(_), None) => ask(Request::new("prompt.dim_split.point", Kind::Point), None),
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DimSplit;
    use crate::{Answer, Command, Step};
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Dimension, DimensionKind};

    fn dimension(doc: &mut Document) -> u64 {
        doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [1000.0, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        }))
    }

    #[test]
    fn a_point_between_the_ends_splits_the_dimension() {
        let mut doc = Document::default();
        let id = dimension(&mut doc);
        let mut command = DimSplit::default();
        assert!(matches!(command.step(&mut doc, None), Step::Ask(_)));
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Objects(vec![id]))),
            Step::Ask(_)
        ));
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Point([400.0, 0.0, 0.0]))),
            Step::Done(_)
        ));
    }

    #[test]
    fn a_point_outside_the_dimension_is_refused_and_asked_again() {
        let mut doc = Document::default();
        let id = dimension(&mut doc);
        let mut command = DimSplit::default();
        command.step(&mut doc, None);
        command.step(&mut doc, Some(Answer::Objects(vec![id])));
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Point([1500.0, 0.0, 0.0]))),
            Step::Ask(_)
        ));
    }
}
