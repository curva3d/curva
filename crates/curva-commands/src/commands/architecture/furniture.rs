//! `Furniture`: a chair, a table, a bed, a shelf (spec
//! `docs/commands/visualarq-tests/behaviour/21-furniture-and-elements.md`). The chosen objects
//! become one block, its base point where the first click is, and one instance of it stands
//! where they were, turned to the second click. Its layer is Furniture. Several can be made in a
//! run, until Enter.
//!
//! A piece can also come from OPO's furniture library (`Library`: bed, chair, desk, shelving,
//! sofa, storage or table). That piece is an OPO object of its type, with its base point and turn
//! as inputs, so it keeps its kind and values, shows them in Properties, and is built again when
//! they change. Its sizes are the library's defaults, which are not yet checked.
//!
//! This is the shape only: styles, the settings panel and the plan drawings come later.

use crate::commands::{base_outline, turn_outline, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_architecture::furniture::{BASE_POINT, TURN_POINT};
use curva_document::Document;
use curva_document::opo::{OpoObject, OpoType};
use curva_kernel::{Curve, Point, Similarity};
use std::sync::Arc;

/// The layer furniture goes on, made the first time one is needed.
const FURNITURE: &str = "Furniture";
/// The user-text key a furniture keeps its kind under.
pub(crate) const KIND_KEY: &str = ".curva.furniture.kind";
/// The option that makes the furniture from objects picked in the viewport.
pub(crate) const FROM_OBJECTS: &str = "FromObjects";
/// The option that makes the furniture from a library object, named in the next answer.
pub(crate) const LIBRARY: &str = "Library";

/// Where the command is waiting for its next answer.
#[derive(Default, Clone)]
enum Stage {
    /// The objects to make the furniture from are being chosen.
    #[default]
    Objects,
    /// The library object's name is being typed.
    Library,
    /// The objects are chosen; the base point is asked for.
    Base(Vec<u64>),
    /// The base point is placed; the turn is asked for.
    Turn(Vec<u64>, Point),
}

/// The running command.
#[derive(Default)]
pub struct Furniture {
    stage: Stage,
    /// The library type being placed, from its base point on.
    library: Option<&'static str>,
    /// How many furniture this run has made.
    added: usize,
    /// What the next prompt says about the last answer: a piece made, or a name not in the library.
    note: Option<Message>,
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

/// Makes a library piece of type `key`: an OPO object with its base point and turn as inputs, in
/// the Furniture layer. Its type is kept in the document the first time it is used.
fn make_library(doc: &mut Document, key: &'static str, base: Point, turn: Point) -> bool {
    let Some(bytes) = curva_architecture::furniture::type_file(key) else {
        return false;
    };
    if doc.opo_type(key).is_none() {
        doc.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    let object = OpoObject::new(key)
        .with_input(BASE_POINT, vec![base])
        .with_input(TURN_POINT, vec![turn]);
    let id = doc.add_opo(object);
    let layer = furniture_layer(doc);
    doc.move_to_layer(&[id], layer);
    doc.set_user_text(&[id], KIND_KEY, "furniture");
    true
}

impl Command for Furniture {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        self.note = None;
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
                let key = self.library.take();
                let made = match key {
                    Some(key) => make_library(doc, key, base, turn),
                    None => make(doc, &ids, base, turn),
                };
                if made {
                    self.added += 1;
                    // Built now, as a command's own refresh would: the run goes on, so no refresh
                    // comes when it ends until Enter.
                    doc.refresh_history();
                    let piece = match key {
                        Some(key) => key.trim_start_matches("furniture-").to_owned(),
                        None => "piece from the objects".to_owned(),
                    };
                    self.note = Some(Message::with("prompt.furniture.made", vec![piece]));
                } else {
                    self.note = Some(Message::new("prompt.furniture.not_made"));
                }
                self.stage = Stage::Objects;
                self.ask(self.stage.clone())
            }
            (Stage::Objects, Some(Answer::Option(FROM_OBJECTS))) => self.ask(Stage::Objects),
            (Stage::Objects, Some(Answer::Option(LIBRARY))) => {
                self.stage = Stage::Library;
                self.ask(self.stage.clone())
            }
            (Stage::Library, Some(Answer::Path(word))) => {
                match curva_architecture::furniture::key_named(&word) {
                    Some(key) => {
                        self.library = Some(key);
                        self.stage = Stage::Base(Vec::new());
                        self.ask(self.stage.clone())
                    }
                    // Not a library object: asked again.
                    None => {
                        self.note = Some(Message::with("prompt.furniture.unknown", vec![word]));
                        self.ask(Stage::Library)
                    }
                }
            }
            (Stage::Objects, Some(Answer::Empty)) => self.finish(),
            _ => unexpected(),
        }
    }

    /// While the base is asked for, the chosen objects' outline with its middle at the pointer, or
    /// a library piece's box there. While the turn is asked for, the outline (or the box) turned
    /// about the base, and the line from the base point to the pointer, which is the direction the
    /// furniture will face.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        match (&self.stage, self.library) {
            (Stage::Base(ids), Some(key)) if ids.is_empty() => piece_box_at(doc, key, at, None),
            (Stage::Turn(ids, base), Some(key)) if ids.is_empty() => {
                piece_box_at(doc, key, *base, Some(at))
            }
            (Stage::Base(ids), _) => base_outline(doc, ids, at),
            (Stage::Turn(ids, base), _) => turn_outline(doc, ids, *base, at),
            _ => Vec::new(),
        }
    }
}

