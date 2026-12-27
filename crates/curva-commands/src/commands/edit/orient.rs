//! `Orient`: moves and turns objects so two reference points land on two target points. `Copy`
//! leaves the originals in place. `Scale` also stretches the objects by the target distance over
//! the reference distance: evenly about the first reference point (`3D`), or only along the
//! reference line (`1D`), as in Rhino 8.

use super::stretch::{put, stretch_point, stretched_shape};
use crate::commands::{
    ask_objects, ask_point, flip_option, geometry_failed, ghost_bodies, ghosts, guide,
    objects_or_selection, option_on, unexpected, yes_no,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Curve, KernelError, Point, Similarity, cross, dot, sub, unit};

const COPY: &str = "Copy";
const SCALE: &str = "Scale";
/// Where the document keeps the options: `Copy` as 1 when on, `Scale` as 0 (No), 1 (1D) or 2 (3D).
const COPY_KEY: &str = "orient.copy";
const SCALE_KEY: &str = "orient.scale";
/// Rhino's `Scale` choice, `Scale <No> ( No  1D  3D )`, which the typed word `Scale` opens.
const SCALE_PROMPT: &str = "prompt.orient.scale";
const KEYS: [&str; 4] = [
    "prompt.orient.ref1",
    "prompt.orient.ref2",
    "prompt.orient.target1",
    "prompt.orient.target2",
];
/// The target questions once `Copy` has placed copies, when Enter ends the command.
const TARGET1_AGAIN: &str = "prompt.orient.target1.again";
const TARGET2_AGAIN: &str = "prompt.orient.target2.again";

/// The same question, which Enter may now answer: it ends the copies, as Rhino 8 does.
pub(crate) fn again(step: Step) -> Step {
    match step {
        Step::Ask(request) => Step::Ask(Request {
            allow_empty: true,
            ..request
        }),
        other => other,
    }
}

/// What the command says when it ends.
pub(crate) fn oriented(ids: &[u64]) -> Step {
    Step::Done(Some(Message::with(
        "done.orient",
        vec![ids.len().to_string()],
    )))
}

/// The running command.
#[derive(Default)]
pub struct Orient {
    ids: Option<Vec<u64>>,
    points: Vec<Point>,
    /// Whether the `Scale` choice is the question now due.
    choosing_scale: bool,
    /// How many times `Copy` has placed copies in this run.
    placed: usize,
}

/// How `Scale` stretches the objects.
#[derive(Clone, Copy)]
enum Scaling {
    Off,
    OneD,
    ThreeD,
}

impl Scaling {
    fn read(doc: &Document) -> Self {
        match doc.remembered(SCALE_KEY) {
            Some(1.0) => Self::OneD,
            Some(2.0) => Self::ThreeD,
            _ => Self::Off,
        }
    }

    /// The scaling a typed choice names, `No`, `1D` or `3D` in any case.
    fn named(word: &str) -> Option<Self> {
        [Self::Off, Self::OneD, Self::ThreeD]
            .into_iter()
            .find(|scaling| scaling.word().eq_ignore_ascii_case(word))
    }

    fn word(self) -> &'static str {
        match self {
            Self::Off => "No",
            Self::OneD => "1D",
            Self::ThreeD => "3D",
        }
    }

    fn code(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::OneD => 1.0,
            Self::ThreeD => 2.0,
        }
    }
}

/// The options as the document remembers them, and the prompt text that shows them.
#[derive(Clone, Copy)]
struct Choices {
    copy: bool,
    scale: Scaling,
}

impl Choices {
    fn read(doc: &Document) -> Self {
        Self {
            copy: option_on(doc, COPY_KEY),
            scale: Scaling::read(doc),
        }
    }

    /// Flips `Copy` when the typed word names it; other words change nothing. `Scale` is not a
    /// toggle: it asks for the scaling, as Rhino does.
    fn toggle(doc: &mut Document, word: &str) {
        if word == COPY {
            flip_option(doc, COPY_KEY);
        }
    }

    fn states(self) -> Vec<String> {
        vec![yes_no(self.copy).to_owned(), self.scale.word().to_owned()]
    }
}

/// What the objects go through, in order: a stretch about `origin` if any, the turn about it, then
/// the move by `by`.
pub(crate) struct Plan {
    pub(crate) origin: Point,
    pub(crate) stretch: Stretch,
    pub(crate) turn: Similarity,
    pub(crate) by: Point,
}

/// How the objects are stretched before they turn.
#[derive(Clone, Copy)]
pub(crate) enum Stretch {
    Nothing,
    /// Evenly, by this factor, about the origin.
    Even(f64),
    /// Along this unit direction through the origin only, by this factor.
    Along(Point, f64),
}

