//! A mesh-parts step that takes one part (`StepDef::mesh_parts(..).one()`), as Rhino 8's
//! SwapMeshEdge takes one edge (#936): one part picked beforehand answers it at once, two or more
//! are let go of and it asks again, and a pick of more than one asks again.

use super::*;
use curva_document::{MeshPart, MeshPick};
use curva_mesh::{Frame, Mesh};

/// One mesh part, or several; it makes nothing, and fails with the number of parts it was given,
/// so a test can see what answered the step.
#[derive(Default)]
struct Parts<const ONE: bool, const FACES: bool>;

impl<const ONE: bool, const FACES: bool> Recipe for Parts<ONE, FACES> {
    const NAME: &'static str = "partstest";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let step = if FACES {
            StepDef::mesh_faces("prompt.swapmeshedge.edge")
        } else {
            StepDef::mesh_parts("prompt.swapmeshedge.edge")
        };
        vec![if ONE { step.one() } else { step }]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let count = match cx.values.first() {
            Some(Value::MeshParts(parts)) => parts.len(),
            _ => 0,
        };
        Err(Message::with("error.needs_input", vec![count.to_string()]))
    }
}

/// A step that takes one part.
type One = Parts<true, false>;
/// A step that takes any number of parts.
type Several = Parts<false, false>;
/// A step that takes one face.
type OneFace = Parts<true, true>;

/// A mesh box and three of its parts: a point, an edge and a face.
fn mesh(doc: &mut Document) -> [MeshPick; 3] {
    let id = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
        &Frame::world(),
        [1.0; 3],
        [1, 1, 1],
    )));
    [
        (id, MeshPart::Point(0)),
        (id, MeshPart::edge(0, 1)),
        (id, MeshPart::Face(2)),
    ]
}

/// How many parts reached `make`, when the step was answered.
fn made_from(step: &Step) -> Option<String> {
    match step {
        Step::Failed(message) => message.args.first().cloned(),
        _ => None,
    }
}

#[test]
fn one_part_picked_beforehand_answers_a_one_part_step_at_once() {
    let mut doc = Document::default();
    let [_, edge, _] = mesh(&mut doc);
    doc.select_mesh_parts(&[edge]);
    let mut command = RecipeCommand::<One>::default();
    let step = command.step(&mut doc, None);
    assert_eq!(made_from(&step).as_deref(), Some("1"));
}

#[test]
fn two_parts_picked_beforehand_are_let_go_of_and_a_one_part_step_asks() {
    let mut doc = Document::default();
    let [point, edge, _] = mesh(&mut doc);
    doc.select_mesh_parts(&[point, edge]);
    let mut command = RecipeCommand::<One>::default();
    let Step::Ask(request) = command.step(&mut doc, None) else {
        panic!("expected a question");
    };
    assert_eq!(request.kind, Kind::MeshParts);
    assert!(doc.mesh_part_selection().is_empty());
}

#[test]
fn picking_two_parts_at_a_one_part_step_asks_again_and_one_answers_it() {
    let mut doc = Document::default();
    let [point, edge, _] = mesh(&mut doc);
    let mut command = RecipeCommand::<One>::default();
    assert!(matches!(command.step(&mut doc, None), Step::Ask(_)));
    let again = command.step(&mut doc, Some(Answer::MeshParts(vec![point, edge])));
    let Step::Ask(request) = again else {
        panic!("expected the step asked again");
    };
    assert_eq!(request.kind, Kind::MeshParts);
    let step = command.step(&mut doc, Some(Answer::MeshParts(vec![edge])));
    assert_eq!(made_from(&step).as_deref(), Some("1"));
}

#[test]
fn a_step_that_takes_several_parts_still_takes_them_all() {
    let mut doc = Document::default();
    let [point, edge, face] = mesh(&mut doc);
    // Picked beforehand, they wait for Enter as before, and stay picked.
    doc.select_mesh_parts(&[point, edge]);
    let mut command = RecipeCommand::<Several>::default();
    assert!(matches!(command.step(&mut doc, None), Step::Ask(_)));
    assert_eq!(doc.mesh_part_selection(), vec![point, edge]);
    let step = command.step(&mut doc, Some(Answer::MeshParts(vec![point, edge, face])));
    assert_eq!(made_from(&step).as_deref(), Some("3"));
}

#[test]
fn picking_nothing_at_a_one_part_step_asks_again() {
    let mut doc = Document::default();
    mesh(&mut doc);
    let mut command = RecipeCommand::<One>::default();
    assert!(matches!(command.step(&mut doc, None), Step::Ask(_)));
    let again = command.step(&mut doc, Some(Answer::MeshParts(Vec::new())));
    assert!(matches!(again, Step::Ask(_)));
}

#[test]
fn a_one_face_step_counts_only_the_faces_picked_beforehand() {
    let mut doc = Document::default();
    let [point, edge, face] = mesh(&mut doc);
    // A point, an edge and one face: the face alone answers, as the step takes faces only.
    doc.select_mesh_parts(&[point, edge, face]);
    let mut command = RecipeCommand::<OneFace>::default();
    let step = command.step(&mut doc, None);
    assert_eq!(made_from(&step).as_deref(), Some("1"));
}
