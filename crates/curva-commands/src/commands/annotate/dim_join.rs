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
