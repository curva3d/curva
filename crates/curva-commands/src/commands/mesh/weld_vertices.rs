//! Rhino 8's `WeldVertices` (#847), on `curva-mesh`'s `weld_picked.rs`: the faces round each
//! picked mesh point join along their edges there, so the place becomes one point and the edges
//! leaving it are welded too. As measured in Rhino 8 on 6 December 2026: the prompt is "Select
//! mesh or SubD vertices to weld", with no options and no other step; any point at a place welds
//! the whole place; the mesh changes in place, and nothing is said when done. Curva takes mesh
//! points only.

use super::dup_edges::picked_parts;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::{MeshPart, Shape};
use curva_mesh::Mesh;

/// Rhino's `WeldVertices`: joins the faces round mesh points.
#[derive(Default)]
pub struct WeldVertices;

impl Recipe for WeldVertices {
    const NAME: &'static str = "weldvertices";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_points("prompt.weldvertices.vertices")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // The points picked on each mesh, the meshes in the order first picked.
        let mut picked: Vec<(u64, &Mesh, Vec<u32>)> = Vec::new();
        for (id, mesh, part) in picked_parts(cx) {
            let MeshPart::Point(v) = part else {
                continue;
            };
            match picked.iter_mut().find(|(i, ..)| *i == id) {
                Some((.., points)) => points.push(v),
                None => picked.push((id, mesh, vec![v])),
            }
        }
        if picked.is_empty() {
            return Err(Message::new("error.weldvertices_none"));
        }
        let mut made = Made::default();
        for (id, mesh, points) in picked {
            let welded = mesh
                .with_vertices_welded(&points)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if welded != *mesh {
                made.replace.push((id, Shape::Mesh(welded)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_mesh::Mesh;

    /// A 2 × 2 grid of unit quads with every face on points of its own, and its id.
    fn grid_apart(doc: &mut Document) -> u64 {
        let mut points = Vec::new();
        let mut faces = Vec::new();
        for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let start = u32::try_from(points.len()).unwrap();
            points.extend([[i, j, 0.0], [i + 1.0, j, 0.0], [i + 1.0, j + 1.0, 0.0]]);
            points.push([i, j + 1.0, 0.0]);
            faces.push([start, start + 1, start + 2, start + 3]);
        }
        doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    #[test]
    fn the_middle_of_a_grid_apart_welds_as_in_rhino() {
        // Rhino 8: picking face 0's corner at the middle welds the grid whole: 16 points
        // become 9, the faces keep their order.
        let mut doc = Document::default();
        let id = grid_apart(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Point(2))]);
        run(&mut doc, &["weldvertices", ""]);
        let faces: Vec<&[u32]> = mesh(&doc, id).faces().collect();
        let rhino: [&[u32]; 4] = [&[0, 1, 4, 5], &[1, 2, 3, 4], &[5, 4, 8, 6], &[4, 3, 7, 8]];
        assert_eq!(faces, rhino);
        assert_eq!(mesh(&doc, id).vertex_count(), 9);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn picks_without_a_point_are_refused() {
        let mut doc = Document::default();
        let id = grid_apart(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Face(0))]);
        let processor = run(&mut doc, &["weldvertices", ""]);
        assert_eq!(mesh(&doc, id).vertex_count(), 16);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("Choose mesh vertices to weld.")),
            "{:?}",
            processor.log()
        );
    }
}
