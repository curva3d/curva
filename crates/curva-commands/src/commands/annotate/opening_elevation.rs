//! `OpeningElevation` (spec `docs/specs/visualarq-documentation.md` §2): the 2D elevation of each
//! selected door or window, tagged. Pick the openings (anything else in the selection is left
//! out), then a start point and an end point: the elevations stand in a row from the start point
//! towards the end point, each one's width along the row and its height up, with a gap between.
//!
//! Each opening is drawn from the front, by the kernel's hidden-line projection of its built
//! solids at their real size: its frame, leaf or sashes, glass and swing show. An opening with no
//! built solids gets a plain rectangle of its size instead. Each elevation's tag (its type and size)
//! is kept as user text under [`TAG_KEY`], and written as text under its drawing, reading along the
//! row, at the text height the text command uses.

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_architecture::doors::{DOOR_TYPE, is_opening};
use curva_document::Document;
use curva_document::annotation::{Annotation, Dimension, DimensionKind, Text, TextAlign};
use curva_document::blocks::{Placement, shape_placed};
use curva_document::opo::OpoObject;
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};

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

/// One drawing: its curves, its tag, its lower left corner and size, and how many openings it
/// stands for (identical openings share one drawing).
struct Elevation {
    curves: Vec<Curve>,
    tag: String,
    origin: Point,
    width: f64,
    height: f64,
    count: usize,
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

/// `p` moved by `v`.
fn moved(p: Point, v: [f64; 3]) -> Point {
    [p[0] + v[0], p[1] + v[1], p[2] + v[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: Point) -> Point {
    let length = dot(v, v).sqrt();
    if length > 1e-12 {
        v.map(|c| c / length)
    } else {
        v
    }
}

/// The opening's built solids, placed where the opening is.
fn opening_bodies(doc: &Document, id: u64) -> Vec<Body> {
    let Some(opening) = doc.opo_object(id) else {
        return Vec::new();
    };
    let Some(built) = opening.built else {
        return Vec::new();
    };
    let Some(definition) = doc.definitions().iter().find(|d| d.id == built) else {
        return Vec::new();
    };
    definition
        .objects
        .iter()
        .filter_map(|object| shape_placed(&object.shape, &opening.placement))
        .filter_map(|shape| shape.body().cloned())
        .collect()
}

/// The view from the opening's front: right along its first axis, up along its third, looking
/// out of the side its second axis points away from.
fn front_view(placement: &Placement) -> View {
    let axis = |i: usize| unit([placement[i][0], placement[i][1], placement[i][2]]);
    let right = axis(0);
    let up = axis(2);
    let normal = cross(right, up);
    let forward = [-normal[0], -normal[1], -normal[2]];
    let origin = [placement[3][0], placement[3][1], placement[3][2]];
    View {
        eye: std::array::from_fn(|i| origin[i] - forward[i] * 1e9),
        forward,
        right,
        up,
        parallel: true,
    }
}

/// The eight corners of a box.
fn corners(lo: Point, hi: Point) -> impl Iterator<Item = Point> {
    (0..8u32).map(move |bits| -> Point {
        std::array::from_fn(|i| if bits >> i & 1 == 1 { hi[i] } else { lo[i] })
    })
}

/// The opening's front view as curves in view coordinates (right, up, 0), and the lower left
/// corner of its drawing in those coordinates. None when it has no built solids to draw.
fn front_lines(doc: &Document, id: u64) -> Option<(Vec<Curve>, [f64; 2])> {
    let opening = doc.opo_object(id)?;
    let bodies = opening_bodies(doc, id);
    if bodies.is_empty() {
        return None;
    }
    let view = front_view(&opening.placement);
    let drawn = hidden_lines(&bodies, &[], &view, Options::default()).ok()?;
    let mut low = [f64::INFINITY; 2];
    for body in &bodies {
        let (lo, hi) = body.bounds().ok()?;
        for corner in corners(lo, hi) {
            low[0] = low[0].min(dot(corner, view.right));
            low[1] = low[1].min(dot(corner, view.up));
        }
    }
    Some((drawn.into_iter().map(|line| line.curve).collect(), low))
}

/// The opening's plain rectangle of its size, in the row's direction and up.
fn rectangle(origin: Point, along: [f64; 3], width: f64, height: f64) -> Vec<Curve> {
    let up = [0.0, 0.0, height];
    let far = moved(origin, [along[0] * width, along[1] * width, 0.0]);
    let corners = vec![origin, far, moved(far, up), moved(origin, up)];
    Curve::polyline(corners, true).ok().into_iter().collect()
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
    fn elevations(&self, doc: &Document, start: Point, end: Point) -> Vec<Elevation> {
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
            let tag = tag_of(opening);
            // An identical opening adds to the drawing already made, and takes no row space.
            if let Some(drawing) = out.iter_mut().find(|d| d.tag == tag) {
                drawing.count += 1;
                continue;
            }
            let origin = moved(start, [ux * offset, uy * offset, 0.0]);
            let curves = match front_lines(doc, id) {
                Some((lines, low)) => {
                    // View coordinates to the row: right along the row, up the model's z, from
                    // the drawing's lower left corner.
                    let map = [
                        [ux, uy, 0.0, 0.0],
                        [0.0, 0.0, 1.0, 0.0],
                        [0.0, 0.0, 0.0, 0.0],
                        [
                            origin[0] - ux * low[0],
                            origin[1] - uy * low[0],
                            origin[2] - low[1],
                            1.0,
                        ],
                    ];
                    lines
                        .iter()
                        .filter_map(|line| line.mapped_affine(map).ok())
                        .collect()
                }
                None => rectangle(origin, [ux, uy, 0.0], width, height),
            };
            out.push(Elevation {
                curves,
                tag,
                origin,
                width,
                height,
                count: 1,
            });
            offset += width + GAP_MM * per_mm;
        }
        out
    }

    fn finish(&self, doc: &mut Document, start: Point, end: Point) -> Step {
        let made = self.elevations(doc, start, end);
        let count = made.len();
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let x = if length > 1e-9 {
            [dx / length, dy / length, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let y = [0.0, 0.0, 1.0];
        let gap = GAP_MM / doc.state().unit.millimetres();
        let height = super::text::usual_height(doc);
        let style = doc.current_annotation_style();
        for drawing in made {
            let origin = drawing.origin;
            for curve in drawing.curves {
                let id = doc.add(curve);
                doc.set_user_text(&[id], TAG_KEY, drawing.tag.as_str());
            }
            // Under the drawing, two text heights down; identical openings say how many.
            let words = if drawing.count > 1 {
                format!("{} ({})", drawing.tag, drawing.count)
            } else {
                drawing.tag.clone()
            };
            doc.add_annotation(Annotation::Text(Text {
                content: words,
                origin: [origin[0], origin[1], origin[2] - 2.0 * height],
                x,
                y,
                height,
                font: None,
                align: TextAlign::Left,
                style,
            }));
            // The width along the row, above the drawing, and the height up, beside it.
            let (w, h) = (drawing.width, drawing.height);
            let across = [origin[0] + x[0] * w, origin[1] + x[1] * w, origin[2]];
            let top = [origin[0], origin[1], origin[2] + h];
            let above = [origin[0], origin[1], origin[2] + h + gap];
            let beside = [
                origin[0] + x[0] * (w + gap),
                origin[1] + x[1] * (w + gap),
                origin[2],
            ];
            for (first, second, line) in [(origin, across, above), (origin, top, beside)] {
                doc.add_annotation(Annotation::Dimension(Dimension {
                    kind: DimensionKind::Aligned,
                    first,
                    second,
                    line,
                    x,
                    y,
                    style,
                    text: None,
                }));
            }
        }
        // Each opening carries its tag as user text, and its tag is written in plan at its place.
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
                height,
                font: None,
                align: TextAlign::Left,
                style,
            }));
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
            .flat_map(|(curves, _)| curves)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{OpeningElevation, TAG_KEY, front_lines};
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
        assert!(!tags(&doc).is_empty());
        assert!(tags(&doc).iter().all(|t| t == "Door 900 x 2100"));
        // The same words are written under the drawing, as one text.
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
        // One under the drawing and one in plan at the door.
        assert_eq!(
            labels,
            vec!["Door 900 x 2100".to_owned(), "Door 900 x 2100".to_owned()]
        );
        // The drawing's width and height, as two dimensions.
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
    }

    #[test]
    fn a_door_with_built_solids_is_drawn_from_its_front() {
        let doc = with_door();
        let door = doc.state().objects.last().unwrap().id;
        let (lines, _) = front_lines(&doc, door).expect("the door's solids");
        assert!(!lines.is_empty(), "the projection drew nothing");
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
        let doc = with_door();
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
