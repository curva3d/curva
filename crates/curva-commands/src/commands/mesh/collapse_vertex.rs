//! Rhino 8's `CollapseMeshVertex` (#847), on `curva-mesh`'s `mesh_collapse_vertex.rs`: a point
//! goes into one of its neighbours. Measured on 5 December 2026: the mesh changes in place, and
//! Rhino says nothing when done (apart from a stray "Output mesh is invalid." where faces went);
//! nor does this. It refuses the last face as Rhino does, with Rhino's message. Rhino asks for one
//! point; this takes several and collapses them in the order picked, skipping a place that
//! already went.

use super::dup_edges::picked_parts;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::{MeshPart, Shape};
use curva_mesh::{CollapseRefusal, Mesh};

/// Rhino's `CollapseMeshVertex`: merges a mesh point into one of its neighbours.
#[derive(Default)]
pub struct CollapseMeshVertex;

impl Recipe for CollapseMeshVertex {
    const NAME: &'static str = "collapsemeshvertex";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_points("prompt.collapsemeshvertex.vertex")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // Each mesh as collapsed so far, with what each of its first points is numbered now:
        // nothing once its place went.
        let mut meshes: Vec<(u64, Mesh, Vec<Option<u32>>)> = Vec::new();
        let mut last_face = false;
        let picked = picked_parts(cx)
            .into_iter()
            .filter_map(|(id, mesh, part)| match part {
                MeshPart::Point(v) => Some((id, mesh, v)),
                _ => None,
            });
        for (id, mesh, v) in picked {
            let at = meshes.iter().position(|(i, ..)| *i == id);
            let (current, v) = match at {
                Some(k) => {
                    let (_, current, number) = &meshes[k];
                    let Some(v) = number.get(v as usize).copied().flatten() else {
                        continue;
                    };
                    (current, v)
                }
                None => (mesh, v),
            };
            let (collapsed, step) = match current.with_vertex_collapsed(v) {
                Ok(done) => done,
                Err(refusal) => {
                    last_face |= refusal == CollapseRefusal::LastFace;
                    continue;
                }
            };
            // The point went, with every copy at its place: picked again, the place is skipped.
            let place = current.places();
            let gone = place[v as usize];
            let now = |n: u32| {
                if place[n as usize] == gone {
                    None
                } else {
                    step[n as usize]
                }
            };
            match at {
                Some(k) => {
                    for n in &mut meshes[k].2 {
                        *n = n.and_then(now);
                    }
                    meshes[k].1 = collapsed;
                }
                None => {
                    let number = (0..).take(step.len()).map(now).collect();
                    meshes.push((id, collapsed, number));
                }
            }
        }
        if meshes.is_empty() {
            return Err(Message::new(if last_face {
                "error.collapsemeshedge_last"
            } else {
                "error.collapsemeshvertex_none"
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

    /// The points of a 2 × 2 grid of unit quads.
    fn points() -> Vec<Point> {
        (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect()
    }

    /// A 2 × 2 grid of unit quads, and its id.
    fn grid(doc: &mut Document) -> u64 {
        let faces: Vec<Vec<u32>> = [0, 1, 3, 4]
            .iter()
            .map(|&a| vec![a, a + 1, a + 4, a + 3])
            .collect();
        doc.add_shape(Shape::Mesh(Mesh::new(points(), &faces).unwrap()))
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
    fn a_point_collapses_in_place() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Point(4))]);
        run(&mut doc, &["collapsemeshvertex", ""]);
        // As Rhino 8 collapses it: the middle goes into its lowest-numbered neighbour, the first
        // face on that edge running from the neighbour to it, and the quads on the edge become
        // triangles.
        let after: [&[u32]; 4] = [&[3, 0, 1], &[2, 4, 1], &[3, 1, 6, 5], &[1, 4, 7, 6]];
        assert_eq!(faces(&doc, id), after);
        assert_eq!(mesh(&doc, id).vertices()[1], [1.0, 0.0, 0.0]);
        assert_eq!(mesh(&doc, id).vertex_count(), 8);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn two_points_collapse_in_the_order_picked() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Point(4)), (id, MeshPart::Point(8))]);
        run(&mut doc, &["collapsemeshvertex", ""]);
        // The corner, numbered 7 after the first collapse, goes into its lower border neighbour.
        let after: [&[u32]; 4] = [&[3, 0, 1], &[2, 4, 1], &[3, 1, 6, 5], &[6, 1, 4]];
        assert_eq!(faces(&doc, id), after);
        assert_eq!(mesh(&doc, id).vertex_count(), 7);
    }

    #[test]
    fn a_place_picked_twice_collapses_once() {
        // The grid unwelded below the middle: point 9 is a copy of point 1.
        let unwelded = |doc: &mut Document| {
            let mut points = points();
            points.push([1.0, 0.0, 0.0]);
            let faces = [[0, 1, 4, 3], [9, 2, 5, 4], [3, 4, 7, 6], [4, 5, 8, 7]].map(Vec::from);
            doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
        };
        let mut once = Document::default();
        let id = unwelded(&mut once);
        once.select_mesh_parts(&[(id, MeshPart::Point(1))]);
        run(&mut once, &["collapsemeshvertex", ""]);
        let mut twice = Document::default();
        let id = unwelded(&mut twice);
        twice.select_mesh_parts(&[(id, MeshPart::Point(1)), (id, MeshPart::Point(9))]);
        run(&mut twice, &["collapsemeshvertex", ""]);
        assert_eq!(faces(&twice, id), faces(&once, id));
        assert_eq!(mesh(&twice, id).vertices(), mesh(&once, id).vertices());
        // As Rhino 8 collapsed this grid: point 1 goes into point 0, and its copy, in no face along
        // the edge, moves there too.
        let after: [&[u32]; 4] = [&[3, 2, 0], &[8, 1, 4, 3], &[2, 3, 6, 5], &[3, 4, 7, 6]];
        assert_eq!(faces(&once, id), after);
        assert_eq!(mesh(&once, id).vertex_count(), 9);
        assert_eq!(mesh(&once, id).vertices()[8], [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_last_face_is_refused_with_rhinos_message() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let id = doc.add_shape(Shape::Mesh(Mesh::new(points, &[vec![0, 1, 2]]).unwrap()));
        doc.select_mesh_parts(&[(id, MeshPart::Point(0))]);
        let processor = run(&mut doc, &["collapsemeshvertex", ""]);
        assert_eq!(faces(&doc, id), [[0, 1, 2]]);
        assert!(
            said(&processor, "Cannot collapse last mesh face."),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn picks_without_a_point_are_refused() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Face(0))]);
        let processor = run(&mut doc, &["collapsemeshvertex", ""]);
        assert_eq!(faces(&doc, id).len(), 4);
        assert!(
            said(&processor, "Choose a mesh vertex that can be collapsed."),
            "{:?}",
            processor.log()
        );
    }
}
