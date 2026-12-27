//! `SlopeMark`: an arrow down the slope of a sloped face or line, drawn in plan, with its slope
//! written beside it. Pick a face (then a point on it), or, with Enter, a point on a sloped line.
//! The slope is read from the face or line at once. `Percent` (the default), `Degrees` and `Ratio`
//! choose how it is written.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::annotation::{Annotation, SlopeMark, SlopeUnit, downhill_on};
use curva_document::{Document, FacePick};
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
        // A face picked is tied as a face (its centre and direction, with its number, `Place::Face`);
        // a line snapped to is tied as
        // the line's own place. Both are read again when their object changes.
        let tie = match self.face {
            Some((object, face)) => doc.face_tie(object, face, at),
            None => doc.pick_tie_at(at),
        };
        let down = tie.and_then(|tie| {
            let object = doc.state().object(tie.object)?;
            downhill_on(&object.shape, &tie, at)
        });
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

impl Command for Slope {
    /// The mark at the cursor, as it would be placed on the picked face (or the line under it).
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        if self.asking != Asking::Point {
            return Vec::new();
        }
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        let tie = match self.face {
            Some((object, face)) => doc.face_tie(object, face, at),
            None => doc.pick_tie_at(at),
        };
        let down = tie.and_then(|tie| {
            let object = doc.state().object(tie.object)?;
            downhill_on(&object.shape, &tie, at)
        });
        let Some(down) = down else {
            return Vec::new();
        };
        let mark = Annotation::Slope(SlopeMark {
            point: at,
            down,
            unit: self.unit,
            style: doc.current_annotation_style(),
        });
        curva_document::shape::annotation_drawing(&mark, doc.state(), doc.space()).lines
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
mod tests {
    use super::Slope;
    use crate::{Answer, Command};
    use curva_document::annotation::{Annotation, SlopeMark};
    use curva_document::tie::{Place, Tie};
    use curva_document::{Document, Shape};
    use curva_kernel::{Body, Curve, Point, Similarity};

    /// The slope marks in `doc`, in the order they were made.
    fn marks(doc: &Document) -> Vec<SlopeMark> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Slope(mark)) => Some(mark.clone()),
                _ => None,
            })
            .collect()
    }

    /// The only slope mark in `doc`.
    fn one_mark(doc: &Document) -> SlopeMark {
        let mut all = marks(doc);
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    fn close(a: Point, b: Point) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    #[test]
    fn a_face_mark_previews_at_the_cursor_and_places_nothing() {
        let mut doc = Document::default();
        let turn = Similarity::rotation([0.0; 3], [0.0, 1.0, 0.0], 30f64.to_radians());
        let body = doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap().mapped(&turn));
        let Shape::Body(solid) = &doc.state().objects[0].shape else {
            panic!("not a body");
        };
        let faces = solid.face_surfaces().unwrap().len();
        let top = (0..faces)
            .max_by(|a, b| {
                let up = |f| {
                    solid
                        .face_normal_near(f, [5.0; 3])
                        .map_or(f64::MIN, |n| n[2])
                };
                up(*a).total_cmp(&up(*b))
            })
            .unwrap();
        let at = solid.face_closest_point(top, [5.0; 3]).unwrap();
        let mut slope = Slope::default();
        let _ = slope.step(&mut doc, None);
        let _ = slope.step(&mut doc, Some(Answer::Faces(vec![(body, top)])));
        let mut live = crate::Live::default();
        live.cursor = Some(at);
        assert!(
            !slope.preview(&doc, &live).is_empty(),
            "the mark shows at the cursor"
        );
        assert_eq!(doc.state().objects.len(), 1, "a preview places nothing");
    }

    #[test]
    fn a_mark_on_a_face_is_tied_to_the_face_and_follows_the_body() {
        let mut doc = Document::default();
        // A box of 10 units turned 30 degrees about the y axis. Its top face leans with a normal of
        // (sin 30, 0, cos 30), so its rise over run is tan 30 = 0.57735: 57.7 %.
        let turn = Similarity::rotation([0.0; 3], [0.0, 1.0, 0.0], 30f64.to_radians());
        let body = doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap().mapped(&turn));
        let Shape::Body(solid) = &doc.state().objects[0].shape else {
            panic!("not a body");
        };
        // The top is the face whose normal leans most upwards: its z is cos 30, the sides' 0.5.
        let faces = solid.face_surfaces().unwrap().len();
        let top = (0..faces)
            .max_by(|a, b| {
                let up = |f| {
                    solid
                        .face_normal_near(f, [5.0; 3])
                        .map_or(f64::MIN, |n| n[2])
                };
                up(*a).total_cmp(&up(*b))
            })
            .unwrap();
        let at = solid.face_closest_point(top, [5.0; 3]).unwrap();

        let mut slope = Slope::default();
        let _ = slope.step(&mut doc, None);
        let _ = slope.step(&mut doc, Some(Answer::Faces(vec![(body, top)])));
        let _ = slope.step(&mut doc, Some(Answer::Point(at)));
        let mark = one_mark(&doc);
        assert_eq!(mark.text(), "57.7 %");
        assert!(close(mark.point, at));
        let ties = doc.ties_of(doc.state().objects[1].id);
        assert!(ties[0].is_some_and(|t| t.object == body && t.place == Place::Face));

        // Moved 20 units along x: the mark moves with the face, and reads the same slope.
        doc.translate(&[body], [20.0, 0.0, 0.0]);
        doc.refresh_history();
        let mark = one_mark(&doc);
        assert!(close(mark.point, [at[0] + 20.0, at[1], at[2]]));
        assert_eq!(mark.text(), "57.7 %");

        // Deleted: the mark stays where it was, untied.
        doc.remove(&[body]);
        doc.refresh_history();
        let mark = one_mark(&doc);
        assert!(close(mark.point, [at[0] + 20.0, at[1], at[2]]));
    }

    #[test]
    fn a_mark_on_a_line_is_tied_to_it_and_reads_the_line_again_when_it_changes() {
        let mut doc = Document::default();
        // From (0,0,0) to (10,0,1): rise 1 over run 10, so 10 %.
        let line = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [10.0, 0.0, 1.0],
        });
        let at = [5.0, 0.0, 0.5];
        doc.set_pick_tie(Some(Tie {
            object: line,
            part: None,
            place: Place::Mid,
            at,
            face: None,
        }));
        let mut slope = Slope::default();
        let _ = slope.step(&mut doc, None);
        let _ = slope.step(&mut doc, Some(Answer::Empty));
        let _ = slope.step(&mut doc, Some(Answer::Point(at)));
        doc.set_pick_tie(None);
        let mark = one_mark(&doc);
        assert_eq!(mark.text(), "10 %");

        // The line is made steeper, to (10,0,2): rise 2 over run 10, so 20 %. The mark's point
        // moves to the new middle of the line, and the mark reads the new slope.
        doc.replace_shape(
            line,
            Shape::Curve(Curve::Line {
                start: [0.0, 0.0, 0.0],
                end: [10.0, 0.0, 2.0],
            }),
        );
        doc.refresh_history();
        let mark = one_mark(&doc);
        assert!(close(mark.point, [5.0, 0.0, 1.0]));
        assert_eq!(mark.text(), "20 %");
    }
}
