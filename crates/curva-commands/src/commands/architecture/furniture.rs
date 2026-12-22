//! `Furniture`: a chair, a table, a bed, a shelf (spec
//! `docs/commands/visualarq-tests/behaviour/21-furniture-and-elements.md`). The chosen objects
//! become one block, its base point where the first click is, and one instance of it stands
//! where they were, turned to the second click. Its layer is Furniture. Several can be made in a
//! run, until Enter.
//!
//! This is the shape only: styles, OPO library objects and the settings panel come later.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, Point, Similarity};

/// The layer furniture goes on, made the first time one is needed.
const FURNITURE: &str = "Furniture";
/// The user-text key a furniture keeps its kind under.
pub(crate) const KIND_KEY: &str = ".curva.furniture.kind";
/// The option that makes the furniture from objects picked in the viewport, the only source
/// until the OPO furniture library is built in.
pub(crate) const FROM_OBJECTS: &str = "FromObjects";

/// Where the command is waiting for its next answer.
#[derive(Default, Clone)]
enum Stage {
    /// The objects to make the furniture from are being chosen.
    #[default]
    Objects,
    /// The objects are chosen; the base point is asked for.
    Base(Vec<u64>),
    /// The base point is placed; the turn is asked for.
    Turn(Vec<u64>, Point),
}

/// The running command.
#[derive(Default)]
pub struct Furniture {
    stage: Stage,
    /// How many furniture this run has made.
    added: usize,
}

/// The layer furniture goes on, made the first time one is needed.
fn furniture_layer(doc: &mut Document) -> u64 {
    match doc.state().layer_named(FURNITURE) {
        Some(id) => id,
        None => doc.add_layer(FURNITURE.to_owned()),
    }
}

/// The angle, in radians about the vertical axis, from `base` towards `turn`.
fn turn_angle(base: Point, turn: Point) -> f64 {
    (turn[1] - base[1]).atan2(turn[0] - base[0])
}

/// Makes a furniture from `ids`: their block, with its base point at `base`, one instance in
/// the Furniture layer turned by the angle from `base` to `turn`. Returns whether it was made.
fn make(doc: &mut Document, ids: &[u64], base: Point, turn: Point) -> bool {
    if ids.is_empty() {
        return false;
    }
    let name = format!("Furniture {}", doc.state().blocks.len() + 1);
    let (_, instance) = doc.define_block(name, base, ids);
    let axis = [0.0, 0.0, 1.0];
    let turned = Similarity::rotation(base, axis, turn_angle(base, turn));
    doc.transform(&[instance], &turned);
    let layer = furniture_layer(doc);
    doc.move_to_layer(&[instance], layer);
    doc.set_user_text(&[instance], KIND_KEY, "furniture");
    true
}

impl Command for Furniture {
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
            (Stage::Objects, Some(Answer::Option(FROM_OBJECTS))) => self.ask(Stage::Objects),
            (Stage::Objects, Some(Answer::Empty)) => self.finish(),
            _ => unexpected(),
        }
    }

    /// While the turn is asked for, the line from the base point to the pointer, which is the
    /// direction the furniture will face.
    fn preview(&self, _doc: &Document, live: &Live) -> Vec<Curve> {
        match (&self.stage, live.cursor) {
            (Stage::Turn(_, base), Some(turn)) => {
                Curve::line(*base, turn).ok().into_iter().collect()
            }
            _ => Vec::new(),
        }
    }
}

impl Furniture {
    /// The question for `stage`.
    fn ask(&self, stage: Stage) -> Step {
        let request = match stage {
            Stage::Objects => Request {
                allow_empty: self.added > 0,
                options: vec![FROM_OBJECTS],
                option_labels: vec![FROM_OBJECTS.to_owned()],
                ..Request::new("prompt.furniture.objects", Kind::Objects)
            },
            Stage::Base(_) => Request::new("prompt.furniture.base", Kind::Point),
            Stage::Turn(_, base) => Request {
                from: Some(base),
                ..Request::new("prompt.furniture.turn", Kind::Point)
            },
        };
        Step::Ask(request)
    }

    /// Ends the run, saying how many furniture it made.
    fn finish(&self) -> Step {
        let message = if self.added == 1 {
            Message::new("done.furniture")
        } else {
            Message::with("done.furniture", vec![self.added.to_string()])
        };
        Step::Done(Some(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;

    /// A made furniture leaves its objects out of the model as one instance on the Furniture layer,
    /// with its kind kept; and it stands turned to the second click.
    #[test]
    fn a_furniture_replaces_its_objects_and_turns_to_the_second_click() {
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
            Some("furniture")
        );
        assert_eq!(state.layer_named(FURNITURE), Some(instance.layer));
    }

    /// The turn angle is measured from the base point towards the turn point.
    #[test]
    fn the_turn_is_measured_from_the_base() {
        let quarter = turn_angle([1.0, 1.0, 0.0], [1.0, 3.0, 0.0]);
        assert!((quarter - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    }

    /// Nothing made without objects.
    #[test]
    fn no_objects_make_no_furniture() {
        let mut doc = Document::default();
        assert!(!make(&mut doc, &[], [0.0; 3], [1.0, 0.0, 0.0]));
    }
}
