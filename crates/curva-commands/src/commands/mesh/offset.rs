//! Rhino 8's `OffsetMesh` (#847), on `curva-mesh`'s `mesh_offset.rs`. As measured in Rhino 8:
//! the prompt is "Offset distance <1.000>" with `AverageNormals`, `FlipAll`, `DeleteInput`,
//! `Solid`, `BothSides` and `AllowDisjoint` (all off at first). Each mesh gives a copy on its
//! layer, and the original stays unless `DeleteInput` is on; a distance of 0 makes nothing.
//! - `Solid`: one closed mesh between the copy and the original (both sides with `BothSides`).
//! - `BothSides`: a copy each way.
//! - `AllowDisjoint`: the copy and the original in one mesh (the two copies with `BothSides`).
//!
//! `FlipAll` turns the side for this run, as Rhino's does. Rhino's `SetBasePoint`,
//! `UserSelectedDirection`, `Flip` (one mesh of several) and `DynamicPreview` are not here yet.

use super::check::meshes;
use crate::Message;
use crate::commands::arguments::number;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::{Mesh, OffsetDirection};

const AVERAGE: &str = "AverageNormals";
const FLIP_ALL: &str = "FlipAll";
const DELETE_INPUT: &str = "DeleteInput";
const SOLID: &str = "Solid";
const BOTH_SIDES: &str = "BothSides";
const ALLOW_DISJOINT: &str = "AllowDisjoint";

/// The meshes OffsetMesh makes from `mesh`, in Rhino's order, at `distance` (not 0).
fn offsets(cx: &Context<'_>, mesh: &Mesh, distance: f64) -> Result<Vec<Mesh>, Message> {
    let how = if cx.toggle(AVERAGE) {
        OffsetDirection::Average
    } else {
        OffsetDirection::VertexNormals
    };
    let both = cx.toggle(BOTH_SIDES);
    let geometry = |e: curva_mesh::MeshError| Message::with("error.geometry", vec![e.to_string()]);
    if cx.toggle(SOLID) {
        let (first, second) = if both {
            (-distance, distance)
        } else {
            (distance, 0.0)
        };
        return Ok(vec![
            mesh.offset_solid(first, second, how).map_err(geometry)?,
        ]);
    }
    let copy = mesh.offset(distance, how);
    let made = match (both, cx.toggle(ALLOW_DISJOINT)) {
        (false, false) => vec![copy],
        (false, true) => vec![Mesh::joined(&[&copy, mesh]).map_err(geometry)?],
        (true, false) => vec![mesh.offset(-distance, how), copy],
        (true, true) => {
            let other = mesh.offset(-distance, how);
            vec![Mesh::joined(&[&copy, &other]).map_err(geometry)?]
        }
    };
    Ok(made)
}

/// The recipe.
#[derive(Default)]
pub struct OffsetMesh;

impl Recipe for OffsetMesh {
    const NAME: &'static str = "offsetmesh";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(AVERAGE, false),
        OptionDef::toggle(FLIP_ALL, false),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::toggle(SOLID, false),
        OptionDef::toggle(BOTH_SIDES, false),
        OptionDef::toggle(ALLOW_DISJOINT, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.offsetmesh.objects").offering(&[])];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::number("prompt.offsetmesh.distance").remembered_length("Distance", 1.0),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.values.len() < 2 {
            return Ok(Made::default());
        }
        let mut distance = number(cx, 1)
            .or_else(|| cx.doc.remembered_length("offsetmesh.distance"))
            .unwrap_or(1.0);
        if distance == 0.0 {
            return Ok(Made::default());
        }
        if cx.toggle(FLIP_ALL) {
            distance = -distance;
        }
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let mut made = Made::default();
        for (id, mesh) in found {
            for shape in offsets(cx, mesh, distance)? {
                made.derived.push(Derived {
                    shape: Shape::Mesh(shape),
                    from: id,
                    history: None,
                });
            }
            if cx.toggle(DELETE_INPUT) {
                made.remove.push(id);
            }
        }
        made.message = Some(Message::with(
            "done.offsetmesh",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Frame, Mesh};

    /// Rhino's measuring plane: 10 × 10 in 2 × 2 quads, selected.
    fn plane_doc() -> Document {
        let mut doc = Document::default();
        let plane = Mesh::mesh_plane(&Frame::world(), [10.0, 10.0], [2, 2]);
        let id = doc.add_shape(Shape::Mesh(plane));
        doc.select(&[id]);
        doc
    }

    fn mesh(doc: &Document, i: usize) -> &Mesh {
        doc.state().objects[i].shape.mesh().unwrap()
    }

    fn heights(m: &Mesh) -> (f64, f64) {
        let z = m.vertices().iter().map(|p| p[2]);
        (
            z.clone().fold(f64::MAX, f64::min),
            z.fold(f64::MIN, f64::max),
        )
    }

    #[test]
    fn a_plane_is_copied_up_by_the_distance_and_stays_as_in_rhino() {
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", ""]);
        assert_eq!(doc.state().objects.len(), 2);
        let copy = mesh(&doc, 1);
        assert_eq!((copy.vertex_count(), copy.face_count()), (9, 4));
        assert_eq!(heights(copy), (1.0, 1.0));
    }

    #[test]
    fn the_copy_is_previewed_while_the_distance_is_typed() {
        let mut doc = plane_doc();
        let processor = run(&mut doc, &["offsetmesh"]);
        assert!(!processor.preview(&doc, None, "3").is_empty());
    }

    #[test]
    fn flip_all_and_a_negative_distance_go_down() {
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "FlipAll", "2"]);
        assert_eq!(heights(mesh(&doc, 1)), (-2.0, -2.0));
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "-2"]);
        assert_eq!(heights(mesh(&doc, 1)), (-2.0, -2.0));
    }

    #[test]
    fn solid_makes_rhinos_closed_slab() {
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "Solid", "1"]);
        let solid = mesh(&doc, 1);
        assert_eq!((solid.vertex_count(), solid.face_count()), (50, 16));
        assert!(solid.is_closed());
        assert!((solid.volume().unwrap() - 100.0).abs() < 1e-9);
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "Solid", "BothSides", "1"]);
        assert!((mesh(&doc, 1).volume().unwrap() - 200.0).abs() < 1e-9);
        assert_eq!(heights(mesh(&doc, 1)), (-1.0, 1.0));
    }

    #[test]
    fn both_sides_and_allow_disjoint_as_in_rhino() {
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "BothSides", "1"]);
        assert_eq!(doc.state().objects.len(), 3);
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "AllowDisjoint", "1"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(mesh(&doc, 1).vertex_count(), 18);
        assert_eq!(heights(mesh(&doc, 1)), (0.0, 1.0));
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "BothSides", "AllowDisjoint", "1"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(heights(mesh(&doc, 1)), (-1.0, 1.0));
    }

    #[test]
    fn delete_input_takes_the_mesh_away_and_zero_makes_nothing() {
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "DeleteInput", "1"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(heights(mesh(&doc, 0)), (1.0, 1.0));
        let mut doc = plane_doc();
        run(&mut doc, &["offsetmesh", "0"]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
