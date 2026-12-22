//! `OpeningElevation` (spec `docs/specs/visualarq-documentation.md` §2): the 2D elevation of each
//! selected door or window, tagged. Pick the openings (anything else in the selection is left
//! out), then a start point and an end point: the elevations stand in a row from the start point
//! towards the end point, each one's width along the row and its height up, with a gap between.
//!
//! Each elevation is a closed polyline on the model's plan with its size as the tag, kept as user
//! text under [`TAG_KEY`]; the tag text shows once the Tag command lands. The size comes from the
//! opening's own values, or from its type's size when it has none.

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_architecture::doors::{DOOR_TYPE, is_opening};
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const OBJECTS: &str = "prompt.openingelevation.objects";
const START: &str = "prompt.openingelevation.start";
const END: &str = "prompt.openingelevation.end";
const NONE: &str = "error.openingelevation.none";

/// The user text each elevation's tag is kept under.
pub(crate) const TAG_KEY: &str = ".curva.va.opening.tag";

/// The gap between two elevations in the row, in millimetres.
const GAP_MM: f64 = 500.0;

/// A door's size when it has no values of its own, in millimetres: width then height.
const DOOR_SIZE_MM: [f64; 2] = [900.0, 2100.0];

/// A window's size when it has no values of its own, in millimetres: width then height.
const WINDOW_SIZE_MM: [f64; 2] = [1200.0, 1350.0];

/// The running command.
#[derive(Default)]
pub struct OpeningElevation {
    /// The openings picked, in the order they were picked.
    openings: Vec<u64>,
    /// Where the row starts, once picked.
    start: Option<Point>,
}

/// The openings among `ids`, in the same order.
fn openings_in(doc: &Document, ids: &[u64]) -> Vec<u64> {
    ids.iter()
        .copied()
        .filter(|id| doc.opo_object(*id).is_some_and(|o| is_opening(&o.opo_type)))
        .collect()
}

/// The opening's width and height, in millimetres.
fn size_mm(opening: &OpoObject) -> (f64, f64) {
    let [width, height] = if opening.opo_type == DOOR_TYPE {
        DOOR_SIZE_MM
    } else {
        WINDOW_SIZE_MM
    };
    // Stored in metres.
    let value = |key: &str| {
        opening
            .values
            .get(key)
            .and_then(|v| v.as_f64())
            .map(|m| m * 1000.0)
    };
    (
        value("nominal_width").unwrap_or(width),
        value("nominal_height").unwrap_or(height),
    )
}

/// `p` moved by `v`.
fn moved(p: Point, v: [f64; 3]) -> Point {
    [p[0] + v[0], p[1] + v[1], p[2] + v[2]]
}

impl OpeningElevation {
    fn ask(&self) -> Step {
        if self.openings.is_empty() {
            return ask_objects(OBJECTS);
        }
        match self.start {
            None => Step::Ask(Request::new(START, Kind::Point)),
            Some(start) => Step::Ask(Request {
                from: Some(start),
                ..Request::new(END, Kind::Point)
            }),
        }
    }

    /// Each opening's elevation in the row from `start` towards `end`, with its tag. The row runs
    /// along the plan towards `end`; with no direction, along +x.
    fn elevations(&self, doc: &Document, start: Point, end: Point) -> Vec<(Curve, String)> {
        let per_mm = 1.0 / doc.state().unit.millimetres();
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let (ux, uy) = if length > 1e-9 {
            (dx / length, dy / length)
        } else {
            (1.0, 0.0)
        };
        let mut out = Vec::new();
        let mut offset = 0.0;
        for &id in &self.openings {
            let Some(opening) = doc.opo_object(id) else {
                continue;
            };
            let (width_mm, height_mm) = size_mm(opening);
            let (width, height) = (width_mm * per_mm, height_mm * per_mm);
            let origin = moved(start, [ux * offset, uy * offset, 0.0]);
            let along = moved([0.0; 3], [ux * width, uy * width, 0.0]);
            let up = [0.0, 0.0, height];
            let corners = vec![
                origin,
                moved(origin, along),
                moved(moved(origin, along), up),
                moved(origin, up),
            ];
            if let Ok(curve) = Curve::polyline(corners, true) {
                let kind = if opening.opo_type == DOOR_TYPE {
                    "Door"
                } else {
                    "Window"
                };
                let tag = format!("{kind} {width_mm:.0} x {height_mm:.0}");
                out.push((curve, tag));
            }
            offset += width + GAP_MM * per_mm;
        }
        out
    }

