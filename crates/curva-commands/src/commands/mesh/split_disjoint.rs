//! Rhino 8's `SplitDisjointMesh` (#847), on `curva-mesh`'s `mesh_disjoint.rs`: each chosen mesh
//! becomes its pieces that share no edge, on its layer. One of a single piece stays as it is. As
//! measured in Rhino 8, the message counts every mesh chosen and only the pieces made.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Derived, Edit, Made, Recipe, StepDef};
use curva_document::Shape;

/// The recipe.
#[derive(Default)]
pub struct SplitDisjointMesh;

impl Recipe for SplitDisjointMesh {
    const NAME: &'static str = "splitdisjointmesh";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.splitdisjointmesh.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let chosen = found.len();
        let mut made = Made::default();
        for (id, mesh) in found {
            let pieces = mesh.disjoint_pieces();
            if pieces.len() < 2 {
                continue;
            }
            made.remove.push(id);
            made.derived.extend(pieces.into_iter().map(|piece| Derived {
                shape: Shape::Mesh(piece),
                from: id,
                history: None,
            }));
        }
        if made.remove.is_empty() {
            return Err(Message::new("error.splitdisjointmesh_none"));
        }
        made.edits.push(Edit::SelectPieces);
        made.message = Some(Message::with(
            "done.splitdisjointmesh",
            vec![chosen.to_string(), made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Frame, Mesh};

    fn box_at(x: f64) -> Mesh {
        let frame = Frame {
            origin: [x, 0.0, 0.0],
            ..Frame::world()
        };
        Mesh::mesh_box(&frame, [1.0; 3], [1; 3])
    }

    #[test]
    fn two_boxes_in_one_mesh_come_apart_whole_and_undo_in_one_step() {
        let mut doc = Document::default();
        let joined = Mesh::joined(&[&box_at(0.0), &box_at(5.0)]).unwrap();
        let id = doc.add_shape(Shape::Mesh(joined));
        doc.rename(&[id], "Named");
        doc.set_colour(&[id], Some([1.0, 0.0, 0.0]));
        doc.set_user_text(&[id], "k", "v");
        doc.select(&[id]);
        run(&mut doc, &["splitdisjointmesh"]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 2);
        for object in objects {
            assert_ne!(object.id, id);
            assert_eq!(object.shape.mesh().unwrap().face_count(), 6);
            assert_eq!(object.name, "Named");
            assert_eq!(object.colour, Some([1.0, 0.0, 0.0]));
            assert_eq!(object.user_text.get("k").map(String::as_str), Some("v"));
        }
        run(&mut doc, &["undo"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn the_pieces_are_left_selected_as_in_rhino() {
        // Measured in Rhino 8 (curva3d/curva#869): the pieces come out selected.
        let mut doc = Document::default();
        let joined = Mesh::joined(&[&box_at(0.0), &box_at(5.0)]).unwrap();
        let id = doc.add_shape(Shape::Mesh(joined));
        doc.select(&[id]);
        run(&mut doc, &["splitdisjointmesh"]);
        let mut pieces: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut chosen = doc.selection();
        pieces.sort_unstable();
        chosen.sort_unstable();
        assert_eq!(pieces.len(), 2);
        assert_eq!(chosen, pieces);
    }

    #[test]
    fn a_mesh_of_one_piece_stays_as_it_is() {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(box_at(0.0)));
        doc.select(&[id]);
        run(&mut doc, &["splitdisjointmesh"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.state().objects[0].id, id);
    }
}
