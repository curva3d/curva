//! Rhino 8's `MeshPatch`, as far as Curva matches it for a planar outer boundary (measured on 13
//! December 2026; the triangulation and its known differences are in `curva_mesh`'s `mesh_patch.rs`).
//! Each closed flat polyline gives an open mesh of its own on its layer: the Delaunay triangulation of
//! its corners, with the faces turning as the outline does. Other curves are left out, and so are closed
//! outlines whose corners are not all in one plane. Rhino's second prompt, for holes, and its inner
//! points, starting surface and trimback are not here.

use super::planar::is_flat;
use super::polyline::corners;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::Mesh;

/// The recipe.
#[derive(Default)]
pub struct MeshPatch;

impl Recipe for MeshPatch {
    const NAME: &'static str = "meshpatch";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.meshpatch.objects").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0);
        let mut made = Made::default();
        let mut left_out: usize = 0;
        for object in &cx.doc.state().objects {
            if !chosen.contains(&object.id) {
                continue;
            }
            let Some(points) = object.curve().and_then(corners).filter(|p| is_flat(p)) else {
                left_out += 1;
                continue;
            };
            let mesh = Mesh::patch_planar_boundary(&points)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            made.derived.push(Derived {
                shape: Shape::Mesh(mesh),
                from: object.id,
                history: None,
            });
        }
        if made.derived.is_empty() {
            return Err(if left_out == 0 {
                Message::new("error.meshpatch_none")
            } else {
                Message::with("error.meshpatch_left_out", vec![left_out.to_string()])
            });
        }
        let count = made.derived.len();
        made.message = Some(match (count, left_out) {
            (1, 0) => Message::new("done.meshpatch_one"),
            (n, 0) => Message::with("done.meshpatch", vec![n.to_string()]),
            (1, left) => Message::with("done.meshpatch_left_out_one", vec![left.to_string()]),
            (n, left) => Message::with(
                "done.meshpatch_left_out",
                vec![n.to_string(), left.to_string()],
            ),
        });
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::{Curve, Point};
    use curva_mesh::Mesh;

    fn square(side: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
        ]
    }

    /// The first mesh MeshPatch makes from `curve`, which is chosen alone.
    fn patched(curve: Curve) -> Mesh {
        let mut doc = Document::default();
        let id = doc.add(curve);
        doc.select(&[id]);
        run(&mut doc, &["meshpatch"]);
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Mesh(m) if o.id != id => Some(m.clone()),
                _ => None,
            })
            .expect("a mesh")
    }

    /// The meshes MeshPatch makes from these curves, as (faces, points) for each.
    fn made(curves: Vec<Curve>) -> Vec<(usize, usize)> {
        let mut doc = Document::default();
        let ids: Vec<u64> = curves.into_iter().map(|c| doc.add(c)).collect();
        doc.select(&ids);
        run(&mut doc, &["meshpatch"]);
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Mesh(m) => Some((m.face_count(), m.vertex_count())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_square_gives_two_triangles_on_its_four_corners() {
        let curve = Curve::polyline(square(4.0), true).unwrap();
        assert_eq!(made(vec![curve]), vec![(2, 4)]);
    }

    /// Rhino 8: the counter-clockwise square (0,0), (4,0), (4,4), (0,4) gave two triangles on the diagonal
    /// from (0,4) to (4,0), which are corners 3 and 1 of the outline here.
    #[test]
    fn the_square_takes_the_diagonal_rhino_takes() {
        let mesh = patched(Curve::polyline(square(4.0), true).unwrap());
        let mut faces: Vec<Vec<u32>> = mesh
            .faces()
            .map(|f| {
                let mut corners = f.to_vec();
                corners.sort();
                corners
            })
            .collect();
        faces.sort();
        assert_eq!(faces, vec![vec![0, 1, 3], vec![1, 2, 3]]);
    }

    /// The patch is open: its four outline edges are naked, and its points are the outline's corners in the
    /// outline's order.
    #[test]
    fn the_patch_keeps_the_outline_corners_in_order() {
        let mesh = patched(Curve::polyline(square(4.0), true).unwrap());
        assert_eq!(mesh.vertices(), &square(4.0)[..]);
        assert_eq!(mesh.naked_edges().len(), 4);
    }

    #[test]
    fn open_polylines_and_circles_make_nothing() {
        let open = Curve::polyline(square(2.0), false).unwrap();
        let circle = Curve::circle([0.0; 3], 1.0).unwrap();
        assert!(made(vec![open, circle]).is_empty());
    }

    /// A closed outline whose corners are not in one plane is left out, so no bent patch is made.
    #[test]
    fn a_bent_outline_is_left_out() {
        let bent = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 2.0, 0.0],
                [0.0, 2.0, 1.0],
            ],
            true,
        )
        .unwrap();
        assert!(made(vec![bent]).is_empty());
    }

    /// A closed outline is patched, and the message says how many curves were left out.
    #[test]
    fn a_mix_makes_the_closed_outlines_and_says_how_many_were_left_out() {
        let mut doc = Document::default();
        let closed = doc.add(Curve::polyline(square(2.0), true).unwrap());
        let open = doc.add(Curve::polyline(square(2.0), false).unwrap());
        let circle = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[closed, open, circle]);
        let processor = run(&mut doc, &["meshpatch"]);
        let meshes = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Mesh(_)))
            .count();
        assert_eq!(meshes, 1);
        let last = processor.log().last().unwrap();
        assert!(last.contains("Made one mesh."), "{last}");
        assert!(last.contains("Left out 2 of the curves chosen"), "{last}");
    }

    /// The message says how many meshes were made, with the singular for one.
    #[test]
    fn the_message_says_how_many_meshes_were_made() {
        let mut doc = Document::default();
        let a = doc.add(Curve::polyline(square(2.0), true).unwrap());
        let b = doc.add(Curve::polyline(square(3.0), true).unwrap());
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["meshpatch"]);
        let last = processor.log().last().unwrap();
        assert!(last.contains("Made 2 meshes."), "{last}");
    }

    /// When no outline is closed, nothing is made and the message says how many were left out.
    #[test]
    fn when_no_outline_is_closed_the_message_says_how_many_were_left_out() {
        let mut doc = Document::default();
        let open = doc.add(Curve::polyline(square(2.0), false).unwrap());
        let circle = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[open, circle]);
        let processor = run(&mut doc, &["meshpatch"]);
        assert!(
            doc.state()
                .objects
                .iter()
                .all(|o| !matches!(o.shape, Shape::Mesh(_)))
        );
        let last = processor.log().last().unwrap();
        assert!(
            last.contains("No mesh was made. Left out 2 of the curves chosen"),
            "{last}"
        );
    }

    /// MeshPatch has no preview: it commits the moment its outlines are chosen, so nothing is shown or
    /// changed while it asks for them.
    #[test]
    fn nothing_is_previewed_while_the_outlines_are_asked_for() {
        let mut doc = Document::default();
        let id = doc.add(Curve::polyline(square(4.0), true).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "meshpatch");
        assert!(processor.is_running());
        assert!(
            processor
                .preview(&doc, Some([2.0, 2.0, 0.0]), "")
                .is_empty()
        );
        assert_eq!(
            doc.state().objects.len(),
            1,
            "nothing changes while it asks"
        );
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the mesh comes once the outline is chosen"
        );
    }

    #[test]
    fn undo_takes_the_patch_away() {
        let mut doc = Document::default();
        let id = doc.add(Curve::polyline(square(4.0), true).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["meshpatch"]);
        assert_eq!(doc.state().objects.len(), 2);
        run(&mut doc, &["undo"]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
