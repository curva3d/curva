//! `OpeningElevation` (spec `docs/specs/visualarq-documentation.md` §2): the 2D elevation of each
//! selected door or window, tagged. Pick the openings (anything else in the selection is left
//! out), then a start point and an end point: the elevations stand in a row from the start point
//! towards the end point, each one's width along the row and its height up, with a gap between.
//!
//! Each opening is drawn from the front, by the kernel's hidden-line projection of its built
//! solids at their real size: its frame, leaf or sashes, glass and swing show. An opening with no
//! built solids gets a plain rectangle of its size instead. Identical openings (same type and size)
//! share one drawing, whose text says how many. Each drawing is dimensioned (width, height, and the
//! sill height above the floor when it has one) and labelled with its tag, and each opening's tag is
//! written in plan at its place. The drawings are kept in the model and follow their openings (see
//! `curva_document::opening_drawing`).

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_architecture::doors::{DOOR_TYPE, is_opening};
use curva_document::Document;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::opening_drawing::{self, GAP_MM, Member, OpeningDrawing};
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const OBJECTS: &str = "prompt.openingelevation.objects";
const START: &str = "prompt.openingelevation.start";
const END: &str = "prompt.openingelevation.end";
const NONE: &str = "error.openingelevation.none";

/// The user text each elevation's tag is kept under.
pub(crate) const TAG_KEY: &str = opening_drawing::TAG_KEY;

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

/// One drawing to make: the openings it stands for, and where it stands in the row.
struct Elevation {
    members: Vec<Member>,
    kind: &'static str,
    opo_type: String,
    width: f64,
    height: f64,
    origin: Point,
    along: [f64; 2],
}

/// The kind of an opening, as its tag names it.
fn kind_of(opening: &OpoObject) -> &'static str {
    opening_drawing::kind_of_type(&opening.opo_type)
}

