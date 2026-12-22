//! The `CurtainPanel` command: pick a curtain wall, then click its bays one after another. Each
//! click gives the bay the choice on the command line: Glass, Solid or Nothing. Enter ends it.
//! Choices that the wall's count no longer reaches are dropped when the command starts, and are
//! reported. Only the settings that say where the bays are can be picked (see `cell_at`).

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
    dropped: usize,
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
                self.ask_bay()
            }
            Some(Answer::Point(at)) => self.place(doc, wall, at),
            _ => Step::Done(Some(self.report())),
        }
    }
}

impl CurtainPanel {
    /// The wall is the first chosen curtain wall. Its choices that its count no longer reaches
    /// are dropped now, so a change of count is in the same undo step as the clicks after it.
    fn pick_wall(&mut self, doc: &mut Document, list: &[u64]) -> Step {
        let Some(&wall) = list.iter().find(|id| {
            doc.opo_object(**id)
                .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
        }) else {
            return Step::Failed(Message::new("error.curtainpanel.not_curtain"));
        };
        self.wall = Some(wall);
        self.class = Some("vision");
        let Some(object) = doc.opo_object(wall) else {
            return Step::Failed(Message::new("error.curtainpanel.not_curtain"));
        };
        let points = object.inputs.get(PATH).cloned().unwrap_or_default();
        let (bays, storeys) = curtain_walls::bay_counts(&object.values, &points);
        if bays.is_some() || storeys.is_some() {
            doc.edit_opo(wall, |o| {
                let dropped = curtain_walls::drop_missing_bays(
                    &mut o.values,
                    bays.unwrap_or(u32::MAX),
                    storeys.unwrap_or(u32::MAX),
                );
                self.dropped = dropped.len();
            });
        }
        self.ask_bay()
    }

    fn ask_bay(&self) -> Step {
        Step::Ask(Request {
            options: CHOICES.iter().map(|(name, _)| *name).collect(),
            allow_empty: true,
            ..Request::new("prompt.curtainpanel.bay", Kind::Point)
        })
    }

    /// Gives the bay (or storey) under the click its class. A click the settings cannot place
    /// ends the command with the reason, and the bays already set are kept.
    fn place(&mut self, doc: &mut Document, wall: u64, at: Point) -> Step {
        let Some(object) = doc.opo_object(wall) else {
            return Step::Done(Some(self.report()));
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
                self.ask_bay()
            }
            Err(reason) => Step::Done(Some(Message::with("error.curtainpanel.bay", vec![reason]))),
        }
    }

    fn report(&self) -> Message {
        if self.dropped > 0 {
            Message::with("done.curtainpanel.dropped", vec![self.dropped.to_string()])
        } else {
            Message::new("done.curtainpanel")
        }
    }
}