pub(crate) fn length(v: Point) -> f64 {
    dot(v, v).sqrt()
}

/// The turn about `pivot` that takes the direction `from` onto the direction `to`.
fn turn_between(pivot: Point, from: Point, to: Point) -> Option<Similarity> {
    let (from, to) = (unit(from)?, unit(to)?);
    let angle = dot(from, to).clamp(-1.0, 1.0).acos();
    let axis = unit(cross(from, to)).or_else(|| {
        // Opposite or equal directions leave the axis free, so any at a right angle will do.
        let helper = if from[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        unit(cross(from, helper))
    })?;
    Some(Similarity::rotation(pivot, axis, angle))
}

/// The plan that takes the reference points `points[..2]` onto the targets, the first of which is
/// `points[2]` and the second `target_two`.
fn plan(points: &[Point], target_two: Point, scale: Scaling) -> Option<Plan> {
    let (r1, r2, t1) = (points[0], points[1], points[2]);
    let (reference, target) = (sub(r2, r1), sub(target_two, t1));
    let turn = turn_between(r1, reference, target)?;
    let factor = length(target) / length(reference);
    let stretch = match scale {
        Scaling::Off => Stretch::Nothing,
        Scaling::ThreeD => Stretch::Even(factor),
        Scaling::OneD => Stretch::Along(unit(reference)?, factor),
    };
    Some(Plan {
        origin: r1,
        stretch,
        turn,
        by: sub(t1, r1),
    })
}

impl Plan {
    /// The curve as it lands, for the previews.
    pub(crate) fn curve(&self, curve: &Curve) -> Curve {
        let stretched = match self.stretch {
            Stretch::Nothing => curve.clone(),
            Stretch::Even(factor) => curve.mapped(&Similarity::scaling(self.origin, factor)),
            Stretch::Along(axis, factor) => curve
                .stretched(self.origin, axis, factor)
                .unwrap_or_else(|_| curve.clone()),
        };
        stretched.mapped(&self.turn).translated(self.by)
    }

    /// The body as it lands, for the previews.
    pub(crate) fn body(&self, body: &Body) -> Body {
        let stretched = match self.stretch {
            Stretch::Nothing => body.clone(),
            Stretch::Even(factor) => body.mapped(&Similarity::scaling(self.origin, factor)),
            Stretch::Along(axis, factor) => body
                .stretched(self.origin, axis, factor)
                .unwrap_or_else(|_| body.clone()),
        };
        stretched.mapped(&self.turn).translated(self.by)
    }
}

/// The shapes of the objects stretched along one direction, with the objects left as they are.
fn stretched_objects(
    doc: &Document,
    ids: &[u64],
    origin: Point,
    axis: Point,
    factor: f64,
) -> Result<Vec<(u64, Shape)>, KernelError> {
    let axes = [axis; 3];
    doc.state()
        .objects
        .iter()
        // A door, window, slab or beam is left as it is, as Scale leaves it: it follows its wall.
        .filter(|object| {
            ids.contains(&object.id)
                && !matches!(&object.shape, Shape::Opo(opo) if !opo.opo_type.starts_with("IfcWall"))
        })
        .map(|object| {
            // A wall stretches by its path's points alone: its length changes, and its thickness,
            // which belongs to its type, stays, as Scale1D leaves it.
            if let Shape::Opo(opo) = &object.shape
                && opo.opo_type.starts_with("IfcWall")
            {
                let mut wall = opo.clone();
                if let Some(path) = wall.inputs.get_mut(curva_document::opo::PATH) {
                    for p in path.iter_mut() {
                        *p = stretch_point(*p, origin, &[(axis, factor)]);
                    }
                }
                return Ok((object.id, Shape::Opo(wall)));
            }
            let shape = stretched_shape(&object.shape, origin, &axes, &[factor, 1.0, 1.0])?;
            Ok((object.id, shape))
        })
        .collect()
}

/// Moves the objects along the plan, or moves copies of them when `copy` is set.
pub(crate) fn apply(
    doc: &mut Document,
    ids: &[u64],
    copy: bool,
    plan: &Plan,
) -> Result<(), KernelError> {
    // Hidden objects and those on locked layers never move; the others are oriented as usual.
    let (kept, _left) = super::support::movable(doc, ids);
    let ids = kept.as_slice();
    let targets = match plan.stretch {
        Stretch::Along(axis, factor) => {
            let made = stretched_objects(doc, ids, plan.origin, axis, factor)?;
            put(doc, made, copy)
        }
        Stretch::Nothing | Stretch::Even(_) if copy => doc.copy(ids, [0.0; 3]),
        Stretch::Nothing | Stretch::Even(_) => ids.to_vec(),
    };
    if let Stretch::Even(factor) = plan.stretch {
        doc.transform(&targets, &Similarity::scaling(plan.origin, factor));
    }
    doc.transform(&targets, &plan.turn);
    doc.translate(&targets, plan.by);
    Ok(())
}

impl Orient {
    /// The question now due, with the options where Rhino shows them.
    fn ask(&self, doc: &Document) -> Step {
        let choices = Choices::read(doc);
        let with_options = |key: &'static str, preview: Vec<Point>| {
            Step::Ask(Request {
                prompt: Message::with(key, choices.states()),
                options: vec![COPY, SCALE],
                preview,
                ..Request::new(key, Kind::Point)
            })
        };
        match self.points.len() {
            0 => with_options(KEYS[0], Vec::new()),
            1 => ask_point(KEYS[1], vec![self.points[0]]),
            2 if self.placed > 0 => again(with_options(TARGET1_AGAIN, vec![self.points[0]])),
            2 => with_options(KEYS[2], vec![self.points[0]]),
            _ if self.placed > 0 => again(ask_point(TARGET2_AGAIN, vec![self.points[2]])),
            _ => ask_point(KEYS[3], vec![self.points[2]]),
        }
    }
}

