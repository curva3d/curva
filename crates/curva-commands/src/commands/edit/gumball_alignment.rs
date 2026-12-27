//! `GumballAlignment`: which frame the gumball's handles, box and typed values follow: the
//! construction plane (the default), an object's own frame, or the world. Enter keeps the one set.

use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{Document, GumballAlignment};

/// The running command.
#[derive(Default)]
pub struct Alignment;

fn ask(current: GumballAlignment) -> Step {
    Step::Ask(Request {
        prompt: Message::with("prompt.gumball_alignment", vec![current.word().to_owned()]),
        options: vec!["CPlane", "Object", "World"],
        allow_empty: true,
        ..Request::new("prompt.gumball_alignment", Kind::Choice)
    })
}

fn done(alignment: GumballAlignment) -> Step {
    Step::Done(Some(Message::with(
        "done.gumball_alignment",
        vec![alignment.word().to_owned()],
    )))
}

impl Command for Alignment {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let current = GumballAlignment::read(doc);
        match answer {
            None => ask(current),
            Some(Answer::Option(word)) => {
                let chosen = GumballAlignment::named(word).unwrap_or(current);
                chosen.remember(doc);
                done(chosen)
            }
            Some(Answer::Empty) => done(current),
            Some(_) => ask(current),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, GumballAlignment};

    #[test]
    fn a_chosen_alignment_is_remembered_and_enter_keeps_it() {
        let mut doc = Document::default();
        run(&mut doc, &["GumballAlignment", "World"]);
        assert_eq!(GumballAlignment::read(&doc), GumballAlignment::World);
        run(&mut doc, &["GumballAlignment", ""]);
        assert_eq!(GumballAlignment::read(&doc), GumballAlignment::World);
    }
}
