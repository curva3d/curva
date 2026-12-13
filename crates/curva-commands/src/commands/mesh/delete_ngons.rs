//! DeleteMeshNgons, as Rhino 8 has it (`rhino-reference.md`): the chosen meshes keep their faces
//! and points, and their n-gons stop being grouped. The work is `Mesh::without_ngons` in
//! `curva-mesh`, where it is measured. A mesh with no n-gons is left as it was, and nothing is
//! said when done.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;

/// Rhino's `DeleteMeshNgons`: the chosen meshes lose their n-gon grouping, in place.
#[derive(Default)]
pub struct DeleteMeshNgons;

impl Recipe for DeleteMeshNgons {
    const NAME: &'static str = "deletemeshngons";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.deletemeshngons.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let mut made = Made::default();
        for (id, mesh) in found {
            let fixed = mesh.without_ngons();
            if fixed != *mesh {
                made.replace.push((id, Shape::Mesh(fixed)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::Mesh;

    /// One face of five corners: an n-gon.
    fn pentagon() -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.5, 1.0, 0.0],
                [0.5, 1.5, 0.0],
                [-0.5, 1.0, 0.0],
            ],
            &[vec![0u32, 1, 2, 3, 4]][..],
        )
        .unwrap()
    }

    /// One quad, which has no n-gon.
    fn quad() -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            &[vec![0u32, 1, 2, 3]][..],
        )
        .unwrap()
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    /// The mesh Rhino 8 was measured on: a triangle, a quad, a pentagon and a hexagon (the last two
    /// as n-gons), 18 points in all.
    fn measured_mesh() -> Mesh {
        let mut points = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (cx, n) in [(0.0_f64, 3_u32), (20.0, 4), (40.0, 5), (60.0, 6)] {
            let base = u32::try_from(points.len()).unwrap();
            for k in 0..n {
                let a = 2.0 * std::f64::consts::PI * f64::from(k) / f64::from(n);
                points.push([cx + 5.0 * a.cos(), 5.0 * a.sin(), 0.0]);
            }
            faces.push((base..base + n).collect());
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn an_ngon_becomes_triangles_in_place() {
        let mut doc = Document::default();
        let before = pentagon();
        let id = doc.add_shape(Shape::Mesh(before.clone()));
        doc.select(&[id]);
        run(&mut doc, &["deletemeshngons"]);
        assert_eq!(doc.state().objects.len(), 1);
        let after = mesh(&doc, id);
        // Rhino 8 (measured): the 3 triangles and the 5 points stay; only the n-gon goes.
        assert_eq!(after.vertices(), before.vertices());
        assert_eq!(after.face_count(), 3);
        assert!(after.faces().all(|f| f.len() == 3));
    }

    #[test]
    fn the_measured_mesh_keeps_its_faces_and_points() {
        let mut doc = Document::default();
        let before = measured_mesh();
        let id = doc.add_shape(Shape::Mesh(before.clone()));
        doc.select(&[id]);
        run(&mut doc, &["deletemeshngons"]);
        // Rhino 8 (measured): all 18 points stay, and so do its 9 faces, 8 triangles and 1 quad;
        // only the two n-gon records go. Curva's pentagon and hexagon are one face each, so they
        // become the triangles Rhino already had.
        let after = mesh(&doc, id);
        assert_eq!(after.vertices(), before.vertices());
        let sizes: Vec<usize> = after.faces().map(|f| f.len()).collect();
        assert_eq!(sizes.len(), 9);
        assert_eq!(sizes.iter().filter(|&&n| n == 3).count(), 8);
        assert_eq!(sizes.iter().filter(|&&n| n == 4).count(), 1);
    }

    #[test]
    fn a_chosen_mesh_without_ngons_is_left_as_it_was() {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(quad()));
        doc.select(&[id]);
        run(&mut doc, &["deletemeshngons"]);
        assert_eq!(mesh(&doc, id), &quad());
    }

    #[test]
    fn only_the_chosen_meshes_change() {
        let mut doc = Document::default();
        let chosen = doc.add_shape(Shape::Mesh(pentagon()));
        let left = doc.add_shape(Shape::Mesh(pentagon()));
        doc.select(&[chosen]);
        run(&mut doc, &["deletemeshngons"]);
        assert_eq!(mesh(&doc, chosen).face_count(), 3);
        assert_eq!(mesh(&doc, left), &pentagon());
    }

    #[test]
    fn undo_brings_the_ngon_back() {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(pentagon()));
        doc.select(&[id]);
        run(&mut doc, &["deletemeshngons"]);
        run(&mut doc, &["undo"]);
        assert_eq!(mesh(&doc, id), &pentagon());
    }
}