/// Rhino's `Scale` choice: `No`, `1D` or `3D`, with the current one shown in the prompt and Enter
/// keeping it.
fn scale_choice(doc: &Document) -> Step {
    Step::Ask(Request {
        prompt: Message::with(SCALE_PROMPT, vec![Scaling::read(doc).word().to_owned()]),
        options: vec!["No", "1D", "3D"],
        allow_empty: true,
        ..Request::new(SCALE_PROMPT, Kind::Choice)
    })
}

impl Command for Orient {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.orient.objects");
            };
            self.ids = Some(chosen);
            return self.ask(doc);
        };
        let at = match answer {
            Some(Answer::Option(word)) if self.choosing_scale => {
                self.choosing_scale = false;
                if let Some(scaling) = Scaling::named(word) {
                    doc.remember(SCALE_KEY, scaling.code());
                }
                return self.ask(doc);
            }
            Some(Answer::Empty) if self.choosing_scale => {
                // Enter keeps the scaling that is set, as Rhino's does.
                self.choosing_scale = false;
                return self.ask(doc);
            }
            Some(Answer::Option(SCALE)) => {
                self.choosing_scale = true;
                return scale_choice(doc);
            }
            Some(Answer::Option(word)) => {
                Choices::toggle(doc, word);
                return self.ask(doc);
            }
            Some(Answer::Point(at)) if !self.choosing_scale => at,
            Some(Answer::Empty) if self.placed > 0 => return oriented(&ids),
            _ => return unexpected(),
        };
        if self.points.len() == 3 {
            let Some(plan) = plan(&self.points, at, Scaling::read(doc)) else {
                return Step::Failed(Message::new("error.reference_point"));
            };
            let copy = option_on(doc, COPY_KEY);
            return match apply(doc, &ids, copy, &plan) {
                // With `Copy` the targets are asked again, for another copy of the originals.
                Ok(()) if copy => {
                    self.placed += 1;
                    self.points.truncate(2);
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
        match self.points.as_slice() {
            [] => Vec::new(),
            [only] => guide(*only, cursor),
            [a, b] => {
                let mut shown = guide(*a, *b);
                let by = sub(cursor, *a);
                shown.extend(ghosts(doc, ids, |curve| curve.translated(by)));
                shown
            }
            points => {
                let mut shown = guide(points[2], cursor);
                if let Some(plan) = plan(points, cursor, Scaling::read(doc)) {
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
        match self.points.as_slice() {
            [a, _] => {
                let by = sub(cursor, *a);
                ghost_bodies(doc, ids, |body| body.translated(by))
            }
            points if points.len() > 2 => plan(points, cursor, Scaling::read(doc))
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
    use curva_kernel::{Curve, Point, gap};

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [2.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    /// A line from the origin straight up Y, which `Scale` stretches differently by mode.
    fn upright_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn ends(doc: &Document) -> Vec<Point> {
        doc.state().objects[0].curve().unwrap().sample().unwrap()
    }

    #[test]
    fn reference_points_land_on_the_targets() {
        let mut doc = selected_line();
        run(&mut doc, &["orient", "0,0", "2,0", "5,5", "5,9"]);
        let found = ends(&doc);
        assert!(gap(found[0], [5.0, 5.0, 0.0]) < 1e-9, "{found:?}");
        assert!(gap(found[1], [5.0, 7.0, 0.0]) < 1e-9, "{found:?}");
    }

    #[test]
    fn it_works_when_the_direction_is_reversed() {
        let mut doc = selected_line();
        run(&mut doc, &["orient", "0,0", "2,0", "0,0", "-1,0"]);
        let found = ends(&doc);
        assert!(gap(found[1], [-2.0, 0.0, 0.0]) < 1e-9, "{found:?}");
    }

    #[test]
    fn reference_points_in_one_place_change_nothing() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["orient", "1,1", "1,1", "5,5", "9,9"]);
        assert!(!processor.is_running());
        assert_eq!(ends(&doc)[1], [2.0, 0.0, 0.0]);
    }

    #[test]
    fn it_is_one_undo_step() {
        let mut doc = selected_line();
        run(&mut doc, &["orient", "0,0", "2,0", "5,5", "5,9", "undo"]);
        assert_eq!(ends(&doc)[1], [2.0, 0.0, 0.0]);
    }

    #[test]
    fn copy_leaves_the_original_and_moves_the_copy() {
        let mut doc = selected_line();
        run(&mut doc, &["orient", "copy", "0,0", "2,0", "5,5", "5,9"]);
        assert_eq!(doc.state().objects.len(), 2);
        let original = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(original, [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
        let copy = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert!(gap(copy[0], [5.0, 5.0, 0.0]) < 1e-9, "{copy:?}");
        assert!(gap(copy[1], [5.0, 7.0, 0.0]) < 1e-9, "{copy:?}");
    }

    #[test]
    fn copy_repeats_each_pair_of_targets_until_enter_as_rhino_does() {
        let mut doc = selected_line();
        let processor = run(
            &mut doc,
            &[
                "orient", "copy", "0,0", "2,0", "5,5", "5,9", "8,0", "10,0", "",
            ],
        );
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
        // The second copy comes from the original, not from the first copy.
        let second = doc.state().objects[2].curve().unwrap().sample().unwrap();
        assert!(gap(second[0], [8.0, 0.0, 0.0]) < 1e-9, "{second:?}");
        assert!(gap(second[1], [10.0, 0.0, 0.0]) < 1e-9, "{second:?}");
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn escape_keeps_the_copies_orient_has_made() {
        let mut doc = selected_line();
        let mut processor = run(&mut doc, &["orient", "copy", "0,0", "2,0", "5,5", "5,9"]);
        assert!(processor.is_running());
        processor.cancel(&mut doc);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn scale_1d_stretches_only_along_the_reference_line() {
        let mut doc = upright_line();
        run(
            &mut doc,
            &["orient", "scale", "1D", "0,0", "2,0", "5,5", "5,9"],
        );
        let found = ends(&doc);
        assert!(gap(found[0], [5.0, 5.0, 0.0]) < 1e-9, "{found:?}");
        assert!(gap(found[1], [4.0, 5.0, 0.0]) < 1e-9, "{found:?}");
    }

    #[test]
    fn scale_3d_stretches_evenly_by_the_distance_ratio() {
        let mut doc = upright_line();
        run(
            &mut doc,
            &["orient", "scale", "3D", "0,0", "2,0", "5,5", "5,9"],
        );
        let found = ends(&doc);
        assert!(gap(found[0], [5.0, 5.0, 0.0]) < 1e-9, "{found:?}");
        assert!(gap(found[1], [3.0, 5.0, 0.0]) < 1e-9, "{found:?}");
    }

    #[test]
    fn scale_asks_for_its_choice_each_time() {
        // Typing `Scale` asks for the choice each time, as Rhino does: `No` turns scaling off, so
        // the line is only moved and turned and its end lands at (4, 5), not at (3, 5) as 3D gives.
        let mut doc = upright_line();
        run(
            &mut doc,
            &[
                "orient", "scale", "3D", "scale", "No", "0,0", "2,0", "5,5", "5,9",
            ],
        );
        let found = ends(&doc);
        assert!(gap(found[1], [4.0, 5.0, 0.0]) < 1e-9, "{found:?}");
    }

    #[test]
    fn enter_at_the_scale_choice_keeps_the_scaling() {
        // As in Rhino, Enter at `Scale <3D>` keeps 3D, so the line stretches evenly as before.
        let mut doc = upright_line();
        run(
            &mut doc,
            &[
                "orient", "scale", "3D", "scale", "", "0,0", "2,0", "5,5", "5,9",
            ],
        );
        let found = ends(&doc);
        assert!(gap(found[1], [3.0, 5.0, 0.0]) < 1e-9, "{found:?}");
    }
}
