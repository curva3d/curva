//! `Element`, a thing with no object of its own: a tree, a person, a car, a fan (spec
//! `docs/commands/visualarq-tests/behaviour/21-furniture-and-elements.md`). The chosen objects
//! become one block, and one instance of it stands where they were, turned to the second click.
//! Its layer is Elements. Several can be made in a run, until Enter.
//!
//! `Alignment` sets which point of the objects' outline from above sits on the position: the
//! block's own base point (the first click, the default), or one of nine points of the outline's
//! box (corners, middles of the sides, centre). Sizes (`Scale`) and styles come later.

use crate::commands::edit::support::{bounds_of, middle};
use crate::commands::{ghosts, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, Point, Similarity, sub};

/// The layer elements go on, made the first time one is needed.
const ELEMENTS: &str = "Elements";
/// The user-text key an element keeps its kind under.
pub(crate) const KIND_KEY: &str = ".curva.element.kind";
/// The option that sets the alignment.
pub(crate) const ALIGNMENT: &str = "Alignment";

/// Where along each axis of the outline's box a point sits, as a fraction from its low end:
/// 0 at the low side, 0.5 at the middle, 1 at the high side. Named as the spec names them.
const ALIGNMENTS: &[(&str, [f64; 2])] = &[
    ("BottomLeft", [0.0, 0.0]),
    ("BottomCentre", [0.5, 0.0]),
    ("BottomRight", [1.0, 0.0]),
    ("MiddleLeft", [0.0, 0.5]),
    ("Centre", [0.5, 0.5]),
    ("MiddleRight", [1.0, 0.5]),
    ("TopLeft", [0.0, 1.0]),
    ("TopCentre", [0.5, 1.0]),
    ("TopRight", [1.0, 1.0]),
];

/// Where the command is waiting for its next answer.
#[derive(Default, Clone)]
enum Stage {
    /// The objects to make the element from are being chosen.
    #[default]
    Objects,
    /// The alignment is being typed.
    Alignment,
    /// The objects are chosen; the base point is asked for.
    Base(Vec<u64>),
    /// The base point is placed; the turn is asked for.
    Turn(Vec<u64>, Point),
}

/// The running command.
#[derive(Default)]
pub struct Element {
    stage: Stage,
    /// The outline point to place, as its name, or `None` for the block's base point.
    alignment: Option<&'static str>,
    /// How many elements this run has made.
    added: usize,
}

/// The layer elements go on, made the first time one is needed.
fn elements_layer(doc: &mut Document) -> u64 {
    match doc.state().layer_named(ELEMENTS) {
        Some(id) => id,
        None => doc.add_layer(ELEMENTS.to_owned()),
    }
}

/// The angle, in radians about the vertical axis, from `base` towards `turn`.
fn turn_angle(base: Point, turn: Point) -> f64 {
    (turn[1] - base[1]).atan2(turn[0] - base[0])
}

/// The alignment a typed name stands for, if it is one of the nine.
fn alignment_named(word: &str) -> Option<&'static str> {
    ALIGNMENTS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(word.trim()))
        .map(|(name, _)| *name)
}

/// The point of the outline of `ids` seen from above that `alignment` names, with its height at
/// the bottom of the objects. `None` if none of them has bounds.
fn aligned_point(doc: &Document, ids: &[u64], alignment: &str) -> Option<Point> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for object in doc.state().objects.iter().filter(|o| ids.contains(&o.id)) {
        if let Some((a, b)) = object.shape.bounds() {
            for axis in 0..3 {
                lo[axis] = lo[axis].min(a[axis]);
                hi[axis] = hi[axis].max(b[axis]);
            }
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let (_, [fx, fy]) = ALIGNMENTS.iter().find(|(name, _)| *name == alignment)?;
    Some([
        lo[0] + (hi[0] - lo[0]) * fx,
        lo[1] + (hi[1] - lo[1]) * fy,
        lo[2],
    ])
}

/// Makes an element from `ids`: their block, with its base point at `base`, one instance in
/// the Elements layer turned by the angle from `base` to `turn`. Returns whether it was made.
fn make(doc: &mut Document, ids: &[u64], base: Point, turn: Point) -> bool {
    if ids.is_empty() {
        return false;
    }
    let name = format!("Element {}", doc.state().blocks.len() + 1);
    let (_, instance) = doc.define_block(name, base, ids);
    let axis = [0.0, 0.0, 1.0];
    let turned = Similarity::rotation(base, axis, turn_angle(base, turn));
    doc.transform(&[instance], &turned);
    let layer = elements_layer(doc);
    doc.move_to_layer(&[instance], layer);
    doc.set_user_text(&[instance], KIND_KEY, "element");
    true
}

impl Command for Element {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let stage = self.stage.clone();
        match (stage, answer) {
            (stage, None) => self.ask(stage),
            (Stage::Objects, Some(Answer::Option(ALIGNMENT))) => {
                self.stage = Stage::Alignment;
                self.ask(self.stage.clone())
            }
            (Stage::Alignment, Some(Answer::Path(word))) => {
                self.alignment = if word.trim().eq_ignore_ascii_case("Base") {
                    None
                } else {
                    alignment_named(&word)
                };
                self.stage = Stage::Objects;
                self.ask(self.stage.clone())
            }
            (Stage::Objects, Some(Answer::Objects(ids))) if !ids.is_empty() => {
                if let Some(name) = self.alignment {
                    if let Some(base) = aligned_point(doc, &ids, name) {
                        self.stage = Stage::Turn(ids, base);
                        return self.ask(self.stage.clone());
                    }
                }
                self.stage = Stage::Base(ids);
                self.ask(self.stage.clone())
            }
            (Stage::Base(ids), Some(Answer::Point(base))) => {
                self.stage = Stage::Turn(ids, base);
                self.ask(self.stage.clone())
            }
            (Stage::Turn(ids, base), Some(Answer::Point(turn))) => {
                if make(doc, &ids, base, turn) {
                    self.added += 1;
                }
                self.stage = Stage::Objects;
                self.ask(self.stage.clone())
            }
            (Stage::Objects, Some(Answer::Empty)) => self.finish(),
            _ => unexpected(),
        }
    }

    /// While the base is asked for, the chosen objects' outline with its middle at the pointer.
    /// While the turn is asked for, the outline turned about the base as `make` turns it, and the
    /// line from the base point to the pointer, which is the direction the element will face.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        match &self.stage {
            Stage::Base(ids) => match centre_of(doc, ids) {
                Some(centre) => {
                    let by = sub(at, centre);
                    ghosts(doc, ids, |curve| curve.translated(by))
                }
                None => Vec::new(),
            },
            Stage::Turn(ids, base) => {
                let turned = Similarity::rotation(*base, [0.0, 0.0, 1.0], turn_angle(*base, at));
                let mut shown = ghosts(doc, ids, |curve| curve.mapped(&turned));
                shown.extend(Curve::line(*base, at).ok());
                shown
            }
            _ => Vec::new(),
        }
    }
}

