//! Rhino 8's `UnweldVertex` (#847), on `curva-mesh`'s `mesh_unweld_vertex.rs`: every face round
//! each picked mesh point gets a point of its own there, so the faces part at those points only.
//! As measured in Rhino 8 on 6 December 2026: the prompt is "Select polygon mesh or SubD vertices
//! to unweld ( ModifyNormals=Yes )", with no other step; ModifyNormals is remembered, and without
//! it the new points keep the old point's normal; the mesh changes in place, and nothing is said
//! when done. Curva takes mesh points only.

use super::dup_edges::picked_parts;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::{MeshPart, Shape};
use curva_mesh::Mesh;

const MODIFY_NORMALS: &str = "ModifyNormals";

/// Rhino's `UnweldVertex`: parts the faces round mesh points.
#[derive(Default)]
pub struct UnweldVertex;

impl Recipe for UnweldVertex {
    const NAME: &'static str = "unweldvertex";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(MODIFY_NORMALS, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_points("prompt.unweldvertex.vertices")]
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
            return Err(Message::new("error.unweldvertex_none"));
        }
        let mut made = Made::default();
        for (id, mesh, points) in picked {
            let unwelded = mesh
                .with_vertices_unwelded(&points, cx.toggle(MODIFY_NORMALS))
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if unwelded != *mesh {
                made.replace.push((id, Shape::Mesh(unwelded)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_mesh::{Attribute, Mesh};

    /// A welded 2 × 2 grid of unit quads, and its id.
    fn grid(doc: &mut Document) -> u64 {
        let points = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        let faces = [[0, 1, 4, 3], [1, 2, 5, 4], [3, 4, 7, 6], [4, 5, 8, 7]];
        doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    fn faces(doc: &Document, id: u64) -> Vec<Vec<u32>> {
        mesh(doc, id).faces().map(<[u32]>::to_vec).collect()
    }

    #[test]
    fn a_point_comes_apart_in_place_as_in_rhino() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Point(4))]);
        run(&mut doc, &["unweldvertex", ""]);
        // As Rhino 8 parted it: the middle goes, and its four faces get points 8 to 11 of their
        // own there, in the order Rhino goes round it.
        let after: [&[u32]; 4] = [&[0, 1, 10, 3], &[1, 2, 4, 11], &[3, 9, 6, 5], &[8, 4, 7, 6]];
        assert_eq!(faces(&doc, id), after);
        assert_eq!(mesh(&doc, id).vertex_count(), 12);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn without_modify_normals_new_points_keep_the_old_normal() {
        let mut doc = Document::default();
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ];
        let normals = vec![[0.6, 0.0, 0.8]; 6];
        let fold = Mesh::new(points, &[[0, 1, 4, 3], [1, 2, 5, 4]])
            .unwrap()
            .with_normals(Attribute::PerVertex(normals))
            .unwrap();
        let id = doc.add_shape(Shape::Mesh(fold));
        doc.select_mesh_parts(&[(id, MeshPart::Point(1))]);
        run(&mut doc, &["unweldvertex", "ModifyNormals", ""]);
        assert_eq!(mesh(&doc, id).vertex_count(), 7);
        let Attribute::PerVertex(normals) = mesh(&doc, id).normals() else {
            panic!("normals per point")
        };
        assert!(normals.iter().all(|&n| n == [0.6, 0.0, 0.8]));
    }

    #[test]
    fn picks_without_a_point_are_refused() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Face(0))]);
        let processor = run(&mut doc, &["unweldvertex", ""]);
        assert_eq!(mesh(&doc, id).vertex_count(), 9);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("Choose mesh vertices to unweld.")),
            "{:?}",
            processor.log()
        );
    }
}