/// The tag an opening's elevation and its plan label carry: its type and its size.
fn tag_of(opening: &OpoObject) -> String {
    let (width_mm, height_mm) = size_mm(opening);
    format!("{} {width_mm:.0} x {height_mm:.0}", kind_of(opening))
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

    /// Each drawing in the row from `start` towards `end`. The row runs along the plan towards
    /// `end`; with no direction, along +x. An identical opening (same type and size) joins the
    /// drawing already made and takes no row space.
    fn elevations(&self, doc: &Document, start: Point, end: Point) -> Vec<Elevation> {
        let per_mm = 1.0 / doc.state().unit.millimetres();
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let (ux, uy) = if length > 1e-9 {
            (dx / length, dy / length)
        } else {
            (1.0, 0.0)
        };
        let mut out: Vec<Elevation> = Vec::new();
        let mut offset = 0.0;
        for &id in &self.openings {
            let Some(opening) = doc.opo_object(id) else {
                continue;
            };
            let (width_mm, height_mm) = size_mm(opening);
            let (width, height) = (width_mm * per_mm, height_mm * per_mm);
            let member = Member {
                opening: id,
                kind: kind_of(opening).to_owned(),
                opo_type: opening.opo_type.clone(),
                width,
                height,
            };
            if let Some(drawing) = out.iter_mut().find(|d| {
                d.opo_type == member.opo_type
                    && (d.width - width).abs() < 1e-9
                    && (d.height - height).abs() < 1e-9
            }) {
                drawing.members.push(member);
                continue;
            }
            let origin = moved(start, [ux * offset, uy * offset, 0.0]);
            out.push(Elevation {
                members: vec![member],
                kind: kind_of(opening),
                opo_type: opening.opo_type.clone(),
                width,
                height,
                origin,
                along: [ux, uy],
            });
            offset += width + GAP_MM * per_mm;
        }
        out
    }

    fn finish(&self, doc: &mut Document, start: Point, end: Point) -> Step {
        let made = self.elevations(doc, start, end);
        let openings: usize = made.iter().map(|d| d.members.len()).sum();
        let text_height = super::text::usual_height(doc);
        let style = doc.current_annotation_style();
        for drawing in made {
            doc.place_opening_drawing(OpeningDrawing {
                members: drawing.members,
                origin: drawing.origin,
                along: drawing.along,
                kind: drawing.kind.to_owned(),
                opo_type: drawing.opo_type,
                width: drawing.width,
                height: drawing.height,
                style,
                text_height,
                curves: Vec::new(),
                annotations: Vec::new(),
            });
        }
        // Each opening's tag is written in plan at its place, once.
        let plan: Vec<(u64, String, Point, &'static str)> = self
            .openings
            .iter()
            .filter_map(|&id| {
                let opening = doc.opo_object(id)?;
                let at = opening.placement[3];
                Some((id, tag_of(opening), [at[0], at[1], at[2]], kind_of(opening)))
            })
            .collect();
        for (id, tag, at, kind) in plan {
            doc.set_user_text(&[id], TAG_KEY, tag.as_str());
            let label = doc.add_annotation(Annotation::Text(Text {
                content: tag,
                origin: at,
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: text_height,
                font: None,
                align: TextAlign::Left,
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
                style,
            }));
            // The label is recorded, so it follows the opening's size.
            doc.set_user_text(
                &[id],
                opening_drawing::PLAN_KEY,
                &format!("{label}\t{kind}"),
            );
        }
        Step::Done(Some(Message::with(
            "done.openingelevation",
            vec![openings.to_string()],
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
            .flat_map(|d| {
                let first = d.members.first().map_or(0, |m| m.opening);
                opening_drawing::drawing_curves(doc, first, d.origin, d.along, d.width, d.height)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{OpeningElevation, TAG_KEY};
    use crate::commands::run;
    use crate::{Answer, Command, Live, Step};
    use curva_document::Document;
    use curva_document::opening_drawing::drawing_curves;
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

    /// Picks the openings and the row, as the command does.
    fn elevate(doc: &mut Document, openings: Vec<u64>) {
        let mut command = OpeningElevation::default();
        assert!(matches!(
            command.step(doc, Some(Answer::Objects(openings))),
            Step::Ask(_)
        ));
        assert!(matches!(
            command.step(doc, Some(Answer::Point([0.0, -2000.0, 0.0]))),
            Step::Ask(_)
        ));
        let done = command.step(doc, Some(Answer::Point([3000.0, -2000.0, 0.0])));
        assert!(matches!(done, Step::Done(_)));
    }

    fn door_at(doc: &mut Document, x: f64) -> u64 {
        let at = format!("{x},300");
        run(doc, &["door", at.as_str()]);
        doc.state().objects.last().unwrap().id
    }

    #[test]
    fn a_door_gets_an_elevation_tagged_with_its_size() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        elevate(&mut doc, vec![door]);
        assert!(!tags(&doc).is_empty());
        assert!(tags(&doc).iter().all(|t| t == "Door 900 x 2100"));
        // The same words are written under the drawing, and once in plan at the door.
        let labels: Vec<String> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                curva_document::Shape::Annotation(
                    curva_document::annotation::Annotation::Text(text),
                ) => Some(text.content.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            labels,
            vec!["Door 900 x 2100".to_owned(), "Door 900 x 2100".to_owned()]
        );
        // The drawing is kept, with its label and dimensions, so it follows its door.
        assert_eq!(doc.state().opening_drawings.len(), 1);
        assert_eq!(doc.state().opening_drawings[0].annotations.len(), 3);
    }

    #[test]
    fn a_drawing_is_redrawn_when_its_door_moves() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        elevate(&mut doc, vec![door]);
        let before = doc.state().opening_drawings[0].curves.clone();
        // Along the wall: the opening's own first axis, 500 mm.
        let placement = doc.opo_object(door).expect("the door").placement;
        let length =
            (placement[0][0].powi(2) + placement[0][1].powi(2) + placement[0][2].powi(2)).sqrt();
        let step = 500.0 / doc.state().unit.millimetres() / length;
        let by = [
            placement[0][0] * step,
            placement[0][1] * step,
            placement[0][2] * step,
        ];
        doc.translate(&[door], by);
        let moved = doc.opo_object(door).expect("the door").placement[3];
        assert!(
            (moved[0] - placement[3][0] - by[0]).abs() < 1e-6,
            "the door did not move"
        );
        let drawing = &doc.state().opening_drawings[0];
        assert_ne!(drawing.curves, before, "the drawing was not redrawn");
        assert_eq!(drawing.annotations.len(), 3, "its labels were not redrawn");
    }

    #[test]
    fn deleting_an_opening_takes_its_drawing_with_it_and_undo_brings_it_back() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        elevate(&mut doc, vec![door]);
        let curves = doc.state().opening_drawings[0].curves.clone();
        let before = doc.state().clone();
        doc.remove(&[door]);
        assert!(
            doc.state().opening_drawings.is_empty(),
            "the drawing stayed"
        );
        assert!(
            doc.state().objects.iter().all(|o| !curves.contains(&o.id)),
            "its curves stayed"
        );
        doc.record_change(before.clone());
        assert!(doc.undo());
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn deleting_one_of_two_openings_sharing_a_drawing_only_changes_its_count() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let other = doc.copy(&[door], [0.0, 3000.0, 0.0])[0];
        elevate(&mut doc, vec![door, other]);
        assert_eq!(doc.state().opening_drawings.len(), 1);
        doc.remove(&[door]);
        let drawings = &doc.state().opening_drawings;
        assert_eq!(drawings.len(), 1, "the shared drawing went");
        assert_eq!(drawings[0].members.len(), 1);
        assert_eq!(drawings[0].members[0].opening, other);
    }

    #[test]
    fn a_changed_type_takes_the_new_kind_into_its_drawing_and_plan_label() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        elevate(&mut doc, vec![door]);
        doc.edit_opo(door, |o| {
            o.opo_type = curva_architecture::windows::WINDOW_TYPE.to_owned();
        });
        // The door's drawing is left behind; the window gets one of its own, in the row's end.
        let drawings = &doc.state().opening_drawings;
        assert_eq!(drawings.len(), 1, "one drawing, now for the window");
        assert_eq!(drawings[0].kind, "Window");
        assert_eq!(drawings[0].members[0].kind, "Window");
        // Every curve of the window's drawing carries the drawing's tag too, so the opening's own
        // tag is read from its object, not counted among all the tags.
        let opening_tag = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == door)
            .and_then(|o| o.user_text.get(TAG_KEY).cloned())
            .unwrap_or_default();
        assert!(
            opening_tag.starts_with("Window"),
            "the opening's tag names the new kind: {opening_tag}"
        );
        let planned = doc.state().objects.iter().any(|o| {
            o.user_text
                .get(curva_document::opening_drawing::PLAN_KEY)
                .is_some_and(|r| r.ends_with("\tWindow"))
        });
        assert!(planned, "the plan label record names the new kind");
    }

    #[test]
    fn a_changed_width_redraws_the_drawing_at_its_new_size() {
        let mut doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        elevate(&mut doc, vec![door]);
        // Properties sets a width in metres through edit_opo.
        doc.edit_opo(door, |o| {
            o.values.insert("nominal_width".to_owned(), 1.2_f64.into());
        });
        let drawings = &doc.state().opening_drawings;
        assert_eq!(drawings.len(), 1, "the only member changed in place");
        let unit_mm = doc.state().unit.millimetres();
        assert!((drawings[0].width * unit_mm - 1200.0).abs() < 1e-6);
        // The opening's tag and its plan label follow the new size, as do the drawing's curves.
        assert!(tags(&doc).iter().all(|t| t == "Door 1200 x 2100"));
        let plan_labels = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, curva_document::Shape::Annotation(curva_document::annotation::Annotation::Text(t)) if t.content == "Door 1200 x 2100"))
            .count();
        // One under the drawing and one in plan, both at the new size.
        assert_eq!(plan_labels, 2, "the plan label did not follow");
    }

    #[test]
    fn a_changed_member_leaves_a_shared_drawing_for_the_end_of_the_row() {
        let mut doc = with_door();
        let first = doc.state().objects.last().unwrap().id;
        let second = door_at(&mut doc, 3000.0);
        elevate(&mut doc, vec![first, second]);
        assert_eq!(
            doc.state().opening_drawings.len(),
            1,
            "identical doors share"
        );
        assert_eq!(doc.state().opening_drawings[0].members.len(), 2);
        let shared_at = doc.state().opening_drawings[0].origin[0];
        doc.edit_opo(second, |o| {
            o.values.insert("nominal_width".to_owned(), 1.2_f64.into());
        });
        let drawings = &doc.state().opening_drawings;
        assert_eq!(drawings.len(), 2, "the changed door got its own drawing");
        assert_eq!(
            drawings[0].members.len(),
            1,
            "the shared drawing keeps the other"
        );
        assert_eq!(drawings[1].members.len(), 1);
        assert!(
            drawings[1].origin[0] > shared_at,
            "the new drawing is at the end of the row"
        );
        assert!((drawings[1].width * doc.state().unit.millimetres() - 1200.0).abs() < 1e-6);
    }

    #[test]
    fn a_door_with_built_solids_is_drawn_from_its_front() {
        let doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let lines = drawing_curves(&doc, door, [0.0; 3], [1.0, 0.0], 900.0, 2100.0);
        assert!(
            lines.len() > 1,
            "the projection drew nothing but a rectangle"
        );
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
    fn identical_openings_share_one_drawing_that_says_how_many() {
        let doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let command = OpeningElevation {
            openings: vec![door, door],
            start: Some([0.0, 0.0, 0.0]),
        };
        let made = command.elevations(&doc, [0.0; 3], [1.0, 0.0, 0.0]);
        assert_eq!(made.len(), 1, "identical openings take one drawing");
        assert_eq!(made[0].members.len(), 2);
        assert_eq!(made[0].kind, "Door");
    }

    #[test]
    fn the_preview_draws_without_changing_the_model() {
        let doc = with_door();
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
        assert!(!shown.is_empty());
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the preview changed the model"
        );
    }
}