/// The middle of the chosen objects' extent, which the base outline is centred on.
fn centre_of(doc: &Document, ids: &[u64]) -> Option<Point> {
    let (low, high) = doc
        .state()
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .filter_map(|object| bounds_of(doc, object))
        .reduce(|(lo, hi), (a, b)| {
            (
                std::array::from_fn(|i| lo[i].min(a[i])),
                std::array::from_fn(|i| hi[i].max(b[i])),
            )
        })?;
    Some(middle((low, high)))
}

impl Element {
    /// The question for `stage`.
    fn ask(&self, stage: Stage) -> Step {
        let request = match stage {
            Stage::Objects => Request {
                allow_empty: self.added > 0,
                options: vec![ALIGNMENT],
                option_labels: vec![format!("{ALIGNMENT}={}", self.alignment.unwrap_or("Base"))],
                ..Request::new("prompt.element.objects", Kind::Objects)
            },
            Stage::Alignment => Request::new("prompt.element.alignment", Kind::Path),
            Stage::Base(_) => Request::new("prompt.element.base", Kind::Point),
            Stage::Turn(_, base) => Request {
                from: Some(base),
                ..Request::new("prompt.element.turn", Kind::Point)
            },
        };
        Step::Ask(request)
    }

    /// Ends the run, saying how many elements it made.
    fn finish(&self) -> Step {
        let message = if self.added == 1 {
            Message::new("done.element")
        } else {
            Message::with("done.elements", vec![self.added.to_string()])
        };
        Step::Done(Some(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;

    /// A made element leaves its objects out of the model as one instance on the Elements layer,
    /// with its kind kept; and it stands turned to the second click.
    #[test]
    fn an_element_replaces_its_objects_and_turns_to_the_second_click() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [2.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([2.0, 0.0, 0.0], [2.0, 2.0, 0.0]).unwrap());
        assert!(make(&mut doc, &[a, b], [0.0; 3], [0.0, 1.0, 0.0]));
        let state = doc.state();
        assert!(state.objects.iter().all(|o| o.id != a && o.id != b));
        let instance = state
            .objects
            .iter()
            .find(|o| matches!(o.shape, Shape::Instance(_)))
            .expect("one instance");
        assert_eq!(
            instance.user_text.get(KIND_KEY).map(String::as_str),
            Some("element")
        );
        assert_eq!(state.layer_named(ELEMENTS), Some(instance.layer));
    }

    /// The turn angle is measured from the base point towards the turn point.
    #[test]
    fn the_turn_is_measured_from_the_base() {
        let quarter = turn_angle([1.0, 1.0, 0.0], [1.0, 3.0, 0.0]);
        assert!((quarter - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    }

    /// Nothing made without objects.
    #[test]
    fn no_objects_make_no_element() {
        let mut doc = Document::default();
        assert!(!make(&mut doc, &[], [0.0; 3], [1.0, 0.0, 0.0]));
    }

    /// The nine names are found whatever their case, and anything else is not one.
    #[test]
    fn alignment_names_are_the_nine_points() {
        assert_eq!(alignment_named("topcentre"), Some("TopCentre"));
        assert_eq!(alignment_named(" Centre "), Some("Centre"));
        assert_eq!(alignment_named("Middle"), None);
        assert_eq!(ALIGNMENTS.len(), 9);
    }

    /// The centre of a 4 × 2 box, and its top right corner, from its outline seen from above.
    #[test]
    fn an_alignment_picks_a_point_of_the_outline_box() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0, 0.0, 0.0], [4.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([4.0, 2.0, 0.0], [0.0, 2.0, 0.0]).unwrap());
        assert_eq!(
            aligned_point(&doc, &[a, b], "Centre"),
            Some([2.0, 1.0, 0.0])
        );
        assert_eq!(
            aligned_point(&doc, &[a, b], "TopRight"),
            Some([4.0, 2.0, 0.0])
        );
        assert_eq!(aligned_point(&doc, &[], "Centre"), None);
    }
}
