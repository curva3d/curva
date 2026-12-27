//! Rhino's `Crease` and `RemoveCrease` for SubDs: the picked cage edges made sharp, or smooth
//! again. Measured in Rhino 8 (RhinoCommon picks, Enter, 21 November 2026): only edges count (a
//! picked face changes nothing), a crease's ends become darts, and the message counts the SubDs
//! changed ("Added creases to 1 object.", "Removed creases from 2 objects.").
//!
//! On meshes, measured on 6 December 2026, Crease is UnweldEdge with ModifyNormals on (even when
//! UnweldEdge's own ModifyNormals is off) and RemoveCrease is WeldEdge, with the same messages.

use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use curva_document::{MeshPart, Shape};
use std::collections::BTreeMap;

/// `Crease` when `ADD`, else `RemoveCrease`.
#[derive(Default)]
pub struct Creasing<const ADD: bool>;

/// Rhino's `Crease`.
pub type Crease = Creasing<true>;
/// Rhino's `RemoveCrease`.
pub type RemoveCrease = Creasing<false>;

impl<const ADD: bool> Recipe for Creasing<ADD> {
    const NAME: &'static str = if ADD { "crease" } else { "removecrease" };

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts(if ADD {
            "prompt.crease.edges"
        } else {
            "prompt.removecrease.edges"
        })]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut picked: BTreeMap<u64, Vec<[u32; 2]>> = BTreeMap::new();
        if let Some(Value::MeshParts(parts)) = cx.values.first() {
            for &(id, part) in parts {
                if let MeshPart::Edge(a, b) = part {
                    picked.entry(id).or_default().push([a, b]);
                }
            }
        }
        let mut made = Made::default();
        let mut skipped = 0;
        let mut first_error: Option<String> = None;
        for (id, edges) in picked {
            let Some(object) = cx.doc.state().objects.iter().find(|o| o.id == id) else {
                continue;
            };
            if let Some(mesh) = object.shape.mesh() {
                let changed = if ADD {
                    mesh.with_edges_unwelded(&edges, true)
                } else {
                    mesh.with_edges_welded(&edges)
                };
                match changed {
                    Ok(changed) => made.replace.push((id, Shape::Mesh(changed))),
                    // Kept, and reported below, rather than dropped without a word.
                    Err(error) => {
                        skipped += 1;
                        first_error.get_or_insert(error.to_string());
                    }
                }
                continue;
            }
            let Some(subd) = object.shape.subd() else {
                continue;
            };
            let changed = if ADD {
                subd.clone().with_creases(&edges)
            } else {
                subd.clone().without_creases(&edges)
            };
            made.replace.push((id, Shape::SubD(changed)));
        }
        let count = made.replace.len();
        if count == 0 {
            return match first_error {
                Some(error) => Err(Message::with("error.geometry", vec![error])),
                None => Err(Message::new("error.crease_none")),
            };
        }
        if skipped > 0 {
            made.message = Some(Message::with(
                "done.crease_skipped",
                vec![count.to_string(), skipped.to_string()],
            ));
            return Ok(made);
        }
        let key = match (ADD, count) {
            (true, 1) => "done.crease_one",
            (true, _) => "done.crease",
            (false, 1) => "done.removecrease_one",
            (false, _) => "done.removecrease",
        };
        made.message = Some(Message::with(key, vec![count.to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_mesh::{Attribute, Frame, Mesh, SubD, VertexTag};

    fn subd_box(doc: &mut Document) -> u64 {
        doc.add_shape(Shape::SubD(SubD::subd_box(
            &Frame::world(),
            [4.0; 3],
            [2, 2, 2],
        )))
    }

    fn subd(doc: &Document, id: u64) -> SubD {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.subd().unwrap().clone()
    }

    /// The first edge of the cage's first face.
    fn first_edge(subd: &SubD) -> (u32, u32) {
        let face = subd.cage().faces().next().unwrap().to_vec();
        (face[0], face[1])
    }

    #[test]
    fn crease_then_remove_crease_as_in_rhino() {
        // Rhino 8: one picked edge becomes a crease and its ends darts; RemoveCrease makes it
        // smooth again.
        let mut doc = Document::default();
        let id = subd_box(&mut doc);
        let (a, b) = first_edge(&subd(&doc, id));
        doc.select_mesh_parts(&[(id, MeshPart::edge(a, b))]);
        run(&mut doc, &["crease", ""]);
        let creased = subd(&doc, id);
        assert!(creased.sharpness(a, b).is_crease());
        assert_eq!(creased.vertex_tag(a), VertexTag::Dart);
        assert_eq!(creased.vertex_tag(b), VertexTag::Dart);
        doc.select_mesh_parts(&[(id, MeshPart::edge(a, b))]);
        run(&mut doc, &["removecrease", ""]);
        let smooth = subd(&doc, id);
        assert!(!smooth.sharpness(a, b).is_crease());
        assert_eq!(smooth.vertex_tag(a), VertexTag::Smooth);
    }

    #[test]
    fn a_picked_face_changes_nothing_as_in_rhino() {
        let mut doc = Document::default();
        let id = subd_box(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Face(0))]);
        run(&mut doc, &["crease", ""]);
        let after = subd(&doc, id);
        assert_eq!(after.creases().count(), 0);
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    #[test]
    fn a_mesh_creases_and_comes_back_as_in_rhino() {
        // Rhino 8, on two unit quads folded upright along a shared edge: Crease parts them
        // there as UnweldEdge does, each side with its face's normal, and RemoveCrease welds
        // them back as WeldEdge does.
        let mut doc = Document::default();
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        ];
        let fold = Mesh::new(points, &[[0, 1, 2, 3], [1, 4, 5, 2]]).unwrap();
        let id = doc.add_shape(Shape::Mesh(fold.with_rebuilt_normals()));
        doc.select_mesh_parts(&[(id, MeshPart::edge(1, 2))]);
        let processor = run(&mut doc, &["crease", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l == "Added creases to 1 object.")
        );
        let faces: Vec<&[u32]> = mesh(&doc, id).faces().collect();
        assert_eq!(faces, [&[0, 4, 7, 1][..], &[5, 2, 3, 6]]);
        let Attribute::PerVertex(normals) = mesh(&doc, id).normals() else {
            panic!("one normal per point");
        };
        assert_eq!(
            normals[4..8],
            [
                [0.0, 0.0, 1.0],
                [-1.0, 0.0, 0.0],
                [-1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0]
            ]
        );
        doc.select_mesh_parts(&[(id, MeshPart::edge(4, 7))]);
        let processor = run(&mut doc, &["removecrease", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l == "Removed creases from 1 object.")
        );
        assert_eq!(mesh(&doc, id).vertex_count(), 6);
    }
}