/// The box of library piece `key` at its default sizes, from its base point at the origin, as its
/// four corners in plan; None when the type cannot be made.
fn piece_box(doc: &Document, key: &str) -> Option<[Point; 4]> {
    let unit = doc.state().unit.millimetres();
    let bodies = curva_architecture::furniture::solids_of(key, &Default::default(), unit).ok()?;
    let (low, high) =
        bodies
            .iter()
            .filter_map(|body| body.bounds().ok())
            .reduce(|(lo, hi), (a, b)| {
                (
                    std::array::from_fn(|i| lo[i].min(a[i])),
                    std::array::from_fn(|i| hi[i].max(b[i])),
                )
            })?;
    Some([
        [low[0], low[1], 0.0],
        [high[0], low[1], 0.0],
        [high[0], high[1], 0.0],
        [low[0], high[1], 0.0],
    ])
}

/// A library piece's box for a preview: at `base` alone it is the piece's plan outline there; with
/// a turn it is turned about `base` to `turn`, as `make_library` turns the piece, with the line to
/// the pointer.
fn piece_box_at(doc: &Document, key: &str, base: Point, turn: Option<Point>) -> Vec<Curve> {
    let Some(corners) = piece_box(doc, key) else {
        return Vec::new();
    };
    let placed: Vec<Point> = corners
        .iter()
        .map(|c| [base[0] + c[0], base[1] + c[1], base[2] + c[2]])
        .collect();
    let Some(at) = turn else {
        return Curve::polyline(placed, true).ok().into_iter().collect();
    };
    let angle = (at[1] - base[1]).atan2(at[0] - base[0]);
    let turned = Similarity::rotation(base, [0.0, 0.0, 1.0], angle);
    let mut shown: Vec<Curve> = Curve::polyline(placed, true)
        .ok()
        .map(|outline| outline.mapped(&turned))
        .into_iter()
        .collect();
    shown.extend(Curve::line(base, at).ok());
    shown
}

impl Furniture {
    /// The question for `stage`.
    fn ask(&self, stage: Stage) -> Step {
        let request = match stage {
            Stage::Objects => Request {
                allow_empty: self.added > 0,
                options: vec![FROM_OBJECTS, LIBRARY],
                option_labels: vec![FROM_OBJECTS.to_owned(), LIBRARY.to_owned()],
                prompt: self
                    .note
                    .clone()
                    .unwrap_or_else(|| Message::new("prompt.furniture.objects")),
                ..Request::new("prompt.furniture.objects", Kind::Objects)
            },
            Stage::Library => Request {
                prompt: self
                    .note
                    .clone()
                    .unwrap_or_else(|| Message::new("prompt.furniture.library")),
                ..Request::new("prompt.furniture.library", Kind::Path)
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

    /// A library piece is an OPO object of its type, in the Furniture layer, with its kind kept.
    #[test]
    fn a_library_piece_is_an_opo_object_of_its_type() {
        let mut doc = Document::default();
        assert!(make_library(
            &mut doc,
            "furniture-chair",
            [1000.0, 2000.0, 0.0],
            [1000.0, 3000.0, 0.0]
        ));
        let object = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Opo(object) => Some((object.clone(), o.layer, o.user_text.clone())),
                _ => None,
            })
            .expect("one OPO object");
        assert_eq!(object.0.opo_type, "furniture-chair");
        assert_eq!(object.0.inputs[BASE_POINT], vec![[1000.0, 2000.0, 0.0]]);
        assert_eq!(
            object.2.get(KIND_KEY).map(String::as_str),
            Some("furniture")
        );
        assert_eq!(doc.state().layer_named(FURNITURE), Some(object.1));
        assert!(doc.opo_type("furniture-chair").is_some());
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

    /// A library piece shows its box at the pointer before its base: the box's first corner, moved
    /// by the pointer, is one of the points drawn.
    #[test]
    fn a_library_piece_shows_its_box_at_the_pointer_before_its_base() {
        let key =
            curva_architecture::furniture::key_named(curva_architecture::furniture::names()[0])
                .expect("a library piece");
        let doc = Document::default();
        let corners = piece_box(&doc, key).expect("a box");
        let shown = piece_box_at(&doc, key, [3.0, 7.0, 0.0], None);
        assert_eq!(shown.len(), 1);
        let first = [3.0 + corners[0][0], 7.0 + corners[0][1], 0.0];
        let drawn: Vec<Point> = shown
            .iter()
            .flat_map(|curve| curve.sample().unwrap())
            .collect();
        assert!(
            drawn
                .iter()
                .any(|p| (0..3).all(|i| (p[i] - first[i]).abs() < 1e-6))
        );
    }
}
