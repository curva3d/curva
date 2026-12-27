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
            (None, Some(Answer::Objects(ids)))
                if ids.len() == 1 && doc.is_linear_dimension(ids[0]) =>
            {
                self.dimension = Some(ids[0]);
                ask(Request::new("prompt.dim_split.point", Kind::Point), None)
            }
            // Not a dimension: refused at the pick, before a point is asked for.
            (None, Some(Answer::Objects(ids))) if ids.len() == 1 => ask(
                Request::new("prompt.dim_split.pick", Kind::Objects),
                Some(NOT_DIMENSIONS),
            ),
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
