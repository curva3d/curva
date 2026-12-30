//! `SlopeMark`: an arrow down the slope of a sloped face or line, drawn in plan, with its slope
//! written beside it. Pick a face (then a point on it), or, with Enter, a point on a sloped line.
//! The slope is read from the face or line at once. `Percent` (the default), `Degrees` and `Ratio`
//! choose how it is written.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::annotation::{
    Annotation, SlopeMark, SlopeUnit, downhill_of_face, downhill_of_line,
};
use curva_document::tie::{Place, Tie};
use curva_document::{Document, FacePick, Shape};
use curva_kernel::{Curve, Point};

const PERCENT: &str = "Percent";
const DEGREES: &str = "Degrees";
const RATIO: &str = "Ratio";

/// What the next answer is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asking {
    Face,
    Point,
}

/// The running command: one slope mark after another until Enter.
pub struct Slope {
    unit: SlopeUnit,
    asking: Asking,
    face: Option<FacePick>,
    placed: usize,
}

impl Default for Slope {
    fn default() -> Self {
        Self {
            unit: SlopeUnit::Percent,
            asking: Asking::Face,
            face: None,
            placed: 0,
        }
    }
}

impl Slope {
    fn ask(&self) -> Step {
        let options = vec![PERCENT, DEGREES, RATIO];
        match self.asking {
            Asking::Face => Step::Ask(Request {
                allow_empty: true,
                options,
                ..Request::new("prompt.slopemark.face", Kind::Faces)
            }),
            Asking::Point => Step::Ask(Request {
                allow_empty: self.placed > 0,
                options,
                ..Request::new(
                    if self.face.is_some() {
                        "prompt.slopemark.face_point"
                    } else {
                        "prompt.slopemark.line"
                    },
                    Kind::Point,
                )
            }),
        }
    }

    fn done(&self) -> Step {
        Step::Done(Some(Message::with(
            "done.slopemark",
            vec![self.placed.to_string()],
        )))
    }

    /// Places a mark at `at`, reading the slope from the picked face, or else from the line
    /// `at` snapped to.
    fn place(&mut self, doc: &mut Document, at: Point) -> Step {
        let tie = match self.face {
            Some(_) => None,
            None => doc.pick_tie_at(at),
        };
        let down = match (self.face, tie) {
            (Some((object, face)), _) => face_downhill(doc, object, face, at),
            (None, Some(tie)) => line_downhill(doc, &tie),
            (None, None) => None,
        };
        let Some(down) = down else {
            return Step::Failed(Message::new("error.slopemark.none"));
        };
        let style = doc.current_annotation_style();
        let id = doc.add_annotation(Annotation::Slope(SlopeMark {
            point: at,
            down,
            unit: self.unit,
            style,
        }));
        doc.set_ties(id, vec![tie]);
        self.placed += 1;
        self.face = None;
        self.asking = Asking::Face;
        self.ask()
    }
}

/// The downhill direction of the face `face` of object `object`, near the point `near`.
fn face_downhill(doc: &Document, object: u64, face: usize, near: Point) -> Option<Point> {
    let shape = &doc.state().objects.iter().find(|o| o.id == object)?.shape;
    let Shape::Body(body) = shape else {
        return None;
    };
    let normal = body.face_normal_near(face, near).ok()?;
    downhill_of_face(normal)
}

/// The downhill direction of the line a point is tied to, if the tied part is a straight piece.
fn line_downhill(doc: &Document, tie: &Tie) -> Option<Point> {
    let object = doc.state().objects.iter().find(|o| o.id == tie.object)?;
    let Shape::Curve(curve) = &object.shape else {
        return None;
    };
    let (a, b) = line_ends(curve, tie.place)?;
    downhill_of_line(a, b)
}

/// The two ends of the straight piece of `curve` a place is on: a line, or the segment of a
/// polyline that the place names.
fn line_ends(curve: &Curve, place: Place) -> Option<(Point, Point)> {
    match curve {
        Curve::Line { start, end } => Some((*start, *end)),
        Curve::Polyline { points, .. } => {
            let segment = match place {
                Place::SegmentMid(i) => i,
                Place::Corner(i) if i + 1 < points.len() => i,
                Place::Corner(i) => i.checked_sub(1)?,
                _ => return None,
            };
            Some((*points.get(segment)?, *points.get(segment + 1)?))
        }
        _ => None,
    }
}

impl Command for Slope {
    /// The mark at the cursor, as `place` would put it, drawn before any point is picked.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        if !matches!(self.asking, Asking::Point) {
            return Vec::new();
        }
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        let tie = match self.face {
            Some(_) => None,
            None => doc.pick_tie_at(at),
        };
        let down = match (self.face, tie) {
            (Some((object, face)), _) => face_downhill(doc, object, face, at),
            (None, Some(tie)) => line_downhill(doc, &tie),
            (None, None) => None,
        };
        let Some(down) = down else {
            return Vec::new();
        };
        let mark = Annotation::Slope(SlopeMark {
            point: at,
            down,
            unit: self.unit,
            style: doc.current_annotation_style(),
        });
        let drawn = curva_document::shape::annotation_drawing(&mark, doc.state(), doc.space());
        drawn
            .lines
            .into_iter()
            .chain(drawn.fills.into_iter().flatten())
            .collect()
    }

    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(),
            Some(Answer::Option(PERCENT)) => {
                self.unit = SlopeUnit::Percent;
                self.ask()
            }
            Some(Answer::Option(DEGREES)) => {
                self.unit = SlopeUnit::Degrees;
                self.ask()
            }
            Some(Answer::Option(RATIO)) => {
                self.unit = SlopeUnit::Ratio;
                self.ask()
            }
            Some(Answer::Faces(picked)) if self.asking == Asking::Face => {
                self.face = picked.first().copied();
                self.asking = Asking::Point;
                self.ask()
            }
            Some(Answer::Empty) if self.asking == Asking::Face => {
                self.asking = Asking::Point;
                self.ask()
            }
            Some(Answer::Point(at)) if self.asking == Asking::Point => self.place(doc, at),
            Some(Answer::Empty) if self.asking == Asking::Point && self.placed > 0 => self.done(),
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod preview_tests {
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_slope_mark_previews_at_the_cursor_on_a_sloped_line_and_places_nothing() {
        use curva_document::tie::{Place, Tie};
        let mut doc = Document::default();
        let line = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [4000.0, 0.0, 1000.0],
        });
        let at = [2000.0, 0.0, 500.0];
        doc.set_pick_tie(Some(Tie {
            object: line,
            part: None,
            place: Place::Mid,
            at,
        }));
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "SlopeMark");
        // Enter at the face step takes the line path: the mark then waits for a point on a line.
        processor.submit(&mut doc, "");
        let shown = processor.preview(&doc, Some(at), "");
        assert!(!shown.is_empty(), "the mark at the cursor shows");
        assert_eq!(doc.state().objects.len(), 1, "a preview places nothing");
    }
}
