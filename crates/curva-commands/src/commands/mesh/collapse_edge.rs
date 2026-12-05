//! Rhino 8's `CollapseMeshEdge` (#847), on `curva-mesh`'s `mesh_collapse_edge.rs`: an edge shrinks
//! to one of its two points. Measured on 5 December 2026: the mesh changes in place, and Rhino says
//! nothing when done (apart from a stray "Output mesh is invalid." where faces on the edge went);
//! nor does this. It refuses the last face as Rhino does, with Rhino's message. Rhino asks for one
//! edge; this takes several and collapses them in the order picked.

use super::dup_edges::picked_edges;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::{CollapseRefusal, Mesh};

/// Rhino's `CollapseMeshEdge`: shrinks a mesh edge to one of its points.
#[derive(Default)]
pub struct CollapseMeshEdge;

impl Recipe for CollapseMeshEdge {
    const NAME: &'static str = "collapsemeshedge";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts("prompt.collapsemeshedge.edge")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // Each mesh as collapsed so far, with what each of its first points is numbered now.
        let mut meshes: Vec<(u64, Mesh, Vec<Option<u32>>)> = Vec::new();
        let mut last_face = false;
        for (id, mesh, a, b) in picked_edges(cx) {
            let at = meshes.iter().position(|(i, ..)| *i == id);
            let (current, a, b) = match at {
                Some(k) => {
                    let (_, current, number) = &meshes[k];
                    let now = |v: u32| number.get(v as usize).copied().flatten();
                    let (Some(a), Some(b)) = (now(a), now(b)) else {
                        continue;
                    };
                    (current, a, b)
                }
                None => (mesh, a, b),
            };
            let (collapsed, step) = match current.with_edge_collapsed(a, b) {
                Ok(done) => done,
                Err(refusal) => {
                    last_face |= refusal == CollapseRefusal::LastFace;
                    continue;
                }
            };
            match at {
                Some(k) => {
                    for n in &mut meshes[k].2 {
                        *n = n.and_then(|n| step[n as usize]);
                    }
                    meshes[k].1 = collapsed;
                }
                None => meshes.push((id, collapsed, step)),
            }
        }
        if meshes.is_empty() {
            return Err(Message::new(if last_face {
                "error.collapsemeshedge_last"
            } else {
                "error.collapsemeshedge_none"
            }));
        }
        Ok(Made {
            replace: meshes
                .into_iter()
                .map(|(id, mesh, _)| (id, Shape::Mesh(mesh)))
                .collect(),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_mesh::Mesh;

    /// A 2 × 2 grid of unit quads, and its id.
    fn grid(doc: &mut Document) -> u64 {
        let points = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        let faces: Vec<Vec<u32>> = [0, 1, 3, 4]
            .iter()
            .map(|&a| vec![a, a + 1, a + 4, a + 3])
            .collect();
        doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        let Shape::Mesh(mesh) = &object.shape else {
            panic!("a mesh")
        };
        mesh
    }

    fn faces(doc: &Document, id: u64) -> Vec<Vec<u32>> {
        mesh(doc, id).faces().map(<[u32]>::to_vec).collect()
    }

    #[test]
    fn an_edge_collapses_in_place() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(1, 4))]);
        run(&mut doc, &["collapsemeshedge", ""]);
        // As Rhino 8 collapses it: the border end stays, the quads on the edge become triangles.
        let after: [&[u32]; 4] = [&[3, 0, 1], &[2, 4, 1], &[3, 1, 6, 5], &[1, 4, 7, 6]];
        assert_eq!(faces(&doc, id), after);
        assert_eq!(mesh(&doc, id).vertex_count(), 8);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn two_edges_collapse_in_the_order_picked() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(1, 4)), (id, MeshPart::edge(7, 8))]);
        run(&mut doc, &["collapsemeshedge", ""]);
        // The second edge, numbered 6-7 after the first collapse, still finds its points.
        let after: [&[u32]; 4] = [&[3, 0, 1], &[2, 4, 1], &[3, 1, 6, 5], &[1, 4, 6]];
        assert_eq!(faces(&doc, id), after);
        assert_eq!(mesh(&doc, id).vertex_count(), 7);
    }

    #[test]
    fn the_last_face_is_refused_with_rhinos_message() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let id = doc.add_shape(Shape::Mesh(Mesh::new(points, &[vec![0, 1, 2]]).unwrap()));
        doc.select_mesh_parts(&[(id, MeshPart::edge(0, 1))]);
        let processor = run(&mut doc, &["collapsemeshedge", ""]);
        assert_eq!(faces(&doc, id), [[0, 1, 2]]);
        let said = processor.log().iter();
        assert!(
            said.clone()
                .any(|l| l.contains("Cannot collapse last mesh face.")),
            "{:?}",
            said.collect::<Vec<_>>()
        );
    }
}
