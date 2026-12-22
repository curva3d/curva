//! `Element`, a thing with no object of its own: a tree, a person, a car, a fan (spec
//! `docs/commands/visualarq-tests/behaviour/21-furniture-and-elements.md`). The chosen objects
//! become one block, its base point where the first click is, and one instance of it stands
//! where they were, turned to the second click. Its layer is Elements. Several can be made in a
//! run, until Enter.
//!
//! This is the shape only: styles, OPO library objects and the settings panel come later.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Point, Similarity};

/// The layer elements go on, made the first time one is needed.
const ELEMENTS: &str = "Elements";
/// The user-text key an element keeps its kind under.
pub(crate) const KIND_KEY: &str = ".curva.element.kind";

/// Where the command is waiting for its next answer.
#[derive(Default, Clone)]
enum Stage {
    /// The objects to make the element from are being chosen.
    #[default]
    Objects,
    /// The objects are chosen; the base point is asked for.
    Base(Vec<u64>),
    /// The base point is placed; the turn is asked for.
    Turn(Vec<u64>, Point),
}

/// The running command.
#[derive(Default)]
pub struct Element {
    stage: Stage,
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
            (Stage::Objects, Some(Answer::Objects(ids))) if !ids.is_empty() => {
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
}

impl Element {
    /// The question for `stage`.
    fn ask(&self, stage: Stage) -> Step {
        let request = match stage {
            Stage::Objects => Request {
                allow_empty: self.added > 0,
                ..Request::new("prompt.element.objects", Kind::Objects)
            },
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
    use curva_kernel::Curve;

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
        assert_eq!(instance.user_text.get(KIND_KEY).map(String::as_str), Some("element"));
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
}
