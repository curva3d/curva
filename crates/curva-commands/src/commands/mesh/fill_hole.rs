//! Rhino 8's `FillMeshHole` (#847), on `curva-mesh`'s `mesh_hole_fill.rs`: a picked edge on a hole
//! fills that hole. Measured on 5 December 2026: with `JoinMesh` on (Rhino's default) the filling
//! joins the mesh; with it off, the filling is a mesh of its own on the mesh's layer and the mesh
//! stays as it was. Rhino says nothing when done, and nor does this. Rhino asks for one edge; this
//! takes several and fills each one's hole, once however many of its edges are picked.

use super::dup_edges::picked_edges;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::Mesh;

const JOIN_MESH: &str = "JoinMesh";

/// Rhino's `FillMeshHole`: a picked edge on a hole fills that hole only.
#[derive(Default)]
pub struct FillMeshHole;

impl Recipe for FillMeshHole {
    const NAME: &'static str = "fillmeshhole";
    // Rhino 8's option and its starting value, measured.
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(JOIN_MESH, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts("prompt.fillmeshhole.edge").offering(&[JOIN_MESH])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let join = cx.toggle(JOIN_MESH);
        let mut made = Made::default();
        // Each mesh as filled so far, and whether it changed: two edges of one hole fill it once.
        let mut meshes: Vec<(u64, Mesh, bool)> = Vec::new();
        let mut filled = false;
        for (id, mesh, a, b) in picked_edges(cx) {
            let at = meshes
                .iter()
                .position(|(i, ..)| *i == id)
                .unwrap_or_else(|| {
                    meshes.push((id, mesh.clone(), false));
                    meshes.len() - 1
                });
            let current = &meshes[at].1;
            let Some(whole) = current.with_hole_filled(a, b) else {
                continue;
            };
            if !join && let Some(alone) = current.hole_filling_mesh(a, b) {
                made.derived.push(Derived {
                    shape: Shape::Mesh(alone),
                    from: id,
                    history: None,
                });
            }
            meshes[at] = (id, whole, true);
            filled = true;
        }
        if !filled {
            return Err(Message::new("error.fillmeshhole_none"));
        }
        if join {
            made.replace = meshes
                .into_iter()
                .filter(|(.., changed)| *changed)
                .map(|(id, mesh, _)| (id, Shape::Mesh(mesh)))
                .collect();
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_mesh::Mesh;

    /// A 3 × 3 grid of unit quads without its middle face, and its id.
    fn holed(doc: &mut Document) -> u64 {
        let points = (0..16)
            .map(|k| [f64::from(k % 4), f64::from(k / 4), 0.0])
            .collect();
        let faces: Vec<Vec<u32>> = (0..3)
            .flat_map(|j| (0..3).map(move |i| (i, j)))
            .filter(|&ij| ij != (1, 1))
            .map(|(i, j)| {
                let a = j * 4 + i;
                vec![a, a + 1, a + 5, a + 4]
            })
            .collect();
        doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
    }

    /// Each mesh's point and face counts, fewest points first.
    fn counts(doc: &Document) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Mesh(m) => Some((m.vertex_count(), m.face_count())),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn a_hole_edge_fills_that_hole_in_the_mesh() {
        let mut doc = Document::default();
        let id = holed(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(5, 6)), (id, MeshPart::edge(9, 10))]);
        run(&mut doc, &["fillmeshhole", ""]);
        // 20 points and 10 faces, as Rhino 8 gives for one of these edges: two edges of one hole
        // fill it once.
        assert_eq!(counts(&doc), [(20, 10)]);
    }

    #[test]
    fn join_mesh_off_adds_the_filling_as_a_mesh_of_its_own() {
        let mut doc = Document::default();
        let id = holed(&mut doc);
        doc.remember("fillmeshhole.joinmesh", 0.0);
        doc.select_mesh_parts(&[(id, MeshPart::edge(5, 6))]);
        run(&mut doc, &["fillmeshhole", ""]);
        // Rhino 8: the filling has 5 points (the first again at the end) and 2 faces; the mesh
        // stays as it was.
        assert_eq!(counts(&doc), [(5, 2), (16, 8)]);
    }

    #[test]
    fn an_edge_inside_fills_nothing() {
        let mut doc = Document::default();
        let id = holed(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(1, 5))]);
        run(&mut doc, &["fillmeshhole", ""]);
        assert_eq!(counts(&doc), [(16, 8)]);
    }
}
