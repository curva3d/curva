//! The `CurtainPanel` command: pick a curtain wall, then click its bays one after another. Each
//! click gives the bay under it the choice on the command line: Glass, Solid or Nothing. Only Enter
//! or Escape ends it; a click the wall cannot place asks again. Every choice is kept on the wall, so a
//! changed count changes nothing stored; the engine gets only the choices the count still reaches
//! (see `curtain_walls::bay_overrides`).

use crate::commands::support::*;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_architecture::curtain_walls::{self, BayClass, CURTAIN_TYPE};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The three choices, as the command line words them, and the class each one gives.
const CHOICES: [(&str, &str); 3] = [
    ("Glass", "vision"),
    ("Solid", "spandrel"),
    ("Nothing", "empty"),
];

/// `CurtainPanel`: sets bays of a curtain wall to glass, solid or nothing.
#[derive(Default)]
pub struct CurtainPanel {
    wall: Option<u64>,
    class: Option<&'static str>,
}

impl Command for CurtainPanel {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(wall) = self.wall else {
            return match answer {
                Some(Answer::Objects(list)) => self.pick_wall(doc, &list),
                _ => Step::Ask(Request::new("prompt.curtainpanel.wall", Kind::Objects)),
            };
        };
        match answer {
            Some(Answer::Option(word)) => {
                self.class = CHOICES
                    .iter()
                    .find(|(name, _)| *name == word)
                    .map(|(_, class)| *class);
                self.ask_bay("prompt.curtainpanel.bay")
            }
            Some(Answer::Point(at)) => self.place(doc, wall, at),
            _ => Step::Done(Some(Message::new("done.curtainpanel"))),
        }
    }
}

impl CurtainPanel {
    /// The wall is the first chosen curtain wall.
    fn pick_wall(&mut self, doc: &mut Document, list: &[u64]) -> Step {
        let Some(&wall) = list.iter().find(|id| {
            doc.opo_object(**id)
                .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
        }) else {
            return Step::Failed(Message::new("error.curtainpanel.not_curtain"));
        };
        self.wall = Some(wall);
        self.class = Some("vision");
        self.ask_bay("prompt.curtainpanel.bay")
    }

    /// The bay prompt, with the three choices as the words the user may type.
    fn ask_bay(&self, prompt: &'static str) -> Step {
        Step::Ask(Request {
            options: CHOICES.iter().map(|(name, _)| *name).collect(),
            allow_empty: true,
            ..Request::new(prompt, Kind::Point)
        })
    }

    /// Gives the bay (and storey) under the click its class. A click the wall cannot place asks
    /// again, with "Click a bay of the wall"; the bays already set are kept.
    fn place(&mut self, doc: &mut Document, wall: u64, at: Point) -> Step {
        let Some(object) = doc.opo_object(wall) else {
            return Step::Done(Some(Message::new("done.curtainpanel")));
        };
        let points = object.inputs.get(PATH).cloned().unwrap_or_default();
        let unit = doc.state().unit.millimetres();
        let class = self.class.unwrap_or("vision");
        match curtain_walls::cell_at(&object.values, &points, unit, at) {
            Ok((bay, storey)) => {
                let change = BayClass {
                    bay,
                    storey,
                    class: class.to_owned(),
                };
                doc.edit_opo(wall, |o| {
                    curtain_walls::set_bay_classes(&mut o.values, &[change]);
                });
                self.ask_bay("prompt.curtainpanel.bay")
            }
            Err(_) => self.ask_bay("prompt.curtainpanel.off_wall"),
        }
    }
}
