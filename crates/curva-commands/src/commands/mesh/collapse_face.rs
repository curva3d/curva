//! Rhino 8's `CollapseMeshFace` (#847), on `curva-mesh`'s `mesh_collapse_face.rs`: a face's
//! points go into one of them, as Rhino's help describes. Rhino's own command, measured on
//! 5 December 2026, leaves one point out and an invalid mesh; Curva joins them all (decided on
//! 6 December 2026, as for CollapseMeshEdge). The mesh changes in place, and nothing is said when
//! done, as in Rhino. The last face is refused with Rhino's message. Rhino asks for one face; this
//! takes several and collapses them in the order picked, skipping a face that already went.

use super::dup_edges::picked_parts;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::{MeshPart, Shape};
use curva_mesh::{CollapseRefusal, Mesh};
use std::collections::BTreeSet;

/// Rhino's `CollapseMeshFace`: shrinks a mesh face to one of its points.
#[derive(Default)]
pub struct CollapseMeshFace;

/// Where face `face` of `mesh` is in `now`, whose points are numbered by `number`: the face with
/// the same corners, though some went into one, or nothing once it went.
fn face_now(mesh: &Mesh, face: u32, now: &Mesh, number: &[Option<u32>]) -> Option<usize> {
    let corners = mesh.faces().nth(face as usize)?;
    let wanted: BTreeSet<u32> = corners
        .iter()
        .map(|&c| number.get(c as usize).copied().flatten())
        .collect::<Option<_>>()?;
    now.faces()
        .position(|f| f.iter().copied().collect::<BTreeSet<u32>>() == wanted)
}

impl Recipe for CollapseMeshFace {
    const NAME: &'static str = "collapsemeshface";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts("prompt.collapsemeshface.face")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // Each mesh as collapsed so far, with what each of its first points is numbered now.
        let mut meshes: Vec<(u64, Mesh, Vec<Option<u32>>)> = Vec::new();
        let mut last_face = false;
        let picked = picked_parts(cx)
            .into_iter()
            .filter_map(|(id, mesh, part)| match part {
                MeshPart::Face(f) => Some((id, mesh, f)),
                _ => None,
            });
        for (id, mesh, f) in picked {
            let at = meshes.iter().position(|(i, ..)| *i == id);
            let (current, face) = match at {
                Some(k) => {
                    let (_, current, number) = &meshes[k];
                    let Some(face) = face_now(mesh, f, current, number) else {
                        continue;
                    };
                    (current, face)
                }
                None => (mesh, f as usize),
            };
            let (collapsed, step) = match current.with_face_collapsed(face) {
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
                "error.collapsemeshface_none"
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
    use curva_mesh::{Mesh, Point};

    /// A 3 × 3 grid of unit quads, and its id.
    fn grid(doc: &mut Document) -> u64 {
        let points: Vec<Point> = (0..16)
            .map(|k| [f64::from(k % 4), f64::from(k / 4), 0.0])
            .collect();
        let faces: Vec<Vec<u32>> = [0, 1, 2, 4, 5, 6, 8, 9, 10]
            .iter()
            .map(|&a| vec![a, a + 1, a + 5, a + 4])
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

    fn said(processor: &crate::Processor, message: &str) -> bool {
        processor.log().iter().any(|l| l.contains(message))
    }

    #[test]
    fn a_face_collapses_in_place_into_one_point() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Face(4))]);
        run(&mut doc, &["collapsemeshface", ""]);
        // The middle face (5, 6, 10, 9) goes into its last corner, 9, now 7, which stays where it
        // was; the faces round it become triangles.
        let after: [&[u32]; 8] = [
            &[0, 1, 7, 4],
            &[1, 2, 7],
            &[2, 3, 5, 7],
            &[6, 4, 7],
            &[5, 8, 7],
            &[6, 7, 10, 9],
            &[11, 10, 7],
            &[7, 8, 12, 11],
        ];
        assert_eq!(faces(&doc, id), after);
        assert_eq!(mesh(&doc, id).vertices()[7], [1.0, 2.0, 0.0]);
        assert_eq!(mesh(&doc, id).vertex_count(), 13);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn faces_collapse_in_the_order_picked_skipping_one_that_went() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        // The corner face, then the opposite corner's, then the corner face again.
        let picks = [0, 8, 0].map(|f| (id, MeshPart::Face(f)));
        doc.select_mesh_parts(&picks);
        run(&mut doc, &["collapsemeshface", ""]);
        let mut one = Document::default();
        let other = grid(&mut one);
        one.select_mesh_parts(&[(other, MeshPart::Face(0))]);
        run(&mut one, &["collapsemeshface", ""]);
        // The first collapse goes as alone; the second takes the opposite corner's face, now 7.
        assert_eq!(mesh(&one, other).face_count(), 8);
        assert_eq!(mesh(&doc, id).face_count(), 7);
        assert_eq!(
            mesh(&doc, id).vertex_count(),
            mesh(&one, other).vertex_count() - 3
        );
    }

    #[test]
    fn the_last_face_is_refused_with_rhinos_message() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let id = doc.add_shape(Shape::Mesh(Mesh::new(points, &[vec![0, 1, 2]]).unwrap()));
        doc.select_mesh_parts(&[(id, MeshPart::Face(0))]);
        let processor = run(&mut doc, &["collapsemeshface", ""]);
        assert_eq!(faces(&doc, id), [[0, 1, 2]]);
        assert!(
            said(&processor, "Cannot collapse last mesh face."),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn picks_without_a_face_are_refused() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Point(5))]);
        let processor = run(&mut doc, &["collapsemeshface", ""]);
        assert_eq!(faces(&doc, id).len(), 9);
        assert!(
            said(&processor, "Choose a mesh face that can be collapsed."),
            "{:?}",
            processor.log()
        );
    }
}
