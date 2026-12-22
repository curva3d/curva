//! `OpeningElevation` (spec `docs/specs/visualarq-documentation.md` §2): the 2D elevation of each
//! selected door or window, tagged. Pick the openings (anything else in the selection is left
//! out), then a start point and an end point: the elevations stand in a row from the start point
//! towards the end point, each one's width along the row and its height up, with a gap between.
//!
//! Each opening is drawn from the front, by the kernel's hidden-line projection of its built
//! solids at their real size: its frame, leaf or sashes, glass and swing show. An opening with no
//! built solids gets a plain rectangle of its size instead. Identical openings (same type and size)
//! share one drawing, whose text says how many. Each drawing is dimensioned (width, height, and the
//! sill height above the floor of its level when it has one) and labelled with its tag, and each
//! opening's tag is written in plan at its place. The drawings are kept in the model and follow
//! their openings (see `curva_document::opening_drawing`).

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_architecture::doors::{DOOR_TYPE, is_opening};
use curva_document::Document;
use curva_document::annotation::{Annotation, Dimension, DimensionKind, Text, TextAlign};
use curva_document::opening_drawing::{self, OpeningDrawing};
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const OBJECTS: &str = "prompt.openingelevation.objects";
const START: &str = "prompt.openingelevation.start";
const END: &str = "prompt.openingelevation.end";
const NONE: &str = "error.openingelevation.none";

/// The user text each elevation's tag is kept under.
pub(crate) const TAG_KEY: &str = opening_drawing::TAG_KEY;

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

/// One drawing to make: its curves, its tag, its lower left corner and size, the opening it is
/// drawn from, the row's direction, the sill height above the floor, and how many openings it
/// stands for (identical openings share one drawing).
struct Elevation {
    curves: Vec<Curve>,
    tag: String,
    origin: Point,
    width: f64,
    height: f64,
    count: usize,
    opening: u64,
    along: [f64; 2],
    sill: f64,
}

