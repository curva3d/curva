//! `Level`: adds a floor by typing its name and then its elevation. Enter at the elevation takes the
//! height a new level is offered: a storey above the top level, or zero for the first. It makes the
//! same level the Levels panel makes, through the same document call, so the two cannot differ.

use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// `Level`: the name, then the elevation.
#[derive(Default)]
pub struct Level {
    name: Option<String>,
}

impl Command for Level {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(name) = self.name.clone() else {
            let Some(Answer::Path(typed)) = answer else {
                return Step::Ask(Request::new("prompt.level.name", Kind::Path));
            };
            if typed.trim().is_empty() {
                return Step::Failed(Message::new("error.level.name"));
            }
            self.name = Some(typed.trim().to_owned());
            return Step::Ask(Request::new("prompt.level.elevation", Kind::Number));
        };
        let elevation = match answer {
            Some(Answer::Number(typed)) => typed,
            Some(Answer::Empty) | None => doc.state().levels.offered_elevation(doc.state().unit),
            Some(_) => return Step::Failed(Message::new("error.level.elevation")),
        };
        match doc.add_level(&name, elevation) {
            Some(_) => Step::Done(Some(Message::with("done.level", vec![name]))),
            None => Step::Failed(Message::with("error.level.name", vec![name])),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn typed_name_then_enter_makes_a_storey_above_the_top_level() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        assert_eq!(
            doc.state().levels.named("Ground").map(|l| l.elevation),
            Some(0.0)
        );
        run(&mut doc, &["level", "First", ""]);
        // The default is a storey (3000 mm) above the top level.
        assert_eq!(
            doc.state().levels.named("First").map(|l| l.elevation),
            Some(3000.0)
        );
    }

    #[test]
    fn a_typed_elevation_is_used_as_it_is_typed() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        run(&mut doc, &["level", "Roof", "6200"]);
        assert_eq!(
            doc.state().levels.named("Roof").map(|l| l.elevation),
            Some(6200.0)
        );
    }
}
