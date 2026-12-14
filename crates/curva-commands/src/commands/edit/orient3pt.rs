//! `Orient3Pt`: moves and turns objects so three reference points line up with three targets.
//! `Copy` leaves the originals in place. `Scale` first grows or shrinks the objects evenly about
//! the first reference point, by the ratio of the first pair of target distances to the first pair
//! of reference distances, as Rhino does, and then turns them.

use super::orient::{Plan, Stretch, again, apply, length, oriented};
use crate::commands::{
    ask_objects, ask_point, flip_option, geometry_failed, ghost_bodies, ghosts, guide,
    objects_or_selection, option_on, unexpected, yes_no,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Body, Curve, Point, Similarity, sub};

const COPY: &str = "Copy";
const SCALE: &str = "Scale";
const COPY_KEY: &str = "orient3pt.copy";
const SCALE_KEY: &str = "orient3pt.scale";
const KEYS: [&str; 6] = [
    "prompt.orient3pt.ref1",
    "prompt.orient3pt.ref2",
    "prompt.orient3pt.ref3",
    "prompt.orient3pt.target1",
    "prompt.orient3pt.target2",
    "prompt.orient3pt.target3",
];
/// The three target questions once `Copy` has placed copies, when Enter ends the command.
const TARGETS_AGAIN: [&str; 3] = [
    "prompt.orient3pt.target1.again",
    "prompt.orient3pt.target2.again",
    "prompt.orient3pt.target3.again",
];

/// The running command.
#[derive(Default)]
pub struct Orient3Pt {
    ids: Option<Vec<u64>>,
    points: Vec<Point>,
    /// How many times `Copy` has placed copies in this run.
    placed: usize,
}

/// The plan that takes the three reference points `points[..3]` onto the three targets, the last
/// of which is `last`. With `scale`, the reference points first grow or shrink about the first
/// one by the ratio of the first pair of distances, so the objects do the same.
fn plan(points: &[Point], last: Point, scale: bool) -> Option<Plan> {
    let r1 = points[0];
    let factor = if scale {
        length(sub(points[4], points[3])) / length(sub(points[1], r1))
    } else {
        1.0
    };
    if !factor.is_finite() {
        return None;
    }
    let grown = |p: Point| -> Point { std::array::from_fn(|k| r1[k] + factor * (p[k] - r1[k])) };
    let from = [r1, grown(points[1]), grown(points[2])];
    let turn = Similarity::between_frames(r1, from, [points[3], points[4], last])?;
    Some(Plan {
        origin: r1,
        stretch: if scale {
            Stretch::Even(factor)
        } else {
            Stretch::Nothing
        },
        turn,
        by: sub(points[3], r1),
    })
}

/// Changes the option the typed word names; other words change nothing.
fn toggle(doc: &mut Document, word: &str) {
    match word {
        COPY => flip_option(doc, COPY_KEY),
        SCALE => flip_option(doc, SCALE_KEY),
        _ => {}
    }
}

impl Orient3Pt {
    /// The question now due, with the options where Rhino shows them.
    fn ask(&self, doc: &Document) -> Step {
        let states = vec![
            yes_no(option_on(doc, COPY_KEY)).to_owned(),
            yes_no(option_on(doc, SCALE_KEY)).to_owned(),
        ];
        let with_options = |key: &'static str, preview: Vec<Point>| {
            Step::Ask(Request {
                prompt: Message::with(key, states.clone()),
                options: vec![COPY, SCALE],
                preview,
                ..Request::new(key, Kind::Point)
            })
        };
        let count = self.points.len();
        match count {
            3 if self.placed > 0 => again(with_options(TARGETS_AGAIN[0], Vec::new())),
            0 | 3 => with_options(KEYS[count], Vec::new()),
            1 | 2 => ask_point(KEYS[count], vec![self.points[0]]),
            _ if self.placed > 0 => {
                again(ask_point(TARGETS_AGAIN[count - 3], vec![self.points[3]]))
            }
            _ => ask_point(KEYS[count], vec![self.points[3]]),
        }
    }
}

