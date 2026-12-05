//! Rhino 8's `SwapMeshEdge` (#847), on `curva-mesh`'s `mesh_swap_edge.rs`: the edge between two
//! triangles gives way to the one between their other corners. Measured on 5 December 2026: the
//! mesh changes in place, and Rhino says nothing when done, nor does this. Rhino asks for one
//! edge; this takes several and swaps them in the order picked.

use super::dup_edges::picked_edges;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::Mesh;

/// Rhino's `SwapMeshEdge`: swaps the edge between two triangles.
#[derive(Default)]
pub struct SwapMeshEdge;

impl Recipe for SwapMeshEdge {
    const NAME: &'static str = "swapmeshedge";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts("prompt.swapmeshedge.edge")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // Each mesh as swapped so far.
        let mut meshes: Vec<(u64, Mesh)> = Vec::new();
        for (id, mesh, a, b) in picked_edges(cx) {
            let at = meshes.iter().position(|(i, _)| *i == id);
            let current = at.map_or(mesh, |k| &meshes[k].1);
            let Some(swapped) = current.with_edge_swapped(a, b) else {
                continue;
            };
            match at {
                Some(k) => meshes[k].1 = swapped,
                None => meshes.push((id, swapped)),
            }
        }
        if meshes.is_empty() {
            return Err(Message::new("error.swapmeshedge_none"));
        }
        Ok(Made {
            replace: meshes
                .into_iter()
                .map(|(id, mesh)| (id, Shape::Mesh(mesh)))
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

    /// A 2 × 2 grid of unit quads, each split into two triangles along its diagonal from the
    /// lowest-numbered point, and its id.
    fn grid(doc: &mut Document) -> u64 {
        let points = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        let faces: Vec<Vec<u32>> = [0, 1, 3, 4]
            .iter()
            .flat_map(|&a| [vec![a, a + 1, a + 4], vec![a, a + 4, a + 3]])
            .collect();
        doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
    }

    fn faces(doc: &Document, id: u64) -> Vec<Vec<u32>> {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        let Shape::Mesh(mesh) = &object.shape else {
            panic!("a mesh")
        };
        mesh.faces().map(<[u32]>::to_vec).collect()
    }

    #[test]
    fn the_edge_between_two_triangles_swaps_in_place() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(0, 4))]);
        run(&mut doc, &["swapmeshedge", ""]);
        // As Rhino 8 swaps: the two faces keep their places, the others stay as they were.
        let swapped = faces(&doc, id);
        assert_eq!(swapped[..2], [vec![0, 1, 3], vec![4, 3, 1]]);
        assert_eq!(swapped[2], [1, 2, 5]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn two_edges_swap_in_the_order_picked() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(0, 4)), (id, MeshPart::edge(8, 4))]);
        run(&mut doc, &["swapmeshedge", ""]);
        let swapped = faces(&doc, id);
        assert_eq!(swapped[..2], [vec![0, 1, 3], vec![4, 3, 1]]);
        assert_eq!(swapped[6..], [vec![4, 5, 7], vec![8, 7, 5]]);
    }

    #[test]
    fn an_edge_on_the_border_is_refused() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        let before = faces(&doc, id);
        doc.select_mesh_parts(&[(id, MeshPart::edge(0, 1))]);
        run(&mut doc, &["swapmeshedge", ""]);
        assert_eq!(faces(&doc, id), before);
    }
}
