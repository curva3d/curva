//! The `MatchProperties` command.

use crate::commands::ask_objects;
use crate::commands::support::*;
use crate::{Answer, Command, Message, Step};
use curva_architecture::doors::{DOOR_TYPE, DoorSize, FIT_WIDTH_MM};
use curva_document::Document;
use curva_document::opo::PATH;

/// `MatchProperties`: copies layer, colour, print width, linetype and name from one object to
/// others: the objects to change, then the one to match.
#[derive(Default)]
pub struct MatchProperties {
    targets: Vec<u64>,
}

impl Command for MatchProperties {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.targets.is_empty() {
            self.targets = chosen(doc, &answer);
            if self.targets.is_empty() {
                return ask_objects("prompt.matchproperties.targets");
            }
            return ask_objects("prompt.matchproperties.source");
        }
        match answer {
            Some(Answer::Objects(list)) if !list.is_empty() => {
                let source = list[0];
                let (fitting, refused) = fitting_targets(doc, source, &self.targets);
                let count = doc.match_properties(source, &fitting);
                let message = if refused == 0 {
                    Message::with("done.matchproperties", vec![count.to_string()])
                } else {
                    Message::with(
                        "done.matchproperties.refused",
                        vec![count.to_string(), refused.to_string()],
                    )
                };
                Step::Done(Some(message))
            }
            _ => ask_objects("prompt.matchproperties.source"),
        }
    }
}

/// The targets that the source's settings can go to, and how many were refused. A door takes the
/// source door's width only where it still fits its wall; one that would not fit keeps its own
/// settings and is refused with a word. Other objects are never refused here.
fn fitting_targets(doc: &Document, source: u64, targets: &[u64]) -> (Vec<u64>, usize) {
    let Some(from) = doc.opo_object(source) else {
        return (targets.to_vec(), 0);
    };
    if from.opo_type != DOOR_TYPE {
        return (targets.to_vec(), 0);
    }
    let unit = doc.state().unit.millimetres();
    let width = DoorSize::of(&from.opo_type, &from.values)
        .width
        .unwrap_or(FIT_WIDTH_MM);
    let half = width / unit / 2.0;
    let mut fitting = Vec::new();
    let mut refused = 0;
    for &target in targets {
        let fits = match doc.opo_object(target) {
            Some(item) if item.opo_type == DOOR_TYPE => match &item.host {
                Some(host) => {
                    let length = doc
                        .opo_object(host.wall)
                        .and_then(|wall| wall.inputs.get(PATH))
                        .map_or(0.0, |path| path_length(path));
                    host.distance - half >= -1e-6 && host.distance + half <= length + 1e-6
                }
                None => true,
            },
            _ => true,
        };
        if fits {
            fitting.push(target);
        } else {
            refused += 1;
        }
    }
    (fitting, refused)
}

/// The length of a path in plan.
fn path_length(path: &[[f64; 3]]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::{Host, OpoObject};

    /// A wall 800 mm long, and one 6 m long, each with a door at 400 mm and at 3 m.
    fn doors_on_two_walls() -> (Document, u64, u64, u64, u64) {
        let mut doc = Document::default();
        let short = doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]]),
        );
        let long = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 1000.0, 0.0], [6000.0, 1000.0, 0.0]]),
        );
        let hosted = |wall: u64, distance: f64| {
            let mut door = OpoObject::new(DOOR_TYPE);
            door.host = Some(Host::new(wall, distance));
            door
        };
        let narrow_door = doc.add_opo(hosted(short, 400.0));
        let long_door = doc.add_opo(hosted(long, 3000.0));
        let source = doc.add_opo(OpoObject::new(DOOR_TYPE));
        (doc, source, narrow_door, long_door, short)
    }

    #[test]
    fn a_door_that_would_not_fit_its_wall_is_refused_and_the_others_change() {
        let (doc, source, narrow_door, long_door, _) = doors_on_two_walls();
        let (fitting, refused) = fitting_targets(&doc, source, &[narrow_door, long_door]);
        assert_eq!(refused, 1, "the door on the short wall is refused");
        assert_eq!(fitting, vec![long_door]);
    }

    #[test]
    fn walls_and_other_objects_are_never_refused() {
        let (doc, _, _, _, short) = doors_on_two_walls();
        let (fitting, refused) = fitting_targets(&doc, short, &[short]);
        assert_eq!((fitting.len(), refused), (1, 0));
    }
}