impl Command for Orient3Pt {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.orient.objects");
            };
            self.ids = Some(chosen);
            return self.ask(doc);
        };
        let at = match answer {
            Some(Answer::Option(word)) => {
                toggle(doc, word);
                return self.ask(doc);
            }
            Some(Answer::Point(at)) => at,
            Some(Answer::Empty) if self.placed > 0 => return oriented(&ids),
            _ => return unexpected(),
        };
        if self.points.len() == 5 {
            let Some(plan) = plan(&self.points, at, option_on(doc, SCALE_KEY)) else {
                return Step::Failed(Message::new("error.three_on_a_line"));
            };
            let copy = option_on(doc, COPY_KEY);
            return match apply(doc, &ids, copy, &plan) {
                // With `Copy` the targets are asked again, for another copy of the originals.
                Ok(()) if copy => {
                    self.placed += 1;
                    self.points.truncate(3);
                    self.ask(doc)
                }
                Ok(()) => oriented(&ids),
                Err(error) => geometry_failed(&error),
            };
        }
        self.points.push(at);
        self.ask(doc)
    }

    fn keeps_on_cancel(&self) -> bool {
        self.placed > 0
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(ids), Some(cursor)) = (&self.ids, live.cursor) else {
            return Vec::new();
        };
        let points = self.points.as_slice();
        match points.len() {
            0 => Vec::new(),
            1 | 2 => guide(points[0], cursor),
            3 => {
                let by = sub(cursor, points[0]);
                let mut shown = guide(points[0], points[1]);
                shown.extend(ghosts(doc, ids, |curve| curve.translated(by)));
                shown
            }
            4 => {
                let by = sub(points[3], points[0]);
                let mut shown = guide(points[3], cursor);
                shown.extend(ghosts(doc, ids, |curve| curve.translated(by)));
                shown
            }
            _ => {
                let mut shown = guide(points[3], points[4]);
                shown.extend(guide(points[3], cursor));
                if let Some(plan) = plan(points, cursor, option_on(doc, SCALE_KEY)) {
                    shown.extend(ghosts(doc, ids, |curve| plan.curve(curve)));
                }
                shown
            }
        }
    }

    fn preview_bodies(&self, doc: &Document, live: &Live) -> Vec<Body> {
        let (Some(ids), Some(cursor)) = (&self.ids, live.cursor) else {
            return Vec::new();
        };
        let points = self.points.as_slice();
        match points.len() {
            3 => {
                let by = sub(cursor, points[0]);
                ghost_bodies(doc, ids, |body| body.translated(by))
            }
            4 => {
                let by = sub(points[3], points[0]);
                ghost_bodies(doc, ids, |body| body.translated(by))
            }
            n if n > 4 => plan(points, cursor, option_on(doc, SCALE_KEY))
                .map_or_else(Vec::new, |plan| {
                    ghost_bodies(doc, ids, |body| plan.body(body))
                }),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, gap};

    #[test]
    fn a_flat_square_stands_up_on_the_target_plane() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([1.0, 1.0, 0.0], 1.0).unwrap());
        doc.select(&[id]);
        run(
            &mut doc,
            &["orient3pt", "0,0", "2,0", "0,2", "5,0,0", "5,2,0", "5,0,2"],
        );
        let Curve::Circle { centre, .. } = doc.state().objects[0].curve().unwrap() else {
            panic!("a circle stays a circle");
        };
        assert!(gap(*centre, [5.0, 1.0, 1.0]) < 1e-9, "{centre:?}");
        for point in doc.state().objects[0].curve().unwrap().sample().unwrap() {
            assert!((point[0] - 5.0).abs() < 1e-9, "{point:?}");
        }
    }

    #[test]
    fn three_points_on_a_line_change_nothing() {
        let mut doc = Document::default();
        let line = Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        let id = doc.add(line.clone());
        doc.select(&[id]);
        run(
            &mut doc,
            &["orient3pt", "0,0", "1,0", "2,0", "5,5", "6,5", "5,6"],
        );
        assert_eq!(*doc.state().objects[0].curve().unwrap(), line);
    }

    #[test]
    fn copy_leaves_the_original_in_place() {
        let mut doc = Document::default();
        let original = Curve::circle([1.0, 1.0, 0.0], 1.0).unwrap();
        let id = doc.add(original.clone());
        doc.select(&[id]);
        run(
            &mut doc,
            &[
                "orient3pt",
                "copy",
                "0,0",
                "2,0",
                "0,2",
                "5,0,0",
                "5,2,0",
                "5,0,2",
            ],
        );
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(*doc.state().objects[0].curve().unwrap(), original);
    }

    #[test]
    fn copy_repeats_each_three_targets_until_enter_and_escape_keeps_them() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([1.0, 1.0, 0.0], 1.0).unwrap());
        doc.select(&[id]);
        let mut processor = run(
            &mut doc,
            &[
                "orient3pt",
                "copy",
                "0,0",
                "2,0",
                "0,2",
                "5,0,0",
                "5,2,0",
                "5,0,2",
                "9,0,0",
                "9,2,0",
                "9,0,2",
            ],
        );
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
        processor.cancel(&mut doc);
        assert_eq!(doc.state().objects.len(), 3);
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn scale_grows_by_the_first_pair_as_rhino_does() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[id]);
        // The first pair of targets is twice as far apart as the first pair of references, the
        // third pair three times: Rhino uses the first pair.
        run(
            &mut doc,
            &[
                "orient3pt",
                "scale",
                "0,0",
                "2,0",
                "0,2",
                "5,0,0",
                "5,4,0",
                "5,0,6",
            ],
        );
        let Curve::Circle { centre, .. } = doc.state().objects[0].curve().unwrap() else {
            panic!("a circle stays a circle");
        };
        for point in doc.state().objects[0].curve().unwrap().sample().unwrap() {
            assert!((gap(point, *centre) - 2.0).abs() < 1e-6, "{point:?}");
        }
    }
}