    fn finish(&self, doc: &mut Document, start: Point, end: Point) -> Step {
        let made = self.elevations(doc, start, end);
        let count = made.len();
        for (curve, tag) in made {
            let id = doc.add(curve);
            doc.set_user_text(&[id], TAG_KEY, tag.as_str());
        }
        Step::Done(Some(Message::with(
            "done.openingelevation",
            vec![count.to_string()],
        )))
    }
}

impl Command for OpeningElevation {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => {
                self.openings = openings_in(doc, doc.selection().as_slice());
                self.ask()
            }
            Some(Answer::Objects(list)) if self.openings.is_empty() => {
                self.openings = openings_in(doc, &list);
                if self.openings.is_empty() {
                    Step::Ask(Request::new(NONE, Kind::Objects))
                } else {
                    self.ask()
                }
            }
            Some(Answer::Point(at)) if !self.openings.is_empty() => match self.start {
                None => {
                    self.start = Some(at);
                    self.ask()
                }
                Some(start) => self.finish(doc, start, at),
            },
            Some(_) => unexpected(),
        }
    }

    /// The elevations at the pointer: at the start point once there is one, otherwise standing on
    /// the pointer with the row running along +x.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        let (start, end) = match self.start {
            Some(start) => (start, at),
            None => (at, moved(at, [1.0, 0.0, 0.0])),
        };
        self.elevations(doc, start, end)
            .into_iter()
            .map(|(curve, _)| curve)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{OpeningElevation, TAG_KEY};
    use crate::commands::run;
    use crate::{Answer, Command, Live, Step};
    use curva_document::Document;
    use curva_kernel::Curve;

    /// A document with a wall along x, 5000 long, and a door in it.
    fn with_door() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["door", "2000,300"]);
        doc
    }

    fn tags(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| o.user_text.get(TAG_KEY).cloned())
            .collect()
    }

    #[test]
    fn a_door_gets_an_elevation_tagged_with_its_size() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let mut command = OpeningElevation::default();
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Objects(vec![door]))),
            Step::Ask(_)
        ));
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Point([0.0, -2000.0, 0.0]))),
            Step::Ask(_)
        ));
        let done = command.step(&mut doc, Some(Answer::Point([3000.0, -2000.0, 0.0])));
        assert!(matches!(done, Step::Done(_)));
        assert_eq!(tags(&doc), vec!["Door 900 x 2100".to_owned()]);
    }

    #[test]
    fn a_wall_is_no_opening_and_nothing_is_drawn() {
        let mut doc = with_door();
        let wall = doc.state().objects.first().unwrap().id;
        let mut command = OpeningElevation::default();
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Objects(vec![wall]))),
            Step::Ask(_)
        ));
        assert!(command.openings.is_empty());
        assert!(tags(&doc).is_empty());
    }

    #[test]
    fn each_opening_in_the_selection_gets_its_own_elevation() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let command = OpeningElevation {
            openings: vec![door, door],
            start: Some([0.0, 0.0, 0.0]),
        };
        let made = command.elevations(&doc, [0.0; 3], [1.0, 0.0, 0.0]);
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|(_, tag)| tag == "Door 900 x 2100"));
    }

    #[test]
    fn the_preview_draws_without_changing_the_model() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let command = OpeningElevation {
            openings: vec![door],
            start: None,
        };
        let shown: Vec<Curve> = command.preview(
            &doc,
            &Live {
                cursor: Some([500.0, 500.0, 0.0]),
                number: None,
            },
        );
        assert_eq!(shown.len(), 1);
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the preview changed the model"
        );
    }
}