/// The tag an opening's elevation and its plan label carry: its type and its size.
fn tag_of(opening: &OpoObject) -> String {
    let (width_mm, height_mm) = size_mm(opening);
    let kind = if opening.opo_type == DOOR_TYPE {
        "Door"
    } else {
        "Window"
    };
    format!("{kind} {width_mm:.0} x {height_mm:.0}")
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

/// The sill height of an opening above the floor of the level its wall stands on, in the model's
/// unit; above the wall's base when the wall stands on no level. Zero for a door whose bottom is
/// on the floor.
fn sill_of(doc: &Document, opening: &OpoObject) -> f64 {
    let floor = opening
        .host
        .as_ref()
        .and_then(|host| doc.opo_object(host.wall))
        .and_then(|wall| wall.level.as_ref())
        .and_then(|on| doc.state().levels.get(on.id))
        .map_or(0.0, |level| level.elevation);
    opening.placement[3][2] - floor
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

    /// Each drawing in the row from `start` towards `end`, with its tag. The row runs along the
    /// plan towards `end`; with no direction, along +x. An identical opening adds to the drawing
    /// already made and takes no row space.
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
            let tag = tag_of(opening);
            if let Some(drawing) = out.iter_mut().find(|d| d.tag == tag) {
                drawing.count += 1;
                continue;
            }
            let origin = moved(start, [ux * offset, uy * offset, 0.0]);
            let curves = opening_drawing::drawing_curves(doc, id, origin, [ux, uy], width, height);
            out.push(Elevation {
                curves,
                tag,
                origin,
                width,
                height,
                count: 1,
                opening: id,
                along: [ux, uy],
                sill: sill_of(doc, opening),
            });
            offset += width + GAP_MM * per_mm;
        }
        out
    }

    fn finish(&self, doc: &mut Document, start: Point, end: Point) -> Step {
        let made = self.elevations(doc, start, end);
        let openings: usize = made.iter().map(|d| d.count).sum();
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let across_row = if length > 1e-9 {
            [dx / length, dy / length, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let up = [0.0, 0.0, 1.0];
        let gap = GAP_MM / doc.state().unit.millimetres();
        let text_height = super::text::usual_height(doc);
        let style = doc.current_annotation_style();
        for drawing in made {
            let Elevation {
                curves,
                tag,
                origin,
                width,
                height,
                count,
                opening,
                along,
                sill,
            } = drawing;
            let x = across_row;
            let ids: Vec<u64> = curves.into_iter().map(|curve| doc.add(curve)).collect();
            for id in &ids {
                doc.set_user_text(&[*id], TAG_KEY, tag.as_str());
            }
            doc.record_opening_drawing(OpeningDrawing {
                opening,
                origin,
                along,
                width,
                height,
                tag: tag.clone(),
                curves: ids,
            });
            // Under the drawing, two text heights down; identical openings say how many.
            let words = if count > 1 {
                format!("{tag} ({count})")
            } else {
                tag.clone()
            };
            doc.add_annotation(Annotation::Text(Text {
                content: words,
                origin: [origin[0], origin[1], origin[2] - 2.0 * text_height],
                x,
                y: up,
                height: text_height,
                font: None,
                align: TextAlign::Left,
                style,
            }));
            // The width along the row, above the drawing, and the height up, beside it.
            let across = [
                origin[0] + x[0] * width,
                origin[1] + x[1] * width,
                origin[2],
            ];
            let top = [origin[0], origin[1], origin[2] + height];
            let above = [origin[0], origin[1], origin[2] + height + gap];
            let beside = [
                origin[0] + x[0] * (width + gap),
                origin[1] + x[1] * (width + gap),
                origin[2],
            ];
            for (first, second, line) in [(origin, across, above), (origin, top, beside)] {
                doc.add_annotation(Annotation::Dimension(Dimension {
                    kind: DimensionKind::Aligned,
                    first,
                    second,
                    line,
                    x,
                    y: up,
                    style,
                    text: None,
                }));
            }
            // The sill height, from the floor below up to the drawing's bottom, to its left.
            if sill > 1e-9 {
                let floor = [origin[0], origin[1], origin[2] - sill];
                let line = [origin[0] - x[0] * gap, origin[1] - x[1] * gap, origin[2]];
                doc.add_annotation(Annotation::Dimension(Dimension {
                    kind: DimensionKind::Vertical,
                    first: floor,
                    second: origin,
                    line,
                    x,
                    y: up,
                    style,
                    text: None,
                }));
            }
        }
        // Each opening's tag is written in plan at its place, once.
        let plan: Vec<(u64, String, Point)> = self
            .openings
            .iter()
            .filter_map(|&id| {
                let opening = doc.opo_object(id)?;
                let at = opening.placement[3];
                Some((id, tag_of(opening), [at[0], at[1], at[2]]))
            })
            .collect();
        for (id, tag, at) in plan {
            doc.set_user_text(&[id], TAG_KEY, tag.as_str());
            doc.add_annotation(Annotation::Text(Text {
                content: tag,
                origin: at,
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: text_height,
                font: None,
                align: TextAlign::Left,
                style,
            }));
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
            .flat_map(|drawing| drawing.curves)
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
        // The drawing's width and height, as two dimensions; a door on the floor has no sill.
        let dimensions = doc
            .state()
            .objects
            .iter()
            .filter(|o| {
                matches!(
                    &o.shape,
                    curva_document::Shape::Annotation(
                        curva_document::annotation::Annotation::Dimension(_)
                    )
                )
            })
            .count();
        assert_eq!(dimensions, 2);
        // The drawing is kept, so it follows its door.
        assert_eq!(doc.state().opening_drawings.len(), 1);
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
        assert_eq!(made[0].count, 2);
        assert_eq!(made[0].tag, "Door 900 x 2100");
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
